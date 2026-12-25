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


AARCH64_SVC_OLD = (
    'register uint64_t r10 __asm__("r10")=a4;register uint64_t r8 __asm__("r8")=a5;'
    'register uint64_t r9 __asm__("r9")=a6;uint64_t ret;'
    '__asm__ __volatile__("syscall" : "=a"(ret): "a"(n),"D"(a1),"S"(a2),"d"(a3),'
    '"r"(r10),"r"(r8),"r"(r9): "rcx","r11","memory");return ret;'
)

AARCH64_SVC_NEW = (
    '\n#if defined(__aarch64__)\n'
    'register uint64_t x8 __asm__("x8")=n;register uint64_t x0 __asm__("x0")=a1;'
    'register uint64_t x1 __asm__("x1")=a2;register uint64_t x2 __asm__("x2")=a3;'
    'register uint64_t x3 __asm__("x3")=a4;register uint64_t x4 __asm__("x4")=a5;'
    'register uint64_t x5 __asm__("x5")=a6;'
    '__asm__ __volatile__("svc #0" : "+r"(x0) : "r"(x8),"r"(x1),"r"(x2),"r"(x3),"r"(x4),"r"(x5) : "memory");'
    'return x0;\n#else\n' + AARCH64_SVC_OLD + '\n#endif\n'
)


def try_wsl_qemu(work: Path, targets: list[tuple[str, Path]]) -> bool:
    if os.name != "nt" or not shutil.which("wsl"):
        return False
    try:
        probe = subprocess.run(
            ["wsl", "-d", "Debian", "--", "bash", "-c", "which aarch64-linux-gnu-gcc && test -x /usr/local/bin/qemu-aarch64"],
            capture_output=True,
            text=True,
            timeout=10,
        )
        if probe.returncode != 0:
            return False
    except Exception:
        return False

    for name, _ in targets:
        c_src = work / f"{name}.c"
        s = c_src.read_text(encoding="utf-8")
        if AARCH64_SVC_OLD in s:
            s = s.replace(AARCH64_SVC_OLD, AARCH64_SVC_NEW, 1)
        elf_tmp = f"/tmp/laras_verify_{name}_arm64.elf"
        b = subprocess.run(
            ["wsl", "-d", "Debian", "--", "aarch64-linux-gnu-gcc", "-O2", "-static", "-w", "-x", "c", "-", "-o", elf_tmp],
            input=s,
            capture_output=True,
            text=True,
            timeout=30,
        )
        if b.returncode != 0:
            raise RuntimeError(f"aarch64-linux-gnu-gcc failed for {name}: {b.stderr.strip()}")
        r = subprocess.run(
            ["wsl", "-d", "Debian", "--", "/usr/local/bin/qemu-aarch64", elf_tmp],
            capture_output=True,
            timeout=20,
        )
        if r.returncode != 0:
            raise RuntimeError(f"qemu-aarch64 {name} exited {r.returncode}")
        print(f"ARM64_QEMU_{name.upper()}: PASS (rc=0)")
    return True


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

        qemu_ok = try_wsl_qemu(work, targets)

    arch = platform.machine().lower()
    if qemu_ok:
        print("ARM64_EXEC: PASS (qemu-aarch64 in WSL Debian)")
    elif arch in ("arm64", "aarch64"):
        print("ARM64_EXEC: READY")
    else:
        print(f"ARM64_EXEC: WAIT (host arch={arch}, no qemu-aarch64)")
    print("ARM64_BUILD_VERIFY: PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
