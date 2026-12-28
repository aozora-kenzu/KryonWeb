const GOOGLE_TOKEN_ENDPOINT = "https://oauth2.googleapis.com/token";
const MAX_BODY_BYTES = 8192;
const RATE_WINDOW_MS = 60_000;
const RATE_MAX_REQUESTS = 20;
const RATE_BUCKETS = new Map();

function jsonResponse(data, status = 200, extraHeaders = {}) {
  return new Response(JSON.stringify(data), {
    status,
    headers: {
      "Content-Type": "application/json; charset=utf-8",
      "Cache-Control": "no-store",
      ...extraHeaders,
    },
  });
}

function isAllowedLoopbackRedirect(uri) {
  if (!uri) return false;
  return uri.startsWith("http://127.0.0.1:") || uri.startsWith("http://localhost:");
}

function clientIp(request) {
  const cfIp = (request.headers.get("CF-Connecting-IP") || "").trim();
  if (cfIp) return cfIp;
  const xff = (request.headers.get("X-Forwarded-For") || "").split(",")[0].trim();
  return xff || "unknown";
}

function checkLocalRateLimit(key, now = Date.now()) {
  if (RATE_BUCKETS.size > 2000) {
    for (const [k, entry] of RATE_BUCKETS) {
      if (now >= entry.resetAt) RATE_BUCKETS.delete(k);
    }
  }
  const existing = RATE_BUCKETS.get(key);
  if (!existing || now >= existing.resetAt) {
    RATE_BUCKETS.set(key, { count: 1, resetAt: now + RATE_WINDOW_MS });
    return { allowed: true, retryAfterSec: 0 };
  }
  if (existing.count >= RATE_MAX_REQUESTS) {
    const retryAfterSec = Math.max(1, Math.ceil((existing.resetAt - now) / 1000));
    return { allowed: false, retryAfterSec };
  }
  existing.count += 1;
  return { allowed: true, retryAfterSec: 0 };
}

async function enforceRateLimit(request, env) {
  const key = clientIp(request);
  if (env.RATE_LIMITER && typeof env.RATE_LIMITER.limit === "function") {
    try {
      const outcome = await env.RATE_LIMITER.limit({ key });
      if (outcome && outcome.success === false) {
        return { allowed: false, retryAfterSec: 60 };
      }
    } catch {
      // Fall through to in-isolate limiter if binding fails
    }
  }
  return checkLocalRateLimit(key);
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);

    if (request.method === "GET" && url.pathname === "/health") {
      return jsonResponse({ ok: true, service: "kryonweb-auth" }, 200);
    }

    if (request.method !== "POST" || url.pathname !== "/token") {
      return jsonResponse({ error: "not_found" }, 404);
    }

    const rate = await enforceRateLimit(request, env);
    if (!rate.allowed) {
      return jsonResponse(
        { error: "rate_limited", message: "Too many requests, please retry shortly" },
        429,
        { "Retry-After": String(rate.retryAfterSec) }
      );
    }

    const clientSecret = (env.GOOGLE_CLIENT_SECRET || "").trim();
    const configuredClientId = (env.GOOGLE_CLIENT_ID || "").trim();
    if (!clientSecret || !configuredClientId) {
      return jsonResponse(
        { error: "server_misconfigured", message: "Missing GOOGLE_CLIENT_ID or GOOGLE_CLIENT_SECRET" },
        500
      );
    }

    const contentType = (request.headers.get("Content-Type") || "").toLowerCase();
    if (!contentType.includes("application/x-www-form-urlencoded")) {
      return jsonResponse({ error: "invalid_content_type" }, 415);
    }

    const rawBody = await request.text();
    if (rawBody.length === 0 || rawBody.length > MAX_BODY_BYTES) {
      return jsonResponse({ error: "invalid_payload_size" }, 400);
    }

    const incoming = new URLSearchParams(rawBody);
    const incomingClientId = (incoming.get("client_id") || "").trim();
    if (!incomingClientId || incomingClientId !== configuredClientId) {
      return jsonResponse({ error: "invalid_client" }, 403);
    }

    const grantType = (incoming.get("grant_type") || "").trim();
    const outgoing = new URLSearchParams();
    outgoing.set("client_id", configuredClientId);
    outgoing.set("client_secret", clientSecret);
    outgoing.set("grant_type", grantType);

    if (grantType === "authorization_code") {
      const code = (incoming.get("code") || "").trim();
      const verifier = (incoming.get("code_verifier") || "").trim();
      const redirectUri = (incoming.get("redirect_uri") || "").trim();

      if (!code || !verifier || !isAllowedLoopbackRedirect(redirectUri)) {
        return jsonResponse({ error: "invalid_request", message: "Missing code, code_verifier, or valid loopback redirect_uri" }, 400);
      }
      outgoing.set("code", code);
      outgoing.set("code_verifier", verifier);
      outgoing.set("redirect_uri", redirectUri);
    } else if (grantType === "refresh_token") {
      const refreshToken = (incoming.get("refresh_token") || "").trim();
      if (!refreshToken) {
        return jsonResponse({ error: "invalid_request", message: "Missing refresh_token" }, 400);
      }
      outgoing.set("refresh_token", refreshToken);
    } else {
      return jsonResponse({ error: "unsupported_grant_type" }, 400);
    }

    try {
      const googleResp = await fetch(GOOGLE_TOKEN_ENDPOINT, {
        method: "POST",
        headers: { "Content-Type": "application/x-www-form-urlencoded" },
        body: outgoing.toString(),
      });
      const text = await googleResp.text();
      return new Response(text, {
        status: googleResp.status,
        headers: {
          "Content-Type": "application/json; charset=utf-8",
          "Cache-Control": "no-store",
        },
      });
    } catch {
      return jsonResponse({ error: "upstream_error" }, 502);
    }
  },
};
