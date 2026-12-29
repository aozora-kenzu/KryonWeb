(() => {
  "use strict";
  window.__kryonCosmeticEnabled = true;

  const host = (location.hostname || "").toLowerCase();
  const isYouTube = /(^|\.)youtube(-nocookie)?\.com$/.test(host);

  const AD_SELECTORS = [
    ".adsbygoogle",
    "ins.adsbygoogle",
    "[id^='google_ads_']",
    "[id^='div-gpt-ad']",
    "[class*='sponsored-ad']",
    "[data-ad-slot]",
    "[data-ad-unit]",
    "iframe[src*='doubleclick.net']",
    "iframe[src*='googlesyndication.com']",
    ".video-ads",
    ".ytp-ad-module",
    ".ytp-ad-overlay-container",
    ".ytp-ad-image-overlay",
    ".ytp-ad-text-overlay",
    ".ytp-ad-player-overlay",
    ".ytp-ad-player-overlay-layout",
    "ytd-ad-slot-renderer",
    "ytd-in-feed-ad-layout-renderer",
    "ytd-promoted-sparkles-web-renderer",
    "ytd-display-ad-renderer",
    "ytd-banner-promo-renderer",
    "ytd-companion-slot-renderer",
    "#masthead-ad",
    "#player-ads",
    "ytmusic-mealbar-promo-renderer",
    "ytd-ad-inline-playback-meta-block",
    "tp-yt-paper-dialog ytd-enforcement-message-view-model"
  ];

  function injectStyles() {
    if (!window.__kryonCosmeticEnabled) return;
    if (document.getElementById("kryon-cosmetic-style")) return;
    const style = document.createElement("style");
    style.id = "kryon-cosmetic-style";
    style.textContent =
      AD_SELECTORS.join(",\n") +
      " { display: none !important; visibility: hidden !important; height: 0 !important; min-height: 0 !important; }";
    (document.head || document.documentElement)?.appendChild(style);
  }

  injectStyles();
  if (window.__kryonCosmeticLoaded) return;
  window.__kryonCosmeticLoaded = true;

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", injectStyles, { once: true });
  }

  // YouTube pre-load player response scrubber + skip & stalled-ad recovery
  if (isYouTube) {
    const scrubYouTubeAds = (o) => {
      if (!window.__kryonCosmeticEnabled || !o || typeof o !== "object") return o;
      delete o.adPlacements;
      delete o.adSlots;
      delete o.playerAds;
      delete o.adBreakHeartbeatParams;
      if (o.playerResponse && typeof o.playerResponse === "object") {
        scrubYouTubeAds(o.playerResponse);
      }
      return o;
    };

    const hasAdFields = (r) =>
      r &&
      typeof r === "object" &&
      (r.adPlacements || r.adSlots || r.playerAds || r.adBreakHeartbeatParams || r.playerResponse);

    try {
      let _ytInit = window.ytInitialPlayerResponse;
      if (_ytInit) scrubYouTubeAds(_ytInit);
      Object.defineProperty(window, "ytInitialPlayerResponse", {
        configurable: true,
        get() {
          return _ytInit;
        },
        set(v) {
          try {
            scrubYouTubeAds(v);
          } catch (_) {}
          _ytInit = v;
        }
      });
    } catch (_) {}

    try {
      const origParse = JSON.parse;
      JSON.parse = function () {
        const res = origParse.apply(this, arguments);
        try {
          if (hasAdFields(res)) scrubYouTubeAds(res);
        } catch (_) {}
        return res;
      };
    } catch (_) {}

    try {
      const origJson = Response.prototype.json;
      Response.prototype.json = function () {
        return origJson.apply(this, arguments).then((res) => {
          try {
            if (hasAdFields(res)) scrubYouTubeAds(res);
          } catch (_) {}
          return res;
        });
      };
    } catch (_) {}

    let savedMuted = null;
    let adStuckTicks = 0;
    let lastRecoveredVid = "";
    let lastRecoveredAt = 0;

    const handleYouTubeAd = () => {
      if (!window.__kryonCosmeticEnabled) {
        if (savedMuted !== null) {
          const v = document.querySelector("video.html5-main-video");
          if (v) v.muted = savedMuted;
          savedMuted = null;
        }
        adStuckTicks = 0;
        return;
      }

      injectStyles();

      const skipBtn = document.querySelector(
        ".ytp-skip-ad-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button, .ytp-ad-skip-button-container button, button[id^='skip-button']"
      );
      if (skipBtn) {
        try { skipBtn.click(); } catch (_) {}
      }

      const closeOverlay = document.querySelector(
        ".ytp-ad-overlay-close-button, .ytp-ad-overlay-close-container button"
      );
      if (closeOverlay) {
        try { closeOverlay.click(); } catch (_) {}
      }

      const player = document.querySelector(".html5-video-player");
      const video = document.querySelector("video.html5-main-video, video");
      if (!player || !video) return;

      const adShowing =
        player.classList.contains("ad-showing") || player.classList.contains("ad-interrupting");
      if (adShowing) {
        if (savedMuted === null) savedMuted = video.muted;
        video.muted = true;

        if (isFinite(video.duration) && video.duration > 0) {
          try { video.currentTime = video.duration; } catch (_) {}
          adStuckTicks = 0;
        } else if (video.readyState < 2 || !isFinite(video.duration) || video.duration === 0) {
          adStuckTicks++;
          if (adStuckTicks >= 5) {
            let vid = "";
            try {
              vid = (player.getVideoData && player.getVideoData().video_id) || "";
            } catch (_) {}
            if (!vid) {
              try {
                vid = new URLSearchParams(location.search).get("v") || "";
              } catch (_) {}
            }
            const now = Date.now();
            if (vid && (vid !== lastRecoveredVid || now - lastRecoveredAt > 4000)) {
              lastRecoveredVid = vid;
              lastRecoveredAt = now;
              adStuckTicks = 0;
              try {
                if (typeof player.loadVideoById === "function") {
                  player.loadVideoById(vid);
                }
              } catch (_) {}
            }
          }
        }
      } else {
        adStuckTicks = 0;
        if (savedMuted !== null) {
          video.muted = savedMuted;
          savedMuted = null;
        }
      }
    };

    const ytTimer = setInterval(handleYouTubeAd, 250);
    window.addEventListener("beforeunload", () => clearInterval(ytTimer), { once: true });
  }

  // Spotify Web Player lightweight audio ad mute mitigation
  if (host === "open.spotify.com") {
    let savedVol = null;
    const handleSpotifyAd = () => {
      if (!window.__kryonCosmeticEnabled) {
        if (savedVol !== null) {
          document.querySelectorAll("audio, video").forEach((m) => { m.muted = savedVol; });
          savedVol = null;
        }
        return;
      }
      const adBadge = document.querySelector(
        "[data-testid='context-item-info-ad-subtitle'], .NowPlayingWidget__ad-badge"
      );
      const titleEl = document.querySelector("[data-testid='context-item-link']");
      const titleText = titleEl ? (titleEl.textContent || "").trim().toLowerCase() : "";
      const isAd = Boolean(adBadge) || titleText === "advertisement";
      const medias = document.querySelectorAll("audio, video");
      if (isAd) {
        medias.forEach((m) => {
          if (savedVol === null) savedVol = m.muted;
          m.muted = true;
        });
      } else if (savedVol !== null) {
        medias.forEach((m) => { m.muted = savedVol; });
        savedVol = null;
      }
    };
    const spTimer = setInterval(handleSpotifyAd, 600);
    window.addEventListener("beforeunload", () => clearInterval(spTimer), { once: true });
  }
})();
