#!/usr/bin/env python3
"""Stage 15 embedded/minimal-footprint verifier for Laras.

Compiles examples/embedded_blink/main.laras with emit-c + clang -Os -s,
verifies zero floating-point tokens in the emitted C, enforces binary size
<= 65536 bytes, and executes the resulting binary expecting exit code 0.
"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent


def find_clang() -> str:
    cc = shutil.which("clang")
    if cc:
        return cc
    local = Path(os.environ.get("LOCALAPPDATA", "")) / "Microsoft" / "WinGet" / "Packages"
    for p in local.glob("MartinStorsjo.LLVM-MinGW.UCRT_*/*/bin/clang.exe"):
        return str(p)
    raise RuntimeError("clang not found")


def main() -> int:
    if len(sys.argv) < 3:
        print("usage: verify_embed.py <e1-seed> <sysroot-dir>", file=sys.stderr)
        return 2
    e1 = sys.argv[1]
    sysroot = sys.argv[2]
    cc = find_clang()
    src = ROOT / "examples" / "embedded_blink" / "main.laras"

    with tempfile.TemporaryDirectory(prefix="laras_embed_") as td:
        work = Path(td)
        c_out = work / "embed.c"
        exe_out = work / ("embed.exe" if os.name == "nt" else "embed.elf")

        r1 = subprocess.run([e1, sysroot, "emit-c", str(src), str(c_out), "stage15-embed"], capture_output=True, text=True)
        if r1.returncode != 0:
            raise RuntimeError(f"emit-c failed ({r1.returncode}): {r1.stderr.strip()}")

        c_text = c_out.read_text(encoding="utf-8")
        has_float = bool(re.search(r"\b(float|double)\b", c_text))
        if has_float:
            raise RuntimeError("embedded C output unexpectedly contains float/double")

        r2 = subprocess.run([cc, "-Os", "-s", "-w", str(c_out), "-o", str(exe_out)], capture_output=True, text=True)
        if r2.returncode != 0:
            raise RuntimeError(f"clang failed ({r2.returncode}): {r2.stderr.strip()}")

        size = exe_out.stat().st_size
        if size > 65536:
            raise RuntimeError(f"embedded binary too large: {size} bytes > 65536")

        r3 = subprocess.run([str(exe_out)], capture_output=True)
        if r3.returncode != 0:
            raise RuntimeError(f"embedded binary exited {r3.returncode}")

        print(f"EMBED_BLINK: PASS (bytes={size}, has_float=False, rc=0)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
