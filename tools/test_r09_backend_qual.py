#!/usr/bin/env python3
"""R09 backend qualification: versioned TargetDescriptor + independent objdump -d cross-check."""
from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LARAS = ROOT / "compiler/target/release/laras"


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

    r_abi = subprocess.run(
        ["cargo", "test", "--offline", "--manifest-path", str(ROOT / "compiler/Cargo.toml"), "-p", "laras-abi"],
        capture_output=True, text=True,
    )
    rec("laras_abi_target_descriptor_tests", r_abi.returncode == 0, f"rc={r_abi.returncode}")

    fixtures = [
        ("arith", ROOT / "tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.laras", "10,20"),
        ("branch", ROOT / "tests/m14_m21/helium_corpus/positive/05_branches_and_flag_clobber.laras", "1,10"),
        ("loop", ROOT / "tests/m14_m21/helium_corpus/positive/06_loop_sum_and_empty.laras", "0,5"),
    ]
    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        for name, src, args in fixtures:
            exe = d / f"{name}.elf"
            rep = d / f"{name}.report"
            r_b = subprocess.run(
                [str(LARAS), "build", str(src), "-o", str(exe), "--report", str(rep), "--args", args],
                capture_output=True, text=True, cwd=str(ROOT),
            )
            rep_txt = rep.read_text(encoding="utf-8") if rep.is_file() else ""
            no_spill = "spills=0" in rep_txt
            r_od = subprocess.run(["objdump", "-d", str(exe)], capture_output=True, text=True)
            dis = r_od.stdout
            has_ud2 = "ud2" in dis
            bad_decode = "(bad)" in dis
            rec(
                f"objdump_decode_{name}",
                r_b.returncode == 0 and r_od.returncode == 0 and no_spill and has_ud2 and not bad_decode,
                f"build_rc={r_b.returncode} no_spill={no_spill} has_ud2={has_ud2} bad_decode={bad_decode}",
            )

    print(f"R09_BACKEND_QUAL: passed={passed} failed={failed} total={passed + failed}")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
