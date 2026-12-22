#!/usr/bin/env python3
"""R12 reproducibility, source corruption/recovery & build budget verification."""
from __future__ import annotations

import hashlib
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LARAS = ROOT / "compiler/target/release/laras"
NATIVE_DIR = ROOT / "compiler/laras_native"

MAX_BUILD_MS = 5000.0
MAX_ELF_BYTES = 65536


def sha256_file(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def main() -> int:
    passed = 0
    failed = 0

    def rec(name: str, ok: bool, detail: str = "") -> None:
        nonlocal passed, failed
        print(f"[{'PASS' if ok else 'FAIL'}] {name}: {detail}")
        if ok:
            passed += 1
        else:
            failed += 1

    targets = [
        ("arith_eval.laras", "10,4,2"),
        ("token_classify.laras", "65"),
        ("elf_magic_check.laras", "127,69,76,70"),
        ("laras_lexer.laras", "65"),
    ]

    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        d1 = d / "root1"
        d2 = d / "root2"
        d1.mkdir()
        d2.mkdir()

        for fname, args in targets:
            src = NATIVE_DIR / fname
            o1 = d1 / f"{fname}.elf"
            o2 = d2 / f"{fname}.elf"

            t0 = time.monotonic()
            r1 = subprocess.run([str(LARAS), "build", str(src), "-o", str(o1), "--args", args],
                                capture_output=True, text=True)
            dt1_ms = (time.monotonic() - t0) * 1000.0

            t1 = time.monotonic()
            r2 = subprocess.run([str(LARAS), "build", str(src), "-o", str(o2), "--args", args],
                                capture_output=True, text=True)
            dt2_ms = (time.monotonic() - t1) * 1000.0

            if r1.returncode == 0 and r2.returncode == 0 and o1.is_file() and o2.is_file():
                h1 = sha256_file(o1)
                h2 = sha256_file(o2)
                sz = o1.stat().st_size
                rec(f"repro_{fname}", h1 == h2,
                    f"sha={h1[:12]} size={sz}B t1={dt1_ms:.1f}ms t2={dt2_ms:.1f}ms")
                rec(f"budget_{fname}",
                    dt1_ms <= MAX_BUILD_MS and dt2_ms <= MAX_BUILD_MS and sz <= MAX_ELF_BYTES,
                    f"size={sz}B<={MAX_ELF_BYTES}B max_t={max(dt1_ms, dt2_ms):.1f}ms<={MAX_BUILD_MS}ms")
            else:
                rec(f"repro_{fname}", False, f"rc1={r1.returncode} rc2={r2.returncode}")

        # Corruption & recovery control
        orig_bytes = (NATIVE_DIR / "arith_eval.laras").read_bytes()
        corrupt_src = d / "corrupt.laras"
        corrupt_out = d / "corrupt.elf"
        corrupt_src.write_bytes(orig_bytes + b"\nINVALID SYNTAX @@@\n")
        r_bad = subprocess.run([str(LARAS), "build", str(corrupt_src), "-o", str(corrupt_out), "--args", "10,4,2"],
                               capture_output=True, text=True)
        rec("corrupt_source_fails_closed", r_bad.returncode != 0 and not corrupt_out.exists(),
            f"rc={r_bad.returncode} artifact={corrupt_out.exists()}")

        corrupt_src.write_bytes(orig_bytes)
        r_rec = subprocess.run([str(LARAS), "build", str(corrupt_src), "-o", str(corrupt_out), "--args", "10,4,2"],
                               capture_output=True, text=True)
        ref_sha = sha256_file(d1 / "arith_eval.laras.elf")
        rec_sha = sha256_file(corrupt_out) if corrupt_out.is_file() else "NONE"
        rec("restored_source_matches_original_sha",
            r_rec.returncode == 0 and rec_sha == ref_sha,
            f"ref={ref_sha[:12]} rec={rec_sha[:12]}")

    print(f"R12_REPRODUCIBILITY: passed={passed} failed={failed} total={passed + failed} (c2_eq_c3_and_ddc=UNPROVEN)")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
