#!/usr/bin/env python3
"""Independent A3 width & signedness mathematical oracle & native ELF verifier.

Tests EVERY required A3 witness from LARAS_A1-A7_SES_AUD_Neon_Medium_Helium_Medium.md
on real compiled static ELF64 binaries across --opt none, fold, copy, all.
Distinguishes normal stdout value 132 (rc=0) from ud2 SIGILL trap (rc=132).
"""
from __future__ import annotations

import os
import signal
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LARAS = Path(os.environ.get("LARAS_BIN", str(ROOT / "compiler/target/release/laras")))

# Exact mathematical ranges (arbitrary precision Python ints)
RANGES = {
    "u8": (0, 255),
    "i8": (-128, 127),
    "u16": (0, 65535),
    "i16": (-32768, 32767),
    "u32": (0, (1 << 32) - 1),
    "i32": (-(1 << 31), (1 << 31) - 1),
    "u64": (0, (1 << 64) - 1),
    "i64": (-(1 << 63), (1 << 63) - 1),
}

def oracle_checked(ty: str, op: str, a: int, b: int) -> tuple[str, int | None]:
    lo, hi = RANGES[ty]
    if op == "+":
        res = a + b
    elif op == "-":
        res = a - b
    elif op == "*":
        res = a * b
    else:
        raise ValueError(op)
    if lo <= res <= hi:
        return ("val", res)
    return ("trap", None)

def oracle_wrapping_add(ty: str, a: int, b: int) -> tuple[str, int]:
    lo, hi = RANGES[ty]
    mod = hi - lo + 1
    return ("val", (a + b) % mod)

CASES = [
    # (id, src_body, fn_name, ty, op_kind, a, b)
    ("u8_mul_15_17", "pub fn f(a: u8, b: u8) -> u8:\n    return a * b\n", "f", "u8", "*", 15, 17),
    ("u8_mul_16_16", "pub fn f(a: u8, b: u8) -> u8:\n    return a * b\n", "f", "u8", "*", 16, 16),
    ("u8_mul_255_2", "pub fn f(a: u8, b: u8) -> u8:\n    return a * b\n", "f", "u8", "*", 255, 2),
    ("u8_mul_0_255", "pub fn f(a: u8, b: u8) -> u8:\n    return a * b\n", "f", "u8", "*", 0, 255),
    ("u8_add_127_1", "pub fn f(a: u8, b: u8) -> u8:\n    return a + b\n", "f", "u8", "+", 127, 1),
    ("u8_add_255_1", "pub fn f(a: u8, b: u8) -> u8:\n    return a + b\n", "f", "u8", "+", 255, 1),
    ("u8_sub_0_1", "pub fn f(a: u8, b: u8) -> u8:\n    return a - b\n", "f", "u8", "-", 0, 1),
    ("u8_normal_132", "pub fn f(a: u8, b: u8) -> u8:\n    return a + b\n", "f", "u8", "+", 130, 2),
    ("u8_wrap_add_255_1", "pub fn f(a: u8, b: u8) -> u8:\n    return wrapping.add(a, b)\n", "f", "u8", "w+", 255, 1),
    ("i8_add_127_1", "pub fn f(a: i8, b: i8) -> i8:\n    return a + b\n", "f", "i8", "+", 127, 1),
    ("i8_mul_m128_m1", "pub fn f(a: i8, b: i8) -> i8:\n    return a * b\n", "f", "i8", "*", -128, -1),
    ("i8_add_m2_1", "pub fn f(a: i8, b: i8) -> i8:\n    return a + b\n", "f", "i8", "+", -2, 1),
    ("i8_sub_m128_1", "pub fn f(a: i8, b: i8) -> i8:\n    return a - b\n", "f", "i8", "-", -128, 1),
    ("u64_mul_max_1", "pub fn f(a: u64, b: u64) -> u64:\n    return a * b\n", "f", "u64", "*", (1 << 64) - 1, 1),
    ("u64_mul_max_2", "pub fn f(a: u64, b: u64) -> u64:\n    return a * b\n", "f", "u64", "*", (1 << 64) - 1, 2),
    ("u64_mul_2p63_2", "pub fn f(a: u64, b: u64) -> u64:\n    return a * b\n", "f", "u64", "*", 1 << 63, 2),
    ("i64_mul_min_m1", "pub fn f(a: i64, b: i64) -> i64:\n    return a * b\n", "f", "i64", "*", -(1 << 63), -1),
    ("i64_add_max_1", "pub fn f(a: i64, b: i64) -> i64:\n    return a + b\n", "f", "i64", "+", (1 << 63) - 1, 1),
    ("u16_add_max_1", "pub fn f(a: u16, b: u16) -> u16:\n    return a + b\n", "f", "u16", "+", 65535, 1),
    ("u16_mul_256_256", "pub fn f(a: u16, b: u16) -> u16:\n    return a * b\n", "f", "u16", "*", 256, 256),
    ("i16_add_max_1", "pub fn f(a: i16, b: i16) -> i16:\n    return a + b\n", "f", "i16", "+", 32767, 1),
    ("i16_add_m2_1", "pub fn f(a: i16, b: i16) -> i16:\n    return a + b\n", "f", "i16", "+", -2, 1),
    ("u32_add_max_1", "pub fn f(a: u32, b: u32) -> u32:\n    return a + b\n", "f", "u32", "+", (1 << 32) - 1, 1),
    ("u32_mul_65536_65536", "pub fn f(a: u32, b: u32) -> u32:\n    return a * b\n", "f", "u32", "*", 65536, 65536),
    ("i32_add_max_1", "pub fn f(a: i32, b: i32) -> i32:\n    return a + b\n", "f", "i32", "+", (1 << 31) - 1, 1),
    ("i32_mul_min_m1", "pub fn f(a: i32, b: i32) -> i32:\n    return a * b\n", "f", "i32", "*", -(1 << 31), -1),
]

