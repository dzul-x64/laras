// Opt-in dev-only Laras HMR client over Server-Sent Events (`/__laras_hmr`).
// Hot-swaps `<link rel="stylesheet">` without losing DOM/JS state; reloads only on JS/route edits.
(() => {
  if (typeof EventSource === "undefined") return;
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

  source.addEventListener("css-update", (event) => {
    try {
      swapStylesheet(JSON.parse(event.data));
    } catch {
      swapStylesheet({ v: Date.now() });
    }
  });

  source.addEventListener("js-update", () => location.reload());
  source.addEventListener("full-reload", () => location.reload());
})();
