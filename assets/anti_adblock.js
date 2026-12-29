(() => {
  "use strict";
  if (window.__kryonAntiAdblockLoaded) return;
  window.__kryonAntiAdblockLoaded = true;
  if (typeof window.__kryonAntiAdblockEnabled === "undefined") {
    window.__kryonAntiAdblockEnabled = true;
  }

  const KNOWN_SELECTORS = [
    "#fc-ab-root",
    ".fc-ab-root",
    ".adblock-modal",
    ".adblock-overlay",
    "[id*='adblock-wall']",
    "[class*='adblock-wall']",
    "[class*='adblock-notice']",
    "[id*='admiral-']"
  ];

  const ANTI_ADBLOCK_PATTERNS = [
    "disable your ad blocker",
    "turn off your adblocker",
    "disable adblock",
    "whitelist this site",
    "detected an ad blocker",
    "we noticed you are using an ad blocker",
    "matikan pemblokir iklan",
    "nonaktifkan adblock"
  ];

  function matchesNoticeText(el) {
    const text = (el.innerText || el.textContent || "").toLowerCase();
    if (!text || text.length < 18 || text.length > 2600) return false;
    return ANTI_ADBLOCK_PATTERNS.some((p) => text.includes(p));
  }

  function hideElement(el) {
    if (!el || !el.style || el.dataset.kryonAbDismissed === "1") return false;
    el.dataset.kryonAbDismissed = "1";
    el.style.setProperty("display", "none", "important");
    el.style.setProperty("visibility", "hidden", "important");
    el.style.setProperty("pointer-events", "none", "important");
    return true;
  }

  function restoreScroll() {
    for (const node of [document.documentElement, document.body]) {
      if (!node || !node.style) continue;
      const cs = getComputedStyle(node);
      if (cs.overflow === "hidden" || cs.overflowY === "hidden") {
        node.style.setProperty("overflow", "auto", "important");
        node.style.setProperty("overflow-y", "auto", "important");
      }
      if (cs.filter && cs.filter !== "none") {
        node.style.setProperty("filter", "none", "important");
      }
    }
  }

  function scanAndDismiss() {
    if (window.__kryonAntiAdblockEnabled === false) return;
    let dismissed = false;

    for (const sel of KNOWN_SELECTORS) {
      let nodes;
      try {
        nodes = document.querySelectorAll(sel);
      } catch (_) {
        continue;
      }
      for (const el of nodes) {
        if (el.querySelector && el.querySelector("input[type='password']")) continue;
        if (hideElement(el)) dismissed = true;
      }
    }

    const vw = window.innerWidth || document.documentElement.clientWidth || 0;
    const vh = window.innerHeight || document.documentElement.clientHeight || 0;
    const vpArea = vw * vh;

    if (vpArea > 0 && document.body) {
      const candidates = document.body.querySelectorAll("div, section, aside, dialog");
      for (let i = 0; i < candidates.length; i++) {
        const el = candidates[i];
        if (el.dataset && el.dataset.kryonAbDismissed === "1") continue;
        const cs = getComputedStyle(el);
        if (cs.position !== "fixed" && cs.position !== "sticky") continue;
        const z = parseInt(cs.zIndex, 10);
        if (!Number.isFinite(z) || z < 500) continue;
        const rect = el.getBoundingClientRect();
        if (rect.width * rect.height < vpArea * 0.3) continue;
        if (el.querySelector && el.querySelector("input[type='password']")) continue;
        if (matchesNoticeText(el) && hideElement(el)) {
          dismissed = true;
        }
      }
    }

    if (dismissed) {
      restoreScroll();
    }
  }

  scanAndDismiss();
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", scanAndDismiss, { once: true });
  }
  window.addEventListener("load", scanAndDismiss, { once: true });

  let scheduled = false;
  const obs = new MutationObserver(() => {
    if (window.__kryonAntiAdblockEnabled === false || scheduled) return;
    scheduled = true;
    setTimeout(() => {
      scheduled = false;
      scanAndDismiss();
    }, 350);
  });

  if (document.documentElement) {
    obs.observe(document.documentElement, { childList: true, subtree: true });
  }
  const stopTimer = setTimeout(() => obs.disconnect(), 20000);
  window.addEventListener(
    "beforeunload",
    () => {
      clearTimeout(stopTimer);
      obs.disconnect();
    },
    { once: true }
  );
})();
