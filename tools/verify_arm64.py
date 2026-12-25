#!/usr/bin/env python3
"""Stage 14 ARM64 cross-compile verifier for Laras.

Emits C from Laras sources using the sealed E1 seed, cross-compiles and links
with `clang -target aarch64-w64-mingw32`, and validates the PE/COFF header
Machine field equals 0xAA64 (IMAGE_FILE_MACHINE_ARM64).
Runtime execution is reported honestly as WAIT on non-ARM64 hosts.
"""

from __future__ import annotations

import os
import platform
import shutil
import struct
import subprocess
import sys
import tempfile
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent
IMAGE_FILE_MACHINE_ARM64 = 0xAA64


def find_clang() -> str:
    cc = shutil.which("clang")
    if cc:
        return cc
    local = Path(os.environ.get("LOCALAPPDATA", "")) / "Microsoft" / "WinGet" / "Packages"
    for p in local.glob("MartinStorsjo.LLVM-MinGW.UCRT_*/*/bin/clang.exe"):
        return str(p)
    raise RuntimeError("clang not found")


def read_pe_machine(path: Path) -> int:
    data = path.read_bytes()
    assert data[:2] == b"MZ", "missing MZ header"
    pe_off = struct.unpack_from("<I", data, 0x3C)[0]
    assert data[pe_off : pe_off + 4] == b"PE\x00\x00", "missing PE signature"
    return struct.unpack_from("<H", data, pe_off + 4)[0]


def main() -> int:
    if len(sys.argv) < 3:
        print("usage: verify_arm64.py <e1-seed> <sysroot-dir>", file=sys.stderr)
        return 2
    e1 = sys.argv[1]
    sysroot = sys.argv[2]
    cc = find_clang()

    targets = [
        ("business_sim", ROOT / "examples" / "business_sim" / "main.laras"),
        ("embedded_blink", ROOT / "examples" / "embedded_blink" / "main.laras"),
    ]
    with tempfile.TemporaryDirectory(prefix="laras_arm64_") as td:
        work = Path(td)
        for name, src in targets:
            c_out = work / f"{name}.c"
            exe_out = work / f"{name}_arm64.exe"
            r1 = subprocess.run([e1, sysroot, "emit-c", str(src), str(c_out), "stage14-arm64"], capture_output=True, text=True)
            if r1.returncode != 0:
                raise RuntimeError(f"{name} emit-c failed ({r1.returncode}): {r1.stderr.strip()}")
            r2 = subprocess.run(
                [cc, "-target", "aarch64-w64-mingw32", "-O2", "-w", str(c_out), "-o", str(exe_out)],
                capture_output=True,
                text=True,
            )
            if r2.returncode != 0:
                raise RuntimeError(f"{name} arm64 link failed ({r2.returncode}): {r2.stderr.strip()}")
            machine = read_pe_machine(exe_out)
            if machine != IMAGE_FILE_MACHINE_ARM64:
                raise RuntimeError(f"{name} unexpected PE machine: 0x{machine:04X}")
            print(f"ARM64_LINK_{name.upper()}: PASS (bytes={exe_out.stat().st_size}, machine=0x{machine:04X})")

    arch = platform.machine().lower()
    if arch in ("arm64", "aarch64"):
        print("ARM64_EXEC: READY")
    else:
        print(f"ARM64_EXEC: WAIT (host arch={arch}, no qemu-aarch64)")
    print("ARM64_BUILD_VERIFY: PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
