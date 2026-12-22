#!/usr/bin/env python3
"""R06 + G06 + G07 regression suite: path-sensitive VCGen, joint satisfiability, and independent VC inventory."""
from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_vc_inventory as inv

REPO = Path(__file__).resolve().parents[1]
LARAS = REPO / "compiler/target/release/laras"


def run_vcgen(src_path: Path) -> tuple[int, str]:
    p = subprocess.run([str(LARAS), "vcgen", str(src_path)], text=True, capture_output=True)
    return p.returncode, p.stdout + p.stderr


def main() -> int:
    passed = 0
    failed = 0

    def check(name: str, cond: bool, detail: str = "") -> None:
        nonlocal passed, failed
        if cond:
            passed += 1
            print(f"[PASS] {name}")
        else:
            failed += 1
            print(f"[FAIL] {name}: {detail}")

    # 1. Native G06 regression: bad_branch.laras MUST refute (rc != 0) on entry.ifT
    bb_path = REPO / "R00-R12_e91381a/regression/bad_branch.laras"
    rc, out = run_vcgen(bb_path)
    check(
        "g06_bad_branch_refuted_nonzero",
        rc != 0 and "entry.ifT|POSTCONDITION|REFUTED" in out and "entry.ifF|POSTCONDITION|DISCHARGED" in out,
        f"rc={rc} out={out!r}",
    )
    ok_inv, inv_errs = inv.check_inventory(bb_path.read_text(encoding="utf-8"), out)
    check("g07_bad_branch_inventory_exact", ok_inv, str(inv_errs))

    # 2. Native G06 regression: contradictory.laras MUST refute (rc != 0) PRE_NON_VACUOUS
    ct_path = REPO / "R00-R12_e91381a/regression/contradictory.laras"
    rc, out = run_vcgen(ct_path)
    check(
        "g06_contradictory_refuted_nonzero",
        rc != 0 and "PRE_NON_VACUOUS|REFUTED" in out,
        f"rc={rc} out={out!r}",
    )
    ok_inv, inv_errs = inv.check_inventory(ct_path.read_text(encoding="utf-8"), out)
    check("g07_contradictory_inventory_exact", ok_inv, str(inv_errs))

    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)

        # 3. Safe branch control (both paths return 0)
        safe_src = (
            "pub fn safe_branch(x: i64) -> i64:\n"
            "    ensures result == 0\n"
            "    if x > 0:\n"
            "        return 0\n"
            "    return 0\n"
        )
        p = tmp / "safe_branch.laras"
        p.write_text(safe_src, encoding="utf-8")
        rc, out = run_vcgen(p)
        check("g06_safe_branch_discharged", rc == 0 and "refuted=0 unsupported=0" in out, f"rc={rc} out={out!r}")

        # 4. Reversed branch (if x <= 0 returns 0 else returns 1)
        rev_src = (
            "pub fn rev_branch(x: i64) -> i64:\n"
            "    ensures result == 0\n"
            "    if x <= 0:\n"
            "        return 0\n"
            "    return 1\n"
        )
        p = tmp / "rev_branch.laras"
        p.write_text(rev_src, encoding="utf-8")
        rc, out = run_vcgen(p)
        check(
            "g06_reversed_branch_refuted",
            rc != 0 and "entry.ifT|POSTCONDITION|DISCHARGED" in out and "entry.ifF|POSTCONDITION|REFUTED" in out,
            f"rc={rc} out={out!r}",
        )

        # 5. Nested branch with one broken return
        nest_src = (
            "pub fn nested_bad(x: i64, y: i64) -> i64:\n"
            "    ensures result == 0\n"
            "    if x > 0:\n"
            "        if y > 0:\n"
            "            return 9\n"
            "        return 0\n"
            "    return 0\n"
        )
        p = tmp / "nested_bad.laras"
        p.write_text(nest_src, encoding="utf-8")
        rc, out = run_vcgen(p)
        check(
            "g06_nested_branch_refuted",
            rc != 0 and "entry.ifT.ifT|POSTCONDITION|REFUTED" in out,
            f"rc={rc} out={out!r}",
        )

        # 6. Conditional assignment
        ca_src = (
            "pub fn cond_assign(x: i64) -> i64:\n"
            "    ensures result == 0\n"
            "    mut r := 0\n"
            "    if x > 0:\n"
            "        r = 5\n"
            "    return r\n"
        )
        p = tmp / "cond_assign.laras"
        p.write_text(ca_src, encoding="utf-8")
        rc, out = run_vcgen(p)
        check("g06_cond_assign_refuted", rc != 0 and "REFUTED" in out, f"rc={rc} out={out!r}")

        # 7. Infeasible branch (x >= 0 and if x < 0 return 99) -> safely discharged
        inf_src = (
            "pub fn infeasible(x: i64) -> i64:\n"
            "    requires x >= 0\n"
            "    ensures result == 0\n"
            "    if x < 0:\n"
            "        return 99\n"
            "    return 0\n"
        )
        p = tmp / "infeasible.laras"
        p.write_text(inf_src, encoding="utf-8")
        rc, out = run_vcgen(p)
        check("g06_infeasible_branch_safe", rc == 0 and "refuted=0 unsupported=0" in out, f"rc={rc} out={out!r}")

        # 8. G07 inventory fault injections on 5 same-kind postconditions
        five_src = (
            "pub fn five_posts(a: i64) -> i64:\n"
            "    requires a >= 0\n"
            "    ensures result == a\n"
            "    ensures result >= 0\n"
            "    ensures result == a\n"
            "    ensures result >= 0\n"
            "    ensures result == a\n"
            "    return a\n"
        )
        p = tmp / "five.laras"
        p.write_text(five_src, encoding="utf-8")
        rc, five_out = run_vcgen(p)
        ok_five, errs_five = inv.check_inventory(five_src, five_out)
        check("g07_five_posts_baseline_exact", rc == 0 and ok_five, f"rc={rc} errs={errs_five} out={five_out!r}")

        vc_lines = [ln for ln in five_out.splitlines() if ln.startswith("VC|")]
        # Drop 1 of 5 same-kind postconditions
        dropped = "\n".join(vc_lines[:-1]) + "\n"
        ok_drop, _ = inv.check_inventory(five_src, dropped)
        check("g07_detect_dropped_one_of_five", not ok_drop, "failed to detect dropped postcondition")

        # Duplicate 1 postcondition
        duped = "\n".join(vc_lines + [vc_lines[-1]]) + "\n"
        ok_dup, _ = inv.check_inventory(five_src, duped)
        check("g07_detect_duplicated_vc", not ok_dup, "failed to detect duplicate VC")

        # Weaken formula to true
        parts = vc_lines[-1].split("|", 7)
        parts[6] = "true"
        weakened = "\n".join(vc_lines[:-1] + ["|".join(parts)]) + "\n"
        ok_weak, _ = inv.check_inventory(five_src, weakened)
        check("g07_detect_weakened_to_true", not ok_weak, "failed to detect formula weakened to true")

        # Swap path bindings on bad_branch
        bb_lines = [ln for ln in run_vcgen(bb_path)[1].splitlines() if ln.startswith("VC|")]
        swapped_lines = []
        for ln in bb_lines:
            ps = ln.split("|", 7)
            if ps[3] == "entry.ifT":
                ps[3] = "entry.ifF"
            elif ps[3] == "entry.ifF":
                ps[3] = "entry.ifT"
            swapped_lines.append("|".join(ps))
        # Also test dropping one branch
        one_branch = "\n".join(ln for ln in bb_lines if "|entry.ifT|" not in ln) + "\n"
        ok_omit_br, _ = inv.check_inventory(bb_path.read_text(encoding="utf-8"), one_branch)
        check("g07_detect_omitted_branch", not ok_omit_br, "failed to detect omitted branch")

        # 9. E3: cond_assign join-collapse MUST be rejected; exact 2 paths MUST pass inventory
        # even though proof validity fails on entry.ifT!
        ca_rc, ca_out = run_vcgen(tmp / "cond_assign.laras")
        ok_ca_inv, errs_ca_inv = inv.check_inventory(ca_src, ca_out)
        check(
            "e3_cond_assign_inventory_exact_two_paths",
            ca_rc == 1 and ok_ca_inv and "entry.ifT|POSTCONDITION|REFUTED" in ca_out and "entry.ifF|POSTCONDITION|DISCHARGED" in ca_out,
            f"rc={ca_rc} errs={errs_ca_inv} out={ca_out!r}",
        )
        ok_collapse, _ = inv.check_inventory(
            ca_src, "VC|0|cond_assign|entry|POSTCONDITION|DISCHARGED|result == 0|ok\n"
        )
        check("e3_reject_join_collapse_single_entry", not ok_collapse, "join collapse accepted")

        # 10. E3: safe_join discharges both paths and matches exact 2-path inventory
        sj_src = (
            "pub fn cond_assign(x: i64) -> i64:\n"
            "    ensures result == 0\n"
            "    mut r := 0\n"
            "    if x > 0:\n"
            "        r = 0\n"
            "    return r\n"
        )
        sj_p = tmp / "safe_join.laras"
        sj_p.write_text(sj_src, encoding="utf-8")
        sj_rc, sj_out = run_vcgen(sj_p)
        ok_sj_inv, errs_sj_inv = inv.check_inventory(sj_src, sj_out)
        check(
            "e3_safe_join_both_discharged_and_exact",
            sj_rc == 0 and ok_sj_inv and "discharged=2 refuted=0 unsupported=0" in sj_out,
            f"rc={sj_rc} errs={errs_sj_inv} out={sj_out!r}",
        )

        # 11. E4: countdown loop MUST verify (rc=0, all VCs discharged, exact inventory)
        cd_src = (
            "pub fn countdown(n: i64) -> i64:\n"
            "    requires n >= 0\n"
            "    ensures result == 0\n"
            "    mut i := n\n"
            "    while i > 0:\n"
            "        invariant i >= 0\n"
            "        decreases i\n"
            "        i = i - 1\n"
            "    return i\n"
        )
        cd_p = tmp / "countdown.laras"
        cd_p.write_text(cd_src, encoding="utf-8")
        cd_rc, cd_out = run_vcgen(cd_p)
        ok_cd_inv, errs_cd_inv = inv.check_inventory(cd_src, cd_out)
        check(
            "e4_countdown_verified_exact",
            cd_rc == 0 and ok_cd_inv and "refuted=0 unsupported=0" in cd_out,
            f"rc={cd_rc} errs={errs_cd_inv} out={cd_out!r}",
        )

        # 12. E4: bad_step (i = i - 2) MUST refute LOOP_INV_PRESERVE with witness
        bs_src = cd_src.replace("i = i - 1", "i = i - 2")
        bs_p = tmp / "bad_step.laras"
        bs_p.write_text(bs_src, encoding="utf-8")
        bs_rc, bs_out = run_vcgen(bs_p)
        check(
            "e4_bad_step_refutes_invariant",
            bs_rc == 1 and "LOOP_INV_PRESERVE|REFUTED" in bs_out and "concrete counterexample" in bs_out,
            f"rc={bs_rc} out={bs_out!r}",
        )

        # 13. E4: bad_exit (ensures result == n) MUST refute POSTCONDITION (no pre-loop reuse)
        be_src = cd_src.replace("ensures result == 0", "ensures result == n")
        be_p = tmp / "bad_exit.laras"
        be_p.write_text(be_src, encoding="utf-8")
        be_rc, be_out = run_vcgen(be_p)
        check(
            "e4_bad_exit_refutes_postcondition",
            be_rc == 1 and "POSTCONDITION|REFUTED" in be_out and "LOOP_INV_PRESERVE|DISCHARGED" in be_out,
            f"rc={be_rc} out={be_out!r}",
        )

    print(f"R06_G06_G07_VCGEN: passed={passed} failed={failed} total={passed + failed}")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
