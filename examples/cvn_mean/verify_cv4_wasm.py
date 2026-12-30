#!/usr/bin/env python3
"""CV4 verifier: compile examples/cvn_mean/src/cvn_wasm.laras with Laras,
emit cvn_mean.wasm, and execute it on node and bun."""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

JS = r"""
const fs = require('fs');
const bytes = fs.readFileSync(process.argv[1]);
const mod = new WebAssembly.Module(bytes);
const inst = new WebAssembly.Instance(mod, {});
const { mean_int, mean_rem } = inst.exports;
const r1 = [mean_int(240n, 3n).toString(), mean_rem(240n, 3n).toString()];
const r2 = [mean_int(3n, 2n).toString(), mean_rem(3n, 2n).toString()];
const r3 = [mean_int(270n, 3n).toString(), mean_rem(270n, 3n).toString()];
let trapped = false;
try { mean_int(10n, 0n); } catch (e) { trapped = true; }
if (r1.join(',') !== '80,0' || r2.join(',') !== '1,1' || r3.join(',') !== '90,0' || !trapped) {
  console.error('FAIL', { r1, r2, r3, trapped });
  process.exit(1);
}
console.log('PASS', { r1, r2, r3, trapped, bytes: bytes.length });
"""


def main() -> int:
    laras = os.environ.get("LARAS_BIN", "laras")
    src = Path(__file__).resolve().parent / "src" / "cvn_wasm.laras"
    with tempfile.TemporaryDirectory() as td:
        emitter = Path(td) / "cvn_wasm"
        wasm_out = Path(td) / "cvn_mean.wasm"
        subprocess.run([laras, "build", str(src), str(emitter)], check=True)
        subprocess.run([str(emitter), str(wasm_out)], check=True)
        size = wasm_out.stat().st_size
        print(f"CV4_WASM_EMITTED={size} bytes")
        ran = 0
        for host in ("node", "bun"):
            exe = shutil.which(host)
            if not exe:
                print(f"{host.upper()}_CV4: SKIP (not installed)")
                continue
            p = subprocess.run([exe, "-e", JS, str(wasm_out)], capture_output=True, text=True)
            print(f"{host.upper()}_CV4: {p.stdout.strip()} {p.stderr.strip()}".strip())
            if p.returncode != 0:
                return 1
            ran += 1
        if ran == 0:
            print("CV4_VERIFY: SKIP (no WASM host)")
            return 2
        print(f"CV4_VERIFY: PASS ({ran} hosts)")
        return 0


if __name__ == "__main__":
    sys.exit(main())
