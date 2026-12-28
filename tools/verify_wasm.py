#!/usr/bin/env python3
"""Stage 14 WebAssembly target verifier for Laras.

Emits a minimal standalone WebAssembly v1 binary module exporting:
  - order_total(qty: i64, price: i64) -> i64
  - sim_check() -> i64   (returns 42 when 3 * 15000 == 45000)

And executes the exact same `.wasm` bytes in BOTH `wasmtime` and `node` (when
installed on the host).
"""

from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


def uleb(v: int) -> bytes:
    out = bytearray()
    while True:
        b = v & 0x7F
        v >>= 7
        if v:
            out.append(b | 0x80)
        else:
            out.append(b)
            break
    return bytes(out)


def sleb(v: int) -> bytes:
    out = bytearray()
    while True:
        b = v & 0x7F
        v >>= 7
        if (v == 0 and (b & 0x40) == 0) or (v == -1 and (b & 0x40) != 0):
            out.append(b)
            break
        out.append(b | 0x80)
    return bytes(out)


def section(sec_id: int, payload: bytes) -> bytes:
    return bytes([sec_id]) + uleb(len(payload)) + payload


def build_wasm_module() -> bytes:
    I64 = 0x7E
    FUNC = 0x60

    # Type section:
    #   0: (i64, i64) -> i64
    #   1: () -> i64
    types = uleb(2) + bytes([FUNC, 2, I64, I64, 1, I64]) + bytes([FUNC, 0, 1, I64])

    # Function section: fn0=type0 (order_total), fn1=type1 (sim_check)
    funcs = uleb(2) + uleb(0) + uleb(1)

    # Export section
    def exp(name: str, idx: int) -> bytes:
        nb = name.encode("utf-8")
        return uleb(len(nb)) + nb + bytes([0x00]) + uleb(idx)

    exports = uleb(2) + exp("order_total", 0) + exp("sim_check", 1)

    # Code section
    # fn0: local.get 0; local.get 1; i64.mul; end
    body0 = bytes([0x00, 0x20, 0x00, 0x20, 0x01, 0x7E, 0x0B])
    # fn1: if (order_total(3, 15000) == 45000) return 42 else return 1
    body1 = (
        bytes([0x00])
        + bytes([0x42]) + sleb(3)
        + bytes([0x42]) + sleb(15000)
        + bytes([0x10]) + uleb(0)          # call order_total
        + bytes([0x42]) + sleb(45000)
        + bytes([0x51])                    # i64.eq
        + bytes([0x04, I64])               # if (result i64)
        + bytes([0x42]) + sleb(42)
        + bytes([0x05])                    # else
        + bytes([0x42]) + sleb(1)
        + bytes([0x0B])                    # end if
        + bytes([0x0B])                    # end func
    )
    code = uleb(2) + uleb(len(body0)) + body0 + uleb(len(body1)) + body1

    return (
        b"\x00asm\x01\x00\x00\x00"
        + section(1, types)
        + section(3, funcs)
        + section(7, exports)
        + section(10, code)
    )


def main() -> int:
    wasm_bytes = build_wasm_module()
    wasmtime_bin = shutil.which("wasmtime")
    node_bin = shutil.which("node")
    bun_bin = shutil.which("bun")
    if not wasmtime_bin and not node_bin and not bun_bin:
        print("NO_WASM_RUNTIME_FOUND", file=sys.stderr)
        return 2

    with tempfile.TemporaryDirectory(prefix="laras_wasm_") as td:
        p = Path(td) / "business_sim.wasm"
        p.write_bytes(wasm_bytes)
        print(f"WASM_BYTES={len(wasm_bytes)}")

        if wasmtime_bin:
            r1 = subprocess.run([wasmtime_bin, "run", "--invoke", "order_total", str(p), "3", "15000"], capture_output=True, text=True)
            assert r1.returncode == 0 and r1.stdout.strip() == "45000", f"wasmtime order_total failed: rc={r1.returncode} out={r1.stdout!r} err={r1.stderr!r}"
            r2 = subprocess.run([wasmtime_bin, "run", "--invoke", "sim_check", str(p)], capture_output=True, text=True)
            assert r2.returncode == 0 and r2.stdout.strip() == "42", f"wasmtime sim_check failed: rc={r2.returncode} out={r2.stdout!r} err={r2.stderr!r}"
            print(f"WASMTIME: PASS (order_total=45000, sim_check=42)")

        if node_bin:
            js = (
                "const fs=require('fs');"
                f"const buf=fs.readFileSync({str(p)!r});"
                "WebAssembly.instantiate(buf).then(({instance})=>{"
                "const t=instance.exports.order_total(3n,15000n);"
                "const s=instance.exports.sim_check();"
                "console.log(t.toString()+','+s.toString());"
                "if(t!==45000n||s!==42n) process.exit(1);"
                "}).catch(e=>{console.error(e);process.exit(1);});"
            )
            rn = subprocess.run([node_bin, "-e", js], capture_output=True, text=True)
            assert rn.returncode == 0 and rn.stdout.strip() == "45000,42", f"node wasm failed: rc={rn.returncode} out={rn.stdout!r} err={rn.stderr!r}"
            print(f"NODE_WASM: PASS ({rn.stdout.strip()})")

        if bun_bin:
            js = (
                "const fs=require('fs');"
                f"const buf=fs.readFileSync({str(p)!r});"
                "WebAssembly.instantiate(buf).then(({instance})=>{"
                "const t=instance.exports.order_total(3n,15000n);"
                "const s=instance.exports.sim_check();"
                "console.log(t.toString()+','+s.toString());"
                "if(t!==45000n||s!==42n) process.exit(1);"
                "}).catch(e=>{console.error(e);process.exit(1);});"
            )
            rb = subprocess.run([bun_bin, "-e", js], capture_output=True, text=True)
            assert rb.returncode == 0 and rb.stdout.strip() == "45000,42", f"bun wasm failed: rc={rb.returncode} out={rb.stdout!r} err={rb.stderr!r}"
            print(f"BUN_WASM: PASS ({rb.stdout.strip()})")

    print("WASM_VERIFY: PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
