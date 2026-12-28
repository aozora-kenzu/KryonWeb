(() => {
  if (window.__kryonJsonViewerInit) return;
  window.__kryonJsonViewerInit = true;

  function tryInit() {
    const ct = (document.contentType || '').toLowerCase();
    const pre =
      document.body &&
      document.body.children.length === 1 &&
      document.body.firstElementChild.tagName === 'PRE'
        ? document.body.firstElementChild
        : null;

    const looksJsonType = ct.includes('json') && !ct.includes('html');
    const rawText = pre ? pre.textContent : looksJsonType && document.body ? document.body.innerText : '';
    const trimmed = (rawText || '').trim();
    if (!trimmed || (trimmed[0] !== '{' && trimmed[0] !== '[')) return;
    if (!looksJsonType && !pre) return;

    let parsed;
    try {
      parsed = JSON.parse(trimmed);
    } catch (_) {
      return;
    }

    const pretty = JSON.stringify(parsed, null, 2);
    const rootStyle = document.createElement('style');
    rootStyle.textContent = `
      :root { color-scheme: dark; }
      * { box-sizing: border-box; }
      html, body {
        margin: 0; padding: 0; height: 100%; width: 100%;
        background: #0d1117; color: #e6edf3;
        font: 13px/1.55 "Cascadia Code", "Consolas", "Segoe UI Mono", monospace;
        overflow: hidden;
      }
      .kj-shell { display: flex; flex-direction: column; height: 100vh; }
      .kj-tabs {
        display: flex; align-items: center; gap: 2px;
        background: #161b22; border-bottom: 1px solid #30363d;
        padding: 0 10px; height: 34px; flex: 0 0 auto;
        font-family: "Segoe UI", system-ui, sans-serif;
      }
      .kj-tab {
        border: none; background: transparent; color: #8b949e;
        padding: 0 14px; height: 34px; cursor: pointer; font-size: 12.5px;
        border-bottom: 2px solid transparent; transition: color .12s;
      }
      .kj-tab:hover { color: #e6edf3; }
      .kj-tab.active { color: #e6edf3; border-bottom-color: #38bdf8; background: rgba(56,189,248,0.08); }
      .kj-toolbar {
        display: flex; align-items: center; gap: 6px;
        background: #131720; border-bottom: 1px solid #21262d;
        padding: 5px 10px; flex: 0 0 auto;
        font-family: "Segoe UI", system-ui, sans-serif;
      }
      .kj-btn {
        background: #21262d; border: 1px solid #30363d; color: #e6edf3;
        border-radius: 5px; padding: 3px 10px; font-size: 12px; cursor: pointer;
      }
      .kj-btn:hover { background: #2d333b; border-color: #484f58; }
      .kj-filter {
        flex: 1 1 220px; max-width: 340px; height: 24px;
        background: #0d1117; border: 1px solid #30363d; color: #e6edf3;
        border-radius: 5px; padding: 0 8px; font-size: 12px; outline: none;
      }
      .kj-filter:focus { border-color: #38bdf8; }
      .kj-body { flex: 1 1 auto; overflow: auto; padding: 8px 0; }
      .kj-row {
        display: flex; align-items: baseline; padding: 1px 14px;
        cursor: pointer; white-space: pre; user-select: text;
      }
      .kj-row:hover { background: rgba(56,189,248,0.07); }
      .kj-row.selected { background: #1c3a5e; }
      .kj-row.hidden { display: none; }
      .kj-twisty {
        display: inline-block; width: 14px; color: #8b949e;
        text-align: center; font-size: 10px; user-select: none; flex: 0 0 14px;
      }
      .kj-key { color: #79c0ff; margin-right: 6px; }
      .kj-idx { color: #6e7681; margin-right: 6px; }
      .kj-str { color: #f4a2b8; }
      .kj-num { color: #7ee787; }
      .kj-bool { color: #d2a8ff; }
      .kj-null { color: #8b949e; font-style: italic; }
      .kj-summary { color: #6e7681; font-style: italic; }
      .kj-raw {
        margin: 0; padding: 14px 18px; white-space: pre-wrap; word-break: break-word;
        color: #e6edf3; font: inherit;
      }
      .kj-crumb {
        background: #161b22; border-top: 1px solid #30363d;
        padding: 4px 14px; font-size: 12px; color: #8b949e; flex: 0 0 auto;
        white-space: nowrap; overflow: hidden; text-overflow: ellipsis;
        font-family: "Segoe UI", system-ui, sans-serif;
      }
      .kj-crumb b { color: #58a6ff; font-weight: 500; }
    `;

    document.head.innerHTML = '';
    document.head.appendChild(rootStyle);
    document.body.innerHTML = '';

    const shell = document.createElement('div');
    shell.className = 'kj-shell';

    // Tabs
    const tabs = document.createElement('div');
    tabs.className = 'kj-tabs';
    const tabJson = document.createElement('button');
    tabJson.className = 'kj-tab active';
    tabJson.textContent = 'JSON';
    const tabRaw = document.createElement('button');
    tabRaw.className = 'kj-tab';
    tabRaw.textContent = 'Raw Data';
    tabs.append(tabJson, tabRaw);

    // Toolbar
    const toolbar = document.createElement('div');
    toolbar.className = 'kj-toolbar';
    const btnSave = document.createElement('button');
    btnSave.className = 'kj-btn';
    btnSave.textContent = 'Save';
    const btnCopy = document.createElement('button');
    btnCopy.className = 'kj-btn';
    btnCopy.textContent = 'Copy';
    const btnCollapse = document.createElement('button');
    btnCollapse.className = 'kj-btn';
    btnCollapse.textContent = 'Collapse All';
    const btnExpand = document.createElement('button');
    btnExpand.className = 'kj-btn';
    btnExpand.textContent = 'Expand All';
    const filterInput = document.createElement('input');
    filterInput.className = 'kj-filter';
    filterInput.placeholder = 'Filter JSON';
    toolbar.append(btnSave, btnCopy, btnCollapse, btnExpand, filterInput);

    // Body
    const body = document.createElement('div');
    body.className = 'kj-body';
    const treeWrap = document.createElement('div');
    const rawWrap = document.createElement('pre');
    rawWrap.className = 'kj-raw';
    rawWrap.textContent = pretty;
    rawWrap.style.display = 'none';
    body.append(treeWrap, rawWrap);

    // Breadcrumb
    const crumb = document.createElement('div');
    crumb.className = 'kj-crumb';
    crumb.textContent = Array.isArray(parsed) ? '[] root' : '{} root';

    shell.append(tabs, toolbar, body, crumb);
    document.body.appendChild(shell);

    let selectedRow = null;
    const nodeRecords = [];

    function valType(v) {
      if (v === null) return 'null';
      if (Array.isArray(v)) return 'array';
      return typeof v;
    }

    function summarize(v) {
      if (Array.isArray(v)) return `[ ${v.length} item${v.length === 1 ? '' : 's'} ]`;
      const keys = Object.keys(v);
      return `{ ${keys.length} key${keys.length === 1 ? '' : 's'} }`;
    }

    function renderNode(parentEl, key, value, depth, path, isArrItem) {
      const t = valType(value);
      const isContainer = t === 'object' || t === 'array';
      const row = document.createElement('div');
      row.className = 'kj-row';
      row.style.paddingLeft = `${12 + depth * 18}px`;

      const twisty = document.createElement('span');
      twisty.className = 'kj-twisty';
      twisty.textContent = isContainer ? '▾' : '';
      row.appendChild(twisty);

      if (key !== null) {
        const keyEl = document.createElement('span');
        keyEl.className = isArrItem ? 'kj-idx' : 'kj-key';
        keyEl.textContent = `${key}:`;
        row.appendChild(keyEl);
      }

      const valEl = document.createElement('span');
      let searchText = `${key === null ? '' : key} `;
      if (isContainer) {
        valEl.className = 'kj-summary';
        valEl.textContent = '';
        searchText += summarize(value);
      } else if (t === 'string') {
        valEl.className = 'kj-str';
        valEl.textContent = JSON.stringify(value);
        searchText += value;
      } else if (t === 'number') {
        valEl.className = 'kj-num';
        valEl.textContent = String(value);
        searchText += String(value);
      } else if (t === 'boolean') {
        valEl.className = 'kj-bool';
        valEl.textContent = String(value);
        searchText += String(value);
      } else {
        valEl.className = 'kj-null';
        valEl.textContent = 'null';
        searchText += 'null';
      }
      row.appendChild(valEl);
      parentEl.appendChild(row);

      let childBox = null;
      const rec = {
        row,
        twisty,
        valEl,
        childBox: null,
        collapsed: false,
        searchText: searchText.toLowerCase(),
        isContainer,
        value,
        depth,
        path,
      };
      nodeRecords.push(rec);

      function setCollapsed(state) {
        if (!isContainer) return;
        rec.collapsed = state;
        twisty.textContent = state ? '▸' : '▾';
        valEl.textContent = state ? summarize(value) : '';
        if (childBox) childBox.style.display = state ? 'none' : '';
      }
      rec.setCollapsed = setCollapsed;

      row.addEventListener('click', () => {
        if (selectedRow) selectedRow.classList.remove('selected');
        row.classList.add('selected');
        selectedRow = row;
        const typeTag = t === 'array' ? '[]' : t === 'object' ? '{}' : t === 'string' ? 'abc' : '#';
        crumb.innerHTML = '';
        const parts = path.length ? path : ['root'];
        const prefix = document.createTextNode(`${Array.isArray(parsed) ? '[]' : '{}'} `);
        crumb.appendChild(prefix);
        parts.forEach((p, idx) => {
          if (idx > 0) crumb.appendChild(document.createTextNode(' > '));
          const span = document.createElement(idx === parts.length - 1 ? 'b' : 'span');
          span.textContent = idx === parts.length - 1 ? `${typeTag} ${p}` : p;
          crumb.appendChild(span);
        });
        if (isContainer) setCollapsed(!rec.collapsed);
      });

      if (isContainer) {
        childBox = document.createElement('div');
        rec.childBox = childBox;
        parentEl.appendChild(childBox);
        if (Array.isArray(value)) {
          value.forEach((item, idx) => renderNode(childBox, idx, item, depth + 1, [...path, String(idx)], true));
        } else {
          Object.keys(value).forEach((k) => renderNode(childBox, k, value[k], depth + 1, [...path, k], false));
        }
      }
    }

    if (Array.isArray(parsed)) {
      parsed.forEach((item, idx) => renderNode(treeWrap, idx, item, 0, [String(idx)], true));
    } else {
      Object.keys(parsed).forEach((k) => renderNode(treeWrap, k, parsed[k], 0, [k], false));
    }

    tabJson.addEventListener('click', () => {
      tabJson.classList.add('active');
      tabRaw.classList.remove('active');
      treeWrap.style.display = '';
      rawWrap.style.display = 'none';
      toolbar.style.display = '';
    });
    tabRaw.addEventListener('click', () => {
      tabRaw.classList.add('active');
      tabJson.classList.remove('active');
      treeWrap.style.display = 'none';
      rawWrap.style.display = '';
      toolbar.style.display = 'none';
    });

    btnSave.addEventListener('click', () => {
      const blob = new Blob([pretty], { type: 'application/json' });
      const a = document.createElement('a');
      a.href = URL.createObjectURL(blob);
      const seg = (location.pathname.split('/').pop() || 'data').replace(/[^a-zA-Z0-9._-]/g, '_');
      a.download = seg.toLowerCase().endsWith('.json') ? seg : `${seg}.json`;
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 2000);
    });

    btnCopy.addEventListener('click', async () => {
      try {
        await navigator.clipboard.writeText(pretty);
        btnCopy.textContent = 'Copied!';
        setTimeout(() => { btnCopy.textContent = 'Copy'; }, 1200);
      } catch (_) {}
    });

    btnCollapse.addEventListener('click', () => {
      nodeRecords.forEach((r) => { if (r.isContainer) r.setCollapsed(true); });
    });
    btnExpand.addEventListener('click', () => {
      nodeRecords.forEach((r) => { if (r.isContainer) r.setCollapsed(false); });
    });

    filterInput.addEventListener('input', () => {
      const q = filterInput.value.trim().toLowerCase();
      if (!q) {
        nodeRecords.forEach((r) => r.row.classList.remove('hidden'));
        return;
      }
      nodeRecords.forEach((r) => {
        if (r.isContainer) {
          r.setCollapsed(false);
          r.row.classList.remove('hidden');
        } else {
          r.row.classList.toggle('hidden', !r.searchText.includes(q));
        }
      });
    });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', tryInit, { once: true });
  } else {
    tryInit();
  }
})();
