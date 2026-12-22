#!/usr/bin/env python3
"""R05 contracts, ghost non-interference & erasure end-to-end verification."""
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

    with tempfile.TemporaryDirectory() as td:
        d = Path(td)

        # 1. Valid contracted function: instrumented eval == erased native ELF output
        p_ok = d / "valid_contract.laras"
        o_ok = d / "valid_contract.elf"
        p_ok.write_text(
            "pub fn add_pos(a: i64, b: i64) -> i64:\n"
            "    requires a >= 0\n"
            "    requires b >= 0\n"
            "    ghost g := a + b\n"
            "    ensures result == g\n"
            "    return a + b\n",
            encoding="utf-8",
        )
        r_chk = subprocess.run([str(LARAS), "check", str(p_ok)], capture_output=True, text=True)
        r_ev = subprocess.run([str(LARAS), "eval", str(p_ok), "add_pos", "12", "30"], capture_output=True, text=True)
        r_bd = subprocess.run([str(LARAS), "build", str(p_ok), "-o", str(o_ok), "--args", "12,30"], capture_output=True, text=True)
        r_ex = subprocess.run([str(o_ok)], capture_output=True, text=True) if o_ok.is_file() else None
        ok_erasure = (
            r_chk.returncode == 0
            and r_ev.returncode == 0 and r_ev.stdout.strip() == "VAL 42"
            and r_bd.returncode == 0 and o_ok.is_file()
            and r_ex is not None and r_ex.returncode == 0 and r_ex.stdout.strip() == "42"
        )
        rec("valid_contract_instrumented_eq_erased_elf", ok_erasure,
            f"chk={r_chk.returncode} ev={r_ev.stdout.strip()!r} elf={r_ex.stdout.strip() if r_ex else 'NONE'!r}")

        # 2. Ghost escape rejected with E3101 and zero artifact
        p_gh = d / "ghost_escape.laras"
        o_gh = d / "ghost_escape.elf"
        p_gh.write_text(
            "pub fn leak() -> i64:\n"
            "    ghost g := 1\n"
            "    return g\n",
            encoding="utf-8",
        )
        r_gc = subprocess.run([str(LARAS), "check", str(p_gh)], capture_output=True, text=True)
        r_gb = subprocess.run([str(LARAS), "build", str(p_gh), "-o", str(o_gh)], capture_output=True, text=True)
        rec("ghost_escape_rejected_e3101",
            r_gc.returncode != 0 and "E3101" in r_gc.stdout and r_gb.returncode != 0 and not o_gh.exists(),
            f"chk_rc={r_gc.returncode} out={r_gc.stdout.strip()!r}")

        # 3. Vacuous precondition rejected with E3102 and zero artifact
        p_vac = d / "vacuous_pre.laras"
        o_vac = d / "vacuous_pre.elf"
        p_vac.write_text(
            "pub fn vac(a: i64) -> i64:\n"
            "    requires false\n"
            "    return a\n",
            encoding="utf-8",
        )
        r_vc = subprocess.run([str(LARAS), "check", str(p_vac)], capture_output=True, text=True)
        r_vb = subprocess.run([str(LARAS), "build", str(p_vac), "-o", str(o_vac)], capture_output=True, text=True)
        rec("vacuous_precondition_rejected_e3102",
            r_vc.returncode != 0 and "E3102" in r_vc.stdout and r_vb.returncode != 0 and not o_vac.exists(),
            f"chk_rc={r_vc.returncode} out={r_vc.stdout.strip()!r}")

        # 4. Well-typed wrong constant-0 implementation rejected by eval & vcgen
        p_bad = d / "wrong_zero.laras"
        p_bad.write_text(
            "pub fn add_bad(a: i64, b: i64) -> i64:\n"
            "    ensures result == a + b\n"
            "    return 0\n",
            encoding="utf-8",
        )
        r_be = subprocess.run([str(LARAS), "eval", str(p_bad), "add_bad", "3", "4"], capture_output=True, text=True)
        r_bv = subprocess.run([str(LARAS), "vcgen", str(p_bad)], capture_output=True, text=True)
        rec("wrong_const_zero_rejected",
            "CONTRACT_VIOLATION" in r_be.stdout and r_bv.returncode != 0 and "REFUTED" in r_bv.stdout,
            f"eval={r_be.stdout.strip()!r} vcgen_rc={r_bv.returncode}")

        # 5. Loop with valid invariant and decreasing measure passes eval & native build
        p_lp = d / "loop_ok.laras"
        o_lp = d / "loop_ok.elf"
        p_lp.write_text(
            "pub fn countdown(n: i64) -> i64:\n"
            "    requires n >= 0\n"
            "    mut i := n\n"
            "    while i > 0:\n"
            "        invariant i >= 0\n"
            "        decreases i\n"
            "        i = i - 1\n"
            "    return i\n",
            encoding="utf-8",
        )
        r_le = subprocess.run([str(LARAS), "eval", str(p_lp), "countdown", "5"], capture_output=True, text=True)
        r_lb = subprocess.run([str(LARAS), "build", str(p_lp), "-o", str(o_lp), "--args", "5"], capture_output=True, text=True)
        r_lx = subprocess.run([str(o_lp)], capture_output=True, text=True) if o_lp.is_file() else None
        rec("loop_valid_invariant_and_decreases",
            r_le.returncode == 0 and r_le.stdout.strip() == "VAL 0"
            and r_lb.returncode == 0 and r_lx is not None and r_lx.stdout.strip() == "0",
            f"eval={r_le.stdout.strip()!r} elf={r_lx.stdout.strip() if r_lx else 'NONE'!r}")

        # 6. Loop with false invariant on back-edge rejected by eval
        p_lbad = d / "loop_bad_inv.laras"
        p_lbad.write_text(
            "pub fn bad_inv(n: i64) -> i64:\n"
            "    mut i := n\n"
            "    while i > 0:\n"
            "        invariant i >= 2\n"
            "        i = i - 1\n"
            "    return i\n",
            encoding="utf-8",
        )
        r_lbe = subprocess.run([str(LARAS), "eval", str(p_lbad), "bad_inv", "3"], capture_output=True, text=True)
        rec("loop_false_invariant_backedge_rejected",
            "CONTRACT_VIOLATION" in r_lbe.stdout,
            f"eval={r_lbe.stdout.strip()!r}")

    print(f"R05_CONTRACTS_ERASURE: passed={passed} failed={failed} total={passed + failed} (refinement_subtyping=UNPROVEN)")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