OPT_MODES = ["none", "fold", "copy", "all"]

def main() -> int:
    if not LARAS.is_file():
        print(f"A3_FAIL missing laras binary: {LARAS}", file=sys.stderr)
        return 1
    passed = 0
    failed = 0
    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        for cid, src_text, fn, ty, op, a, b in CASES:
            if op == "w+":
                exp_kind, exp_val = oracle_wrapping_add(ty, a, b)
            else:
                exp_kind, exp_val = oracle_checked(ty, op, a, b)
            src_path = tmp / f"{cid}.laras"
            src_path.write_text(src_text, encoding="utf-8")
            for mode in OPT_MODES:
                bin_path = tmp / f"{cid}_{mode}"
                bproc = subprocess.run(
                    [
                        str(LARAS), "build", str(src_path),
                        "-o", str(bin_path),
                        "--fn", fn,
                        "--args", f"{a},{b}",
                        "--opt", mode,
                    ],
                    capture_output=True,
                    text=True,
                    timeout=10,
                )
                if bproc.returncode != 0:
                    print(f"FAIL [{cid}/{mode}] build rc={bproc.returncode}: {bproc.stderr.strip()} {bproc.stdout.strip()}")
                    failed += 1
                    continue
                rproc = subprocess.run([str(bin_path)], capture_output=True, text=True, timeout=2)
                if exp_kind == "val":
                    got = rproc.stdout.strip()
                    if rproc.returncode != 0 or got != str(exp_val):
                        print(f"FAIL [{cid}/{mode}] expected val={exp_val} (rc=0), got stdout='{got}' rc={rproc.returncode}")
                        failed += 1
                    else:
                        passed += 1
                else:
                    if rproc.returncode != -signal.SIGILL:
                        print(f"FAIL [{cid}/{mode}] expected SIGILL (-4), got stdout='{rproc.stdout.strip()}' rc={rproc.returncode}")
                        failed += 1
                    else:
                        passed += 1
    print(f"A3_NATIVE_MATRIX: passed={passed} failed={failed} total={passed + failed} (cases={len(CASES)} x opt_modes={len(OPT_MODES)})")
    return 0 if failed == 0 else 1

if __name__ == "__main__":
    sys.exit(main())
