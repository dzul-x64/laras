// Laras Reactive Component Runtime (`packages/web/runtime.js`).
// Fine-grained signals (Solid/Svelte 5/Vue style) + keyed DOM reconciliation (React/Vue/Svelte parity).
// Zero external dependencies; opt-in (default SSR remains 0 KB JS).
(() => {
  let activeEffect = null;
  let batchDepth = 0;
  const pendingEffects = new Set();

  function runEffect(eff) {
    cleanupEffect(eff);
    const prev = activeEffect;
    activeEffect = eff;
    try {
      const teardown = eff.fn();
      if (typeof teardown === "function") eff.teardown = teardown;
    } finally {
      activeEffect = prev;
    }
  }

  function cleanupEffect(eff) {
    if (eff.teardown) {
      try { eff.teardown(); } finally { eff.teardown = null; }
    }
    for (const subs of eff.deps) subs.delete(eff);
    eff.deps.clear();
  }

  function notify(subs) {
    const snapshot = Array.from(subs);
    for (const eff of snapshot) {
      if (batchDepth > 0) pendingEffects.add(eff);
      else runEffect(eff);
    }
  }

  function signal(initialValue) {
    let value = initialValue;
    const subs = new Set();
    const read = () => {
      if (activeEffect) {
        subs.add(activeEffect);
        activeEffect.deps.add(subs);
      }
      return value;
    };
    const write = (next) => {
      const resolved = typeof next === "function" ? next(value) : next;
      if (Object.is(value, resolved)) return value;
      value = resolved;
      notify(subs);
      return value;
    };
    read.set = write;
    read.peek = () => value;
    return [read, write];
  }

  function effect(fn) {
    const eff = { fn, deps: new Set(), teardown: null };
    runEffect(eff);
    return () => cleanupEffect(eff);
  }

  function computed(fn) {
    const [get, set] = signal(undefined);
    const dispose = effect(() => set(fn()));
    const read = () => get();
    read.dispose = dispose;
    return read;
  }

  function batch(fn) {
    batchDepth += 1;
    try {
      return fn();
    } finally {
      batchDepth -= 1;
      if (batchDepth === 0 && pendingEffects.size > 0) {
        const queue = Array.from(pendingEffects);
        pendingEffects.clear();
        for (const eff of queue) runEffect(eff);
      }
    }
  }

  // Keyed list reconciliation preserving DOM node identity across insert, reorder, and delete.
  function renderList(container, getItems, keyFn, renderItem) {
    const nodeMap = new Map();
    const disposeMap = new Map();
    return effect(() => {
      const items = getItems() || [];
      const nextKeys = new Set();
      let cursor = container.firstChild;
      for (let i = 0; i < items.length; i++) {
        const item = items[i];
        const key = keyFn(item, i);
        nextKeys.add(key);
        let node = nodeMap.get(key);
        if (!node) {
          const cleanups = [];
          const prevMount = window.__laras_mount_ctx;
          window.__laras_mount_ctx = cleanups;
          try {
            node = renderItem(item, i);
          } finally {
            window.__laras_mount_ctx = prevMount;
          }
          nodeMap.set(key, node);
          disposeMap.set(key, cleanups);
        }
        if (node !== cursor) {
          container.insertBefore(node, cursor);
        } else {
          cursor = cursor.nextSibling;
        }
      }
      for (const [oldKey, oldNode] of Array.from(nodeMap.entries())) {
        if (!nextKeys.has(oldKey)) {
          const cleanups = disposeMap.get(oldKey) || [];
          for (const fn of cleanups) { try { fn(); } catch {} }
          disposeMap.delete(oldKey);
          nodeMap.delete(oldKey);
          if (oldNode.parentNode === container) container.removeChild(oldNode);
        }
      }
    });
  }

  function onCleanup(fn) {
    if (window.__laras_mount_ctx && typeof fn === "function") {
      window.__laras_mount_ctx.push(fn);
    }
  }

  window.Laras = Object.assign(window.Laras || {}, {
    signal,
    computed,
    effect,
    batch,
    renderList,
    onCleanup,
  });
})();
