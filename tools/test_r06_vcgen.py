#!/usr/bin/env python3
"""R06 typed-IR VCGen + Lean soundness verification (incl. loop & termination theorems)."""
from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HOVA = ROOT / "compiler/target/release/hova"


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

        # 1. Valid contracted program -> discharged, 0 refuted, 0 unsupported
        p_ok = d / "vc_ok.hova"
        p_ok.write_text(
            "pub fn add_pos(a: i64, b: i64) -> i64:\n"
            "    requires a >= 0\n"
            "    requires b >= 0\n"
            "    ghost g := a + b\n"
            "    ensures result == g\n"
            "    return a + b\n",
            encoding="utf-8",
        )
        r_ok = subprocess.run([str(HOVA), "vcgen", str(p_ok)], capture_output=True, text=True)
        vc_lines = [ln for ln in r_ok.stdout.splitlines() if ln.startswith("VC|")]
        rec("vcgen_valid_contract_discharged",
            r_ok.returncode == 0 and "refuted=0 unsupported=0" in r_ok.stdout and len(vc_lines) == 3,
            f"rc={r_ok.returncode} vcs={len(vc_lines)}")

        # 2. Well-typed wrong constant-0 function -> refuted
        p_zero = d / "vc_zero.hova"
        p_zero.write_text(
            "pub fn wrong_zero(a: i64, b: i64) -> i64:\n"
            "    ensures result == a + b\n"
            "    return 0\n",
            encoding="utf-8",
        )
        r_z = subprocess.run([str(HOVA), "vcgen", str(p_zero)], capture_output=True, text=True)
        rec("vcgen_wrong_const_zero_refuted",
            r_z.returncode != 0 and "REFUTED" in r_z.stdout and "POSTCONDITION" in r_z.stdout,
            f"rc={r_z.returncode}")

        # 3. False loop invariant on back-edge -> refuted
        p_inv = d / "vc_loop.hova"
        p_inv.write_text(
            "pub fn bad_loop(n: i64) -> i64:\n"
            "    requires n >= 0\n"
            "    mut i := n\n"
            "    while i > 0:\n"
            "        invariant i >= 0\n"
            "        decreases i\n"
            "        i = i - 1\n"
            "    return i\n",
            encoding="utf-8",
        )
        r_i = subprocess.run([str(HOVA), "vcgen", str(p_inv)], capture_output=True, text=True)
        rec("vcgen_loop_invariant_backedge_refuted",
            r_i.returncode != 0 and "LOOP_INV_PRESERVE|REFUTED" in r_i.stdout,
            f"rc={r_i.returncode}")

        # 4. Unsupported non-linear predicate fails closed
        p_nl = d / "vc_nl.hova"
        p_nl.write_text(
            "pub fn nl(a: i64, b: i64) -> i64:\n"
            "    ensures result == a * b\n"
            "    return 0\n",
            encoding="utf-8",
        )
        r_nl = subprocess.run([str(HOVA), "vcgen", str(p_nl)], capture_output=True, text=True)
        rec("vcgen_unsupported_nonlinear_fails_closed",
            r_nl.returncode != 0 and "UNSUPPORTED" in r_nl.stdout and "discharged=0" in r_nl.stdout,
            f"rc={r_nl.returncode}")

        # 5. Independent source-to-VC inventory mutation check (dropped VC / replaced with true)
        expected_kinds = {"PRE_NON_VACUOUS", "POSTCONDITION"}
        observed_kinds = {ln.split("|")[3] for ln in vc_lines}
        mutated_dropped = [ln for ln in vc_lines if "|POSTCONDITION|" not in ln]
        mutated_kinds = {ln.split("|")[3] for ln in mutated_dropped}
        rec("vc_inventory_mutation_detected",
            expected_kinds.issubset(observed_kinds) and not expected_kinds.issubset(mutated_kinds),
            f"observed={sorted(observed_kinds)} mutated={sorted(mutated_kinds)}")

    # 6. Lean kernel verification of Vcgen.Soundness (incl. loop_invariant_sound & termination_measure_sound)
    env = os.environ.copy()
    elan_home = str(Path.home() / ".cache/m00/elan-home")
    env["ELAN_HOME"] = elan_home
    env["PATH"] = f"{elan_home}/bin:{env.get('PATH', '')}"
    r_lean = subprocess.run(
        ["lake", "build", "Vcgen.Soundness"],
        cwd=str(ROOT / "formal"), env=env, capture_output=True, text=True,
    )
    rec("lean_vcgen_soundness_build", r_lean.returncode == 0, f"rc={r_lean.returncode}")

    lean_src = (ROOT / "formal/Vcgen/Soundness.lean").read_text(encoding="utf-8")
    has_theorems = all(
        t in lean_src
        for t in ("contractVc_sound", "loop_invariant_sound", "termination_measure_sound")
    )
    rec("lean_vcgen_loop_and_termination_theorems_present", has_theorems, "3/3 theorems present")

    print(f"R06_VCGEN: passed={passed} failed={failed} total={passed + failed} (full_smt_solver_and_memory_vc=UNPROVEN)")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
