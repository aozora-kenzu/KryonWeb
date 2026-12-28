# KryonWeb OAuth Token Relay (Cloudflare Worker)

Minimal, zero-dependency Cloudflare Worker that injects `GOOGLE_CLIENT_SECRET` server-side for KryonWeb's desktop Google OAuth 2.0 (PKCE) flow, so the secret is never embedded in `KryonWeb.exe` or committed to the repository.

## Endpoints
- `GET /health` -> `200 {"ok":true,"service":"kryonweb-auth"}`
- `POST /token` -> forwards `authorization_code` (with PKCE `code_verifier` and loopback `redirect_uri`) or `refresh_token` requests to `https://oauth2.googleapis.com/token`.

## 1. Google Cloud Console Setup
1. Create or select a project in [Google Cloud Console](https://console.cloud.google.com/).
2. Enable **Google Drive API** (`APIs & Services -> Library`).
3. Configure **OAuth consent screen** (`External`):
   - Scopes: `openid`, `email`, `profile`, `https://www.googleapis.com/auth/drive.appdata`.
   - While status is **Testing**, add your Gmail address under **Test users**.
4. Create credentials (`APIs & Services -> Credentials -> Create Credentials -> OAuth client ID`):
   - Application type: **Desktop app**
   - Copy the **Client ID** (`*.apps.googleusercontent.com`) and **Client Secret**.

## 2. Deploy Cloudflare Worker
Run from this `worker/` directory:

```bash
npx wrangler login
npx wrangler deploy
npx wrangler secret put GOOGLE_CLIENT_ID
npx wrangler secret put GOOGLE_CLIENT_SECRET
```

Verify deployment:
```bash
curl https://kryonweb-auth.<your-subdomain>.workers.dev/health
```

Expected output: `{"ok":true,"service":"kryonweb-auth"}`.

## 3. Build KryonWeb with Embedded OAuth Config
Set both public values as environment variables when building:

```powershell
$env:KRYONWEB_GOOGLE_CLIENT_ID = "YOUR_CLIENT_ID.apps.googleusercontent.com"
$env:KRYONWEB_OAUTH_RELAY_URL = "https://kryonweb-auth.<your-subdomain>.workers.dev"
.\build.bat --no-pause
```

> Never commit or share `GOOGLE_CLIENT_SECRET`. Only `GOOGLE_CLIENT_ID` and the Worker URL are public.

## Security & Rate Limiting
- Both `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET` are strictly required; `/token` returns `500 server_misconfigured` if either is unset and `403 invalid_client` if the incoming `client_id` does not match `GOOGLE_CLIENT_ID`.
- `/token` enforces per-IP rate limiting (20 requests / 60s in-isolate fallback, and automatically uses a Cloudflare `RATE_LIMITER` binding if configured in `wrangler.toml`), returning `429 rate_limited` with `Retry-After`.

