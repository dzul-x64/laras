// Opt-in dev-only Laras HMR client over Server-Sent Events (`/__laras_hmr`).
// Supports CSS hot-swap (`css-update`) and state-preserving Fast Refresh (`module-refresh`).
(() => {
  if (typeof EventSource === "undefined") return;
  window.__laras_state = window.__laras_state || {};
  window.__laras_refresh_count = window.__laras_refresh_count || 0;
  const source = new EventSource("/__laras_hmr");

  function swapStylesheet(payload) {
    const version = payload && payload.v ? String(payload.v) : String(Date.now());
    const targetPath = (payload && payload.path) || "";
    const links = document.querySelectorAll('link[rel="stylesheet"]');
    for (const link of links) {
      const href = link.getAttribute("href") || "";
      if (!targetPath || href.includes(targetPath)) {
        const base = href.split("?")[0];
        link.setAttribute("href", `${base}?v=${version}`);
      }
    }
  }

  async function fastRefreshModule(payload) {
    if (!payload || !payload.path || typeof window.__laras_on_refresh !== "function") {
      location.reload();
      return;
    }
    const version = payload.v ? String(payload.v) : String(Date.now());
    const prevState = Object.assign({}, window.__laras_state);
    try {
      const mod = await import(`${payload.path}?v=${version}`);
      window.__laras_on_refresh(mod, prevState);
      window.__laras_refresh_count += 1;
    } catch {
      location.reload();
    }
  }

  source.addEventListener("css-update", (event) => {
    try {
      swapStylesheet(JSON.parse(event.data));
    } catch {
      swapStylesheet({ v: Date.now() });
    }
  });

  source.addEventListener("module-refresh", (event) => {
    try {
      fastRefreshModule(JSON.parse(event.data));
    } catch {
      location.reload();
    }
  });

  source.addEventListener("js-update", () => location.reload());
  source.addEventListener("full-reload", () => location.reload());
})();
