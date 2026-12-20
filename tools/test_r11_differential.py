#!/usr/bin/env python3
"""R11 differential test: HOVA-native arith_eval.hova vs Python reference (full migration OPEN/UNPROVEN)."""
from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HOVA = ROOT / "compiler/target/release/hova"
SRC = ROOT / "compiler/hova_native/arith_eval.hova"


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

    cases = [
        (10, 4, 2, 8),
        (0, 0, 0, 0),
        (4, 10, 3, -3),
        (1000, 250, 50, 800),
        (-10, -20, -5, 5),
    ]
    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        for idx, (a, b, c, exp) in enumerate(cases):
            exe = d / f"ev_{idx}.elf"
            rb = subprocess.run(
                [str(HOVA), "build", str(SRC), "-o", str(exe), "--args", f"{a},{b},{c}"],
                capture_output=True, text=True, cwd=str(ROOT),
            )
            if rb.returncode != 0 or not exe.is_file():
                rec(f"diff_case_{idx}", False, f"build_rc={rb.returncode}")
                continue
            rr = subprocess.run([str(exe)], capture_output=True, text=True)
            got = rr.stdout.strip()
            rec(f"diff_case_{idx}_{a}_{b}_{c}", rr.returncode == 0 and got == str(exp), f"want={exp} got={got}")

    print(f"R11_DIFFERENTIAL_PARTIAL: passed={passed} failed={failed} total={passed + failed} (full_rust_to_hova_migration=UNPROVEN)")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
