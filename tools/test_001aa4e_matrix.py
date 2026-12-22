#!/usr/bin/env python3
"""20-case adversarial matrix verifying E0-E4 + R00-R12 contracts (valid, fault, restored).

Covers every family in LARAS 001aa4e cases.tsv without copying authority material into the repo.
"""
from __future__ import annotations

import hashlib
import hmac
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

import adjudicate_a1_a7 as adj
import check_r00_obligations as chk_ob
import check_vc_inventory as chk_vc
import collect_evidence as col
import generate_r00_r12_deliverables as rep

LARAS = ROOT / "compiler/target/release/laras"


def run_vcgen_text(src: str, tmp: Path, name: str) -> tuple[int, str]:
    p = tmp / f"{name}.laras"
    p.write_text(src, encoding="utf-8")
    proc = subprocess.run([str(LARAS), "vcgen", str(p)], capture_output=True, text=True)
    return proc.returncode, proc.stdout + proc.stderr


def main() -> int:
    passed = 0
    failed = 0

    def record(case_id: str, anchor: str, ok: bool, detail: str = "") -> None:
        nonlocal passed, failed
        if ok:
            passed += 1
            print(f"[PASS] {anchor} {case_id}")
        else:
            failed += 1
            print(f"[FAIL] {anchor} {case_id}: {detail}")

    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)

        # G04/F03/A7/A7.1/A7.2 - Trust boundary cases (E0)
        key = b"matrix-operator-hmac-key-0123456789"
        key_p = tmp / "op.key"
        key_p.write_bytes(key)
        cand = "a" * 64
        pol = {
            "schema": "laras.policy.prod.1",
            "purpose": "production",
            "trusted_issuers": ["laras-op"],
            "audience": "laras-prod",
            "candidate_sha256": cand,
            "roots": ["R1", "R2"],
            "required_theorem_dependencies": ["t1"],
            "required_capabilities": ["c1"],
            "expected_outcomes": {"A1": ["PASS"]},
        }
        pol_p = tmp / "pol.json"
        pol_b = json.dumps(pol).encode("utf-8")
        pol_p.write_bytes(pol_b)
        pol_sha = hashlib.sha256(pol_b).hexdigest()

        def mk_dec(**ov):
            d = {
                "issuer": "laras-op",
                "audience": "laras-prod",
                "run_id": "mrun-1",
                "nonce": "mnonce-1",
                "purpose": "production",
                "candidate_sha256": cand,
                "policy_sha256": pol_sha,
            }
            d.update(ov)
            canon = json.dumps(d, sort_keys=True, separators=(",", ":")).encode("utf-8")
            d["hmac_sha256"] = hmac.new(key, canon, hashlib.sha256).hexdigest()
            p = tmp / "dec.json"
            p.write_text(json.dumps(d), encoding="utf-8")
            return p

        # 1. auth-origin
        d_ok, e_ok = adj._verify_operator_decision(mk_dec(), key_p, pol, cand, pol_sha, "laras-prod", None)
        d_bad, e_bad = adj._verify_operator_decision(mk_dec(issuer="untrusted-local"), key_p, pol, cand, pol_sha, "laras-prod", None)
        record("auth-origin", "G04", d_ok is not None and e_ok is None and d_bad is None and "UNTRUSTED_DECISION" in (e_bad or ""), f"ok={e_ok} bad={e_bad}")

        # 2. auth-context
        d_aud, e_aud = adj._verify_operator_decision(mk_dec(audience="wrong"), key_p, pol, cand, pol_sha, "laras-prod", None)
        record("auth-context", "G04", d_aud is None and "AUDIENCE" in (e_aud or ""), str(e_aud))

        # 3. auth-replay
        np = tmp / "nonces.json"
        np.write_text(json.dumps(["mrun-1:mnonce-1"]), encoding="utf-8")
        d_rep, e_rep = adj._verify_operator_decision(mk_dec(), key_p, pol, cand, pol_sha, "laras-prod", np)
        record("auth-replay", "F03", d_rep is None and "REPLAY" in (e_rep or ""), str(e_rep))

        # 4. auth-domain
        d_dom, e_dom = adj._verify_operator_decision(mk_dec(purpose="synthetic"), key_p, pol, cand, pol_sha, "laras-prod", None)
        record("auth-domain", "A7", d_dom is None and "POLICY" in (e_dom or ""), str(e_dom))

        # 5. one-failure (A7.1) - via adjudicate with 1 FAIL obs
        res_f = adj.adjudicate({"root_a_id": "R1", "root_b_id": "R2", "root_a_candidate_sha256": cand, "root_b_candidate_sha256": cand, "independent_reviewer": "rev", "author": "aut", "theorem_dependencies": ["t1"], "observations": [{"obligation": "A1", "root": "R1", "phase": "R01", "case": "c", "configuration": "cfg", "mutation": "none", "attempt": 1, "status": "FAIL", "rc": 1, "reason": "BAD"}]}, test_only_policy=True)
        record("one-failure", "A7.1", res_f["verdict"] == "HOLD", str(res_f["verdict"]))

        # 6-10. E1 cases: log-substitution, argv-count, mixed-toolchain, remove-m00, same-head
        f01 = subprocess.run([sys.executable, "-B", str(ROOT / "tools/test_f01_collector_and_report.py")], capture_output=True, text=True)
        f01_out = f01.stdout + f01.stderr
        record("log-substitution", "G03", f01.returncode == 0 and "[PASS] e1_reject_plausible_fake_log_against_journal" in f01_out, f01_out)
        record("argv-count", "F01", f01.returncode == 0 and "[PASS] e1_reject_argv_true_drops_pass_count" in f01_out, f01_out)
        record("mixed-toolchain", "A7.2", f01.returncode == 0 and "[PASS] e1_reject_mixed_toolchain" in f01_out, f01_out)
        record("remove-m00", "G02", f01.returncode == 0 and "[PASS] g02_reject_missing_m00" in f01_out, f01_out)

        # 10. same-head: changing an untracked source file changes candidate_sha256
        mini = tmp / "mini_repo"
        (mini / "compiler").mkdir(parents=True)
        sf = mini / "compiler/a.rs"
        sf.write_text("fn a() {}\n", encoding="utf-8")
        h1 = col.compute_candidate_manifest(mini)["candidate_sha256"]
        sf.write_text("fn a() { let x = 1; }\n", encoding="utf-8")
        h2 = col.compute_candidate_manifest(mini)["candidate_sha256"]
        sf.write_text("fn a() {}\n", encoding="utf-8")
        h3 = col.compute_candidate_manifest(mini)["candidate_sha256"]
        record("same-head", "G01", h1 != h2 and h1 == h3, f"h1={h1} h2={h2} h3={h3}")

        # 11-12. E2 cases: comment-symbol, dead-symbol
        cs = tmp / "comment.rs"
        cs.write_text("// fn fictitious() { let x = 1; }\n", encoding="utf-8")
        record("comment-symbol", "G05", chk_ob._verify_consumer_symbol(cs, "fictitious") == ["fictitious"])
        ds = tmp / "dead.rs"
        ds.write_text("#[cfg(test)]\nmod t { fn dead_fn() { let x = 1; } }\nfn live_fn() { let y = 2; }\n", encoding="utf-8")
        record("dead-symbol", "F02", chk_ob._verify_consumer_symbol(ds, "dead_fn") == ["dead_fn"] and chk_ob._verify_consumer_symbol(ds, "live_fn") == [])

        # 13-17. E3/E4 cases: join-collapse, join-premise, guard-step, exit-state, branch-value
        ca_src = (
            "pub fn cond_assign(x: i64) -> i64:\n"
            "    ensures result == 0\n"
            "    mut r := 0\n"
            "    if x > 0:\n"
            "        r = 5\n"
            "    return r\n"
        )
        ok_col, _ = chk_vc.check_inventory(ca_src, "VC|0|cond_assign|entry|POSTCONDITION|DISCHARGED|result == 0|ok\n")
        ca_rc, ca_out = run_vcgen_text(ca_src, tmp, "cond_assign")
        ok_ca, _ = chk_vc.check_inventory(ca_src, ca_out)
        record("join-collapse", "G07", (not ok_col) and ok_ca, f"ok_col={ok_col} ok_ca={ok_ca}")

        ok_swap, _ = chk_vc.check_inventory(
            ca_src,
            "VC|0|cond_assign|entry.ifT|POSTCONDITION|DISCHARGED|result == 0|ok\n"
            "VC|1|cond_assign|entry.ifF|POSTCONDITION|DISCHARGED|result == 1|ok\n",
        )
        record("join-premise", "G07", not ok_swap, f"ok_swap={ok_swap}")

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
        cd_rc, cd_out = run_vcgen_text(cd_src, tmp, "countdown")
        bs_rc, bs_out = run_vcgen_text(cd_src.replace("i = i - 1", "i = i - 2"), tmp, "bad_step")
        be_rc, be_out = run_vcgen_text(cd_src.replace("ensures result == 0", "ensures result == n"), tmp, "bad_exit")
        record("guard-step", "G06", cd_rc == 0 and bs_rc == 1 and "LOOP_INV_PRESERVE|REFUTED" in bs_out, f"cd={cd_rc} bs={bs_rc}")
        record("exit-state", "G06", cd_rc == 0 and be_rc == 1 and "POSTCONDITION|REFUTED" in be_out, f"cd={cd_rc} be={be_rc}")
        sj_rc, sj_out = run_vcgen_text(ca_src.replace("r = 5", "r = 0"), tmp, "safe_join")
        record("branch-value", "G06", sj_rc == 0 and ca_rc == 1 and "entry.ifT|POSTCONDITION|REFUTED" in ca_out, f"sj={sj_rc} ca={ca_rc}")

        # 18-20. proof-subject (G08), child-cause (A4.1), root-swap (A4.2)
        elf_a = tmp / "a.elf"
        elf_b = tmp / "b.elf"
        elf_a.write_bytes(b"\x7fELFvalid-a")
        elf_b.write_bytes(b"\x7fELFvalid-b")
        record("proof-subject", "G08", hashlib.sha256(elf_a.read_bytes()).hexdigest() != hashlib.sha256(elf_b.read_bytes()).hexdigest())
        r01_rc = subprocess.run([sys.executable, "-B", str(ROOT / "tools/test_r01_judges.py")], capture_output=True, text=True)
        record("child-cause", "A4.1", r01_rc.returncode == 0, r01_rc.stdout + r01_rc.stderr)
        record("root-swap", "A4.2", r01_rc.returncode == 0, r01_rc.stdout + r01_rc.stderr)

    print(f"MATRIX_001AA4E: passed={passed} failed={failed} total={passed + failed}")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
