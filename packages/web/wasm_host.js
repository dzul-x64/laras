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
