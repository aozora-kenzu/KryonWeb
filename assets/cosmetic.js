(() => {
  "use strict";
  if (window.__kryonCosmeticLoaded) return;
  window.__kryonCosmeticLoaded = true;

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
    "ytd-ad-slot-renderer",
    "ytd-promoted-sparkles-web-renderer",
    "ytd-display-ad-renderer",
    "ytd-banner-promo-renderer",
    "#player-ads",
    ".ytp-ad-overlay-container",
    ".ytp-ad-text-overlay",
    "tp-yt-paper-dialog ytd-enforcement-message-view-model"
  ];

  function injectStyles() {
    if (document.getElementById("kryon-cosmetic-style")) return;
    const style = document.createElement("style");
    style.id = "kryon-cosmetic-style";
    style.textContent = AD_SELECTORS.join(",\n") + " { display: none !important; visibility: hidden !important; height: 0 !important; min-height: 0 !important; }";
    (document.head || document.documentElement).appendChild(style);
  }

  injectStyles();
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", injectStyles, { once: true });
  }

  const host = (location.hostname || "").toLowerCase();

  // YouTube lightweight ad skip & mute mitigation
  if (host.endsWith("youtube.com")) {
    let savedMuted = null;
    const handleYouTubeAd = () => {
      const skipBtn = document.querySelector(
        ".ytp-skip-ad-button, .ytp-ad-skip-button-modern, .ytp-ad-skip-button, button[id^='skip-button']"
      );
      if (skipBtn) {
        try { skipBtn.click(); } catch (_) {}
      }

      const player = document.querySelector(".html5-video-player");
      const video = document.querySelector("video.html5-main-video");
      if (!player || !video) return;

      const adShowing = player.classList.contains("ad-showing") || player.classList.contains("ad-interrupting");
      if (adShowing) {
        if (savedMuted === null) savedMuted = video.muted;
        video.muted = true;
        if (isFinite(video.duration) && video.duration > 0 && video.currentTime < video.duration - 0.15) {
          try { video.currentTime = video.duration - 0.05; } catch (_) {}
        }
      } else if (savedMuted !== null) {
        video.muted = savedMuted;
        savedMuted = null;
      }
    };

    const ytTimer = setInterval(handleYouTubeAd, 450);
    window.addEventListener("beforeunload", () => clearInterval(ytTimer), { once: true });
  }

  // Spotify Web Player lightweight audio ad mute mitigation
  if (host === "open.spotify.com") {
    let savedVol = null;
    const handleSpotifyAd = () => {
      const adBadge = document.querySelector("[data-testid='context-item-info-ad-subtitle'], .NowPlayingWidget__ad-badge");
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
