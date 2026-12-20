#!/usr/bin/env python3
"""R12 reproducibility probe: bit-for-bit identical builds across two clean dirs (C2=C3 & DDC OPEN/UNPROVEN)."""
from __future__ import annotations

import hashlib
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HOVA = ROOT / "compiler/target/release/hova"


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

    fixtures = [
        ("arith_u8", ROOT / "tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.hova", "10,20"),
        ("branches", ROOT / "tests/m14_m21/helium_corpus/positive/05_branches_and_flag_clobber.hova", "1,10"),
        ("loops", ROOT / "tests/m14_m21/helium_corpus/positive/06_loop_sum_and_empty.hova", "0,5"),
    ]
    with tempfile.TemporaryDirectory() as t1, tempfile.TemporaryDirectory() as t2:
        d1, d2 = Path(t1), Path(t2)
        for name, src, args in fixtures:
            o1 = d1 / f"{name}.elf"
            o2 = d2 / f"{name}.elf"
            r1 = subprocess.run([str(HOVA), "build", str(src), "-o", str(o1), "--args", args], capture_output=True, text=True)
            r2 = subprocess.run([str(HOVA), "build", str(src), "-o", str(o2), "--args", args], capture_output=True, text=True)
            ok = r1.returncode == 0 and r2.returncode == 0 and sha256_file(o1) == sha256_file(o2)
            rec(f"repro_bit_identical_{name}", ok, f"sha={sha256_file(o1)[:16] if o1.is_file() else 'MISSING'}")

    print(f"R12_REPRODUCIBILITY_PARTIAL: passed={passed} failed={failed} total={passed + failed} (C2_eq_C3=UNPROVEN DDC=UNPROVEN)")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
