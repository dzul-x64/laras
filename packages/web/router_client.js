// Opt-in Laras client-side soft-navigation router + prefetch cache (LRU 16 URLs).
// Default SSR pages stay 0 KB JS; include this script only on pages opting into SPA transitions.
(() => {
  const MAX_CACHE = 16;
  const cache = new Map();

  function isSameOriginNavLink(anchor) {
    if (!anchor || anchor.target === "_blank" || anchor.hasAttribute("download")) return false;
    try {
      const url = new URL(anchor.href, location.href);
      return url.origin === location.origin;
    } catch {
      return false;
    }
  }

  function remember(url, html) {
    if (cache.has(url)) cache.delete(url);
    cache.set(url, html);
    if (cache.size > MAX_CACHE) {
      const oldest = cache.keys().next().value;
      cache.delete(oldest);
    }
  }

  async function fetchPage(url) {
    if (cache.has(url)) {
      const hit = cache.get(url);
      remember(url, hit);
      return hit;
    }
    const response = await fetch(url, { headers: { "X-Laras-Nav": "1" } });
    if (!response.ok) return null;
    const html = await response.text();
    remember(url, html);
    return html;
  }

  function swapMain(html) {
    const parser = new DOMParser();
    const nextDoc = parser.parseFromString(html, "text/html");
    const nextMain = nextDoc.querySelector("main") || nextDoc.body;
    const currentMain = document.querySelector("main") || document.body;
    if (!nextMain || !currentMain) return false;
    const apply = () => {
      currentMain.replaceWith(nextMain);
      if (nextDoc.title) document.title = nextDoc.title;
      window.scrollTo({ top: 0, behavior: "instant" });
    };
    if (typeof document.startViewTransition === "function") {
      document.startViewTransition(apply);
    } else {
      apply();
    }
    return true;
  }

  async function navigate(url, push = true) {
    try {
      const html = await fetchPage(url);
      if (!html || !swapMain(html)) {
        location.href = url;
        return;
      }
      if (push) history.pushState({ larasNav: true }, "", url);
    } catch {
      location.href = url;
    }
  }

  document.addEventListener("pointerenter", (event) => {
    const anchor = event.target && event.target.closest ? event.target.closest("a[data-laras-nav]") : null;
    if (isSameOriginNavLink(anchor)) fetchPage(anchor.href).catch(() => {});
  }, true);

  document.addEventListener("click", (event) => {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const anchor = event.target && event.target.closest ? event.target.closest("a[data-laras-nav]") : null;
    if (!isSameOriginNavLink(anchor)) return;
    event.preventDefault();
    navigate(anchor.href, true);
  });

  window.addEventListener("popstate", () => navigate(location.href, false));
})();
