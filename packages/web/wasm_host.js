// Explicit WASM-to-DOM host import loader for Laras Web (bounded linear memory, zero GC).
// Matches Laras WASM contract: explicit imports + bounded memory (max 1 page = 65536 bytes).
export async function mountLarasWasm(wasmBytes, doc = globalThis.document) {
  let memory = null;
  const decoder = new TextDecoder("utf-8", { fatal: false });
  const textState = new Map();

  function readUtf8(ptr, len) {
    if (!memory) throw new Error("WASM memory not initialized");
    const view = new Uint8Array(memory.buffer);
    if (ptr < 0 || len < 0 || ptr + len > view.length) {
      throw new RangeError(`WASM memory out of bounds: ptr=${ptr}, len=${len}, size=${view.length}`);
    }
    return decoder.decode(view.subarray(ptr, ptr + len));
  }

  const imports = {
    env: {
      // Explicit compiler-emitted runtime imports
      print_u64(v) {
        const s = String(v);
        textState.set("__stdout", (textState.get("__stdout") || "") + s);
      },
      print_str(ptr, len) {
        const s = readUtf8(ptr, len);
        textState.set("__stdout", (textState.get("__stdout") || "") + s);
      },
      // Explicit DOM mutation imports (direct fine-grained updates, no Virtual DOM)
      dom_set_text(idPtr, idLen, valPtr, valLen) {
        const id = readUtf8(idPtr, idLen);
        const val = readUtf8(valPtr, valLen);
        textState.set(id, val);
        if (doc && typeof doc.getElementById === "function") {
          const el = doc.getElementById(id);
          if (el) el.textContent = val;
        }
      },
      dom_set_attr(idPtr, idLen, attrPtr, attrLen, valPtr, valLen) {
        const id = readUtf8(idPtr, idLen);
        const attr = readUtf8(attrPtr, attrLen);
        const val = readUtf8(valPtr, valLen);
        if (doc && typeof doc.getElementById === "function") {
          const el = doc.getElementById(id);
          if (el) el.setAttribute(attr, val);
        }
      },
      dom_set_counter_u64(val) {
        const s = String(val);
        textState.set("counter-val", s);
        textState.set("doubled-val", String(BigInt(val) * 2n));
        if (doc && typeof doc.getElementById === "function") {
          const c = doc.getElementById("counter-val");
          const d = doc.getElementById("doubled-val");
          if (c) c.textContent = s;
          if (d) d.textContent = String(BigInt(val) * 2n);
        }
      },
    },
  };

  const { instance } = await WebAssembly.instantiate(wasmBytes, imports);
  if (instance.exports && instance.exports.memory) {
    memory = instance.exports.memory;
  }
  return {
    instance,
    exports: instance.exports,
    getTextState: () => Object.fromEntries(textState),
    getMemoryBytes: () => (memory ? memory.buffer.byteLength : 0),
  };
}

// Leptos-style hierarchical hydration ID (`"{parent}-{index}"`) so SSR and WASM
// island scopes remain deterministic even when islands are nested.
export function nextIslandId(parentId, index) {
  const safeParent = String(parentId || "root");
  return `${safeParent}-${Number(index) || 0}`;
}

// Qwik-style resumable state parser: reads `data-signal-state` JSON without
// re-executing a virtual component tree.
export function parseIslandState(islandEl) {
  if (!islandEl || typeof islandEl.getAttribute !== "function") return {};
  const raw = islandEl.getAttribute("data-signal-state");
  if (!raw) return {};
  try {
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === "object" ? parsed : {};
  } catch {
    return {};
  }
}

// Astro-style 5-schedule selective island hydration (`load`, `idle`, `visible`, `media`, `only`).
// Returns `{ schedule, islandId, cancel }` so callers can abort cleanly on unmount.
export function scheduleIslandHydration(islandEl, hydrateFn, env = globalThis) {
  const scheduleAttr = (islandEl && typeof islandEl.getAttribute === "function"
    ? islandEl.getAttribute("data-hydrate")
    : "") || "load";
  const schedule = scheduleAttr.split(":")[0].trim() || "load";
  const mediaQuery = schedule === "media" ? scheduleAttr.slice(6).trim() : "";
  const islandId = (islandEl && typeof islandEl.getAttribute === "function"
    ? islandEl.getAttribute("data-island-id")
    : "") || "root-0";
  const initialState = parseIslandState(islandEl);

  let hydrated = false;
  let cancelled = false;
  let cleanup = () => {};

  const runOnce = () => {
    if (hydrated || cancelled) return;
    hydrated = true;
    hydrateFn({ islandEl, islandId, schedule, initialState });
  };

  if (schedule === "load" || schedule === "only") {
    runOnce();
  } else if (schedule === "idle") {
    if (env && typeof env.requestIdleCallback === "function") {
      const id = env.requestIdleCallback(runOnce);
      cleanup = () => {
        if (typeof env.cancelIdleCallback === "function") env.cancelIdleCallback(id);
      };
    } else if (env && typeof env.setTimeout === "function") {
      const id = env.setTimeout(runOnce, 0);
      cleanup = () => {
        if (typeof env.clearTimeout === "function") env.clearTimeout(id);
      };
    } else {
      runOnce();
    }
  } else if (schedule === "visible") {
    if (env && typeof env.IntersectionObserver === "function") {
      const observer = new env.IntersectionObserver((entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          observer.disconnect();
          runOnce();
        }
      });
      observer.observe(islandEl);
      cleanup = () => observer.disconnect();
    } else {
      runOnce();
    }
  } else if (schedule === "media") {
    if (mediaQuery && env && typeof env.matchMedia === "function") {
      const mql = env.matchMedia(mediaQuery);
      if (mql.matches) {
        runOnce();
      } else {
        const listener = (event) => {
          if (event.matches) {
            if (typeof mql.removeEventListener === "function") {
              mql.removeEventListener("change", listener);
            }
            runOnce();
          }
        };
        if (typeof mql.addEventListener === "function") {
          mql.addEventListener("change", listener);
          cleanup = () => mql.removeEventListener("change", listener);
        }
      }
    } else {
      runOnce();
    }
  } else {
    runOnce();
  }

  return {
    schedule,
    islandId,
    isHydrated: () => hydrated,
    cancel: () => {
      cancelled = true;
      cleanup();
    },
  };
}

// Discover and schedule every `<laras-island>` inside `doc`.
export function hydrateAllIslands(doc = globalThis.document, hydrateFn, env = globalThis) {
  if (!doc || typeof doc.querySelectorAll !== "function") return [];
  const nodes = Array.from(doc.querySelectorAll("laras-island"));
  return nodes.map((node) => scheduleIslandHydration(node, hydrateFn, env));
}
