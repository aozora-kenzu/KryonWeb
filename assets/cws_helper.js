(() => {
  const host = location.hostname.toLowerCase();
  const isCws =
    host === 'chromewebstore.google.com' ||
    (host === 'chrome.google.com' && location.pathname.startsWith('/webstore'));
  if (!isCws) return;
  if (window.__kryonCwsHelper) return;
  window.__kryonCwsHelper = true;
  window.__kryonCwsButtons = Object.create(null);

  function extractExtId() {
    const parts = location.pathname.split('/');
    for (let i = 0; i < parts.length; i++) {
      const seg = parts[i].trim().toLowerCase();
      if (/^[a-p]{32}$/.test(seg)) return seg;
    }
    return null;
  }

  function setButtonLabel(btn, text) {
    if (!btn) return;
    const spans = btn.querySelectorAll('span');
    let updated = false;
    for (let i = spans.length - 1; i >= 0; i--) {
      const s = spans[i];
      if (s.children.length === 0 && (s.textContent || '').trim().length > 0) {
        s.textContent = text;
        updated = true;
        break;
      }
    }
    if (!updated) {
      btn.textContent = text;
    }
  }

  function findInstallBtn(target) {
    let el = target;
    while (el && el !== document.body) {
      if (el.matches && el.matches('button, [role="button"]')) {
        const raw = ((el.textContent || '') + ' ' + (el.getAttribute('aria-label') || ''))
          .trim()
          .toLowerCase()
          .replace(/\s+/g, ' ');
        const blocked =
          raw.includes('remove') ||
          raw.includes('hapus') ||
          raw.includes('added to') ||
          raw.includes('terpasang') ||
          raw.includes('installing');
        if (!blocked) {
          const targets = [
            'add to chrome',
            'add to edge',
            'add to kryonweb',
            'tambahkan ke chrome',
            'tambahkan ke edge',
            'install',
            'get',
            'dapatkan',
          ];
          const textOnly = (el.textContent || '').trim().toLowerCase().replace(/\s+/g, ' ');
          const ariaOnly = (el.getAttribute('aria-label') || '').trim().toLowerCase().replace(/\s+/g, ' ');
          if (targets.some((t) => textOnly === t || textOnly.includes(t) || ariaOnly === t || ariaOnly.includes(t))) {
            return el;
          }
        }
        return null;
      }
      el = el.parentElement;
    }
    return null;
  }

  document.addEventListener(
    'click',
    (e) => {
      const extId = extractExtId();
      if (!extId) return;
      const btn = findInstallBtn(e.target);
      if (!btn) return;
      if (!window.chrome || !window.chrome.webview || !window.chrome.webview.postMessage) {
        return;
      }
      e.preventDefault();
      e.stopPropagation();
      e.stopImmediatePropagation();

      if (!btn.dataset.kryonOrigLabel) {
        btn.dataset.kryonOrigLabel = (btn.textContent || 'Add to Chrome').trim();
      }
      window.__kryonCwsButtons[extId] = btn;
      setButtonLabel(btn, 'Installing to KryonWeb...');
      window.chrome.webview.postMessage(
        JSON.stringify({ type: 'kryon_install_cws', id: extId })
      );
    },
    true
  );

  window.__kryonCwsResult = (extId, ok, _msg) => {
    const btn = window.__kryonCwsButtons && window.__kryonCwsButtons[extId];
    if (!btn) return;
    if (ok) {
      setButtonLabel(btn, 'Added to KryonWeb \u2713');
    } else {
      setButtonLabel(btn, btn.dataset.kryonOrigLabel || 'Add to Chrome');
    }
  };
})();
