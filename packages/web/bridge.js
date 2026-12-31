// Minimal Laras Web host bridge (~1 KB).
// Connects declarative `data-action` elements to the Laras backend HTTP API
// and applies fine-grained DOM text updates without a Virtual DOM.
(() => {
  const countEl = document.getElementById("counter-val");
  const doubledEl = document.getElementById("doubled-val");
  const stockEl = document.getElementById("stock-val");
  const statusEl = document.getElementById("status-msg");

  function setText(el, val) {
    if (el) el.textContent = String(val);
  }

  async function callApi(path, body) {
    try {
      const res = await fetch(path, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: body ? JSON.stringify(body) : "{}",
      });
      const data = await res.json();
      if (!res.ok) {
        setText(statusEl, `Error ${res.status}: ${data.error?.message || "request failed"}`);
        return null;
      }
      return data;
    } catch (err) {
      setText(statusEl, `Network error: ${err.message}`);
      return null;
    }
  }

  document.addEventListener("click", async (ev) => {
    const btn = ev.target.closest("[data-action]");
    if (!btn) return;
    const action = btn.getAttribute("data-action");
    if (action === "inc") {
      const data = await callApi("/api/inc");
      if (data) {
        setText(countEl, data.count);
        if (typeof data.doubled !== "undefined") setText(doubledEl, data.doubled);
        setText(statusEl, `Counter updated to ${data.count} (doubled: ${data.doubled}, evals: ${data.evals})`);
      }
    } else if (action === "buy-4") {
      const data = await callApi("/api/sales", { qty: 4 });
      if (data) {
        setText(stockEl, data.remaining_stock);
        setText(statusEl, `Sale committed. Stock left: ${data.remaining_stock}`);
      }
    }
  });
})();
