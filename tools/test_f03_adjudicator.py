#!/usr/bin/env python3
"""Adversarial regression suite for F03 (protected-fact adjudicator)."""
from __future__ import annotations

import copy
import hashlib
import hmac
import json
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import adjudicate_a1_a7 as adj


def make_valid_payload() -> tuple[dict, dict]:
    cand = "a" * 64
    obs = []
    req_counts: dict[str, int] = {}
    exp_keys: list[list[str]] = []
    exp_outcomes: dict[str, dict] = {}
    for ob in ["A1", "A2", "A3", "A4", "A5", "A6", "A7"]:
        for rt in ["ROOT_A", "ROOT_B"]:
            k = [ob, rt, "R08", f"case_{ob}", "baseline", "none", "1"]
            obs.append({
                "obligation": ob, "root": rt, "phase": "R08", "case": f"case_{ob}",
                "configuration": "baseline", "mutation": "none", "attempt": "1",
                "status": "PASS", "rc": 0, "reason": "OK", "effect": "OK",
            })
            req_counts["|".join(k[:6])] = 1
            exp_keys.append(k)
            exp_outcomes["|".join(k)] = {"status": "PASS", "rc": 0, "reason": "OK", "effect": "OK"}
    # Add one valid negative control
    neg_k = ["A4", "ROOT_A", "R01", "neg_bad_hash", "baseline", "tamper_byte", "1"]
    obs.append({
        "obligation": "A4", "root": "ROOT_A", "phase": "R01", "case": "neg_bad_hash",
        "configuration": "baseline", "mutation": "tamper_byte", "attempt": "1",
        "status": "REJECTED_AS_EXPECTED", "rc": 11, "reason": "EXTERNAL_ANCHOR_MISMATCH", "effect": "NO_COMMIT",
    })
    req_counts["|".join(neg_k[:6])] = 1
    exp_keys.append(neg_k)
    exp_outcomes["|".join(neg_k)] = {"status": "REJECTED_AS_EXPECTED", "rc": 11, "reason": "EXTERNAL_ANCHOR_MISMATCH", "effect": "NO_COMMIT"}

    payload = {
        "root_a_id": "ROOT_A",
        "root_b_id": "ROOT_B",
        "root_a_candidate_sha256": cand,
        "root_b_candidate_sha256": cand,
        "root_a_elf_digests": {"bin": "b" * 64},
        "root_b_elf_digests": {"bin": "b" * 64},
        "independent_reviewer": "external_auditor",
        "author": "candidate_author",
        "required_capabilities": ["baseline64"],
        "observed_capabilities": ["baseline64"],
        "theorem_dependencies": ["thm_a1"],
        "required_theorem_dependencies": ["thm_a1"],
        "obligation_statuses": {ob: "CLOSED" for ob in ["A1", "A2", "A3", "A4", "A5", "A6", "A7"]},
        "observations": obs,
        "required_counts": req_counts,
        "required_cases": exp_keys,
    }
    policy = {
        "schema": "laras.policy.test.1",
        "candidate_sha256": cand,
        "roots": ["ROOT_A", "ROOT_B"],
        "required_theorem_dependencies": ["thm_a1"],
        "required_capabilities": ["baseline64"],
        "expected_keys": exp_keys,
        "expected_outcomes": exp_outcomes,
    }
    return payload, policy


def main() -> int:
    passed = 0
    failed = 0
    script = str(Path(__file__).parent / "adjudicate_a1_a7.py")

    def check(name: str, cond: bool, detail: str = "") -> None:
        nonlocal passed, failed
        if cond:
            passed += 1
        else:
            print(f"FAIL [{name}]: {detail}")
            failed += 1

    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        base_payload, base_policy = make_valid_payload()
        pol_path = tmp / "policy.json"
        pol_bytes = json.dumps(base_policy, indent=2).encode("utf-8")
        pol_path.write_bytes(pol_bytes)
        pol_sha = hashlib.sha256(pol_bytes).hexdigest()

        def run_cli(payload_text: str, extra_args: list[str] | None = None) -> tuple[int, dict]:
            p = tmp / "payload.json"
            p.write_text(payload_text, encoding="utf-8")
            cmd = [sys.executable, "-I", "-B", script, str(p)]
            if extra_args:
                cmd.extend(extra_args)
            proc = subprocess.run(cmd, capture_output=True, text=True)
            return proc.returncode, json.loads(proc.stdout)

        # 1. STANDARD mode without locked policy -> HOLD
        rc, out = run_cli(json.dumps(base_payload))
        check("standard_no_policy_blocked", rc == 1 and out["verdict"] == "HOLD" and any("MISSING_OR_INVALID_LOCKED_POLICY" in e for e in out["errors"]), str(out))

        # 2. STANDARD mode with wrong policy SHA -> HOLD
        rc, out = run_cli(json.dumps(base_payload), ["--policy", str(pol_path), "--policy-sha256", "0" * 64])
        check("standard_bad_policy_sha", rc == 1 and out["verdict"] == "HOLD" and any("POLICY_SHA256_MISMATCH" in e for e in out["errors"]), str(out))

        # 3. G04: test policy on STANDARD production route MUST be rejected even with matching SHA-256
        rc, out = run_cli(json.dumps(base_payload), ["--policy", str(pol_path), "--policy-sha256", pol_sha])
        check(
            "g04_reject_test_policy_on_standard_route",
            rc == 1 and out["verdict"] == "HOLD" and out["release_authorised"] is False
            and any("TEST_POLICY_ON_PRODUCTION_ROUTE" in e for e in out["errors"])
            and any("UNTRUSTED_DECISION" in e for e in out["errors"]),
            str(out),
        )

        # 3b. G04: production policy without operator decision MUST remain HOLD / BLOCKED,
        # while local_analysis_status distinguishes valid unsigned local analysis.
        prod_policy = copy.deepcopy(base_policy)
        prod_policy["schema"] = "laras.policy.prod.1"
        prod_policy["purpose"] = "production"
        prod_policy["trusted_issuers"] = ["laras-operator-ci"]
        prod_policy["audience"] = "laras-prod-adjudicator"
        prod_pol_path = tmp / "prod_policy.json"
        prod_pol_bytes = json.dumps(prod_policy, indent=2).encode("utf-8")
        prod_pol_path.write_bytes(prod_pol_bytes)
        prod_pol_sha = hashlib.sha256(prod_pol_bytes).hexdigest()
        rc, out = run_cli(json.dumps(base_payload), ["--policy", str(prod_pol_path), "--policy-sha256", prod_pol_sha])
        check(
            "g04_reject_prod_policy_without_trust_root",
            rc == 1 and out["verdict"] == "HOLD" and out["independence_status"] == "BLOCKED"
            and out.get("local_analysis_status") == "LOCAL_PASS_PENDING_INDEPENDENCE"
            and any("UNTRUSTED_DECISION" in e for e in out["errors"]),
            str(out),
        )

        # 3c. G04: bad ELF digest 'x' even when equal in both roots MUST FAIL
        mut_elf = copy.deepcopy(base_payload)
        mut_elf["root_a_elf_digests"] = mut_elf["root_b_elf_digests"] = {"bad": "x"}
        rc, out = run_cli(json.dumps(mut_elf), ["--policy", str(prod_pol_path), "--policy-sha256", prod_pol_sha])
        check(
            "g04_reject_bad_elf_digest_equal_both_roots",
            rc == 1 and out["verdict"] == "HOLD" and any("INVALID_ELF_DIGEST" in e for e in out["errors"]),
            str(out),
        )

        # 3d. G04: deleted expected_outcomes MUST FAIL
        no_out_pol = copy.deepcopy(prod_policy)
        no_out_pol.pop("expected_outcomes")
        no_out_p = tmp / "no_outcomes.json"
        no_out_b = json.dumps(no_out_pol, indent=2).encode("utf-8")
        no_out_p.write_bytes(no_out_b)
        no_out_sha = hashlib.sha256(no_out_b).hexdigest()
        rc, out = run_cli(json.dumps(base_payload), ["--policy", str(no_out_p), "--policy-sha256", no_out_sha])
        check(
            "g04_reject_missing_expected_outcomes",
            rc == 1 and out["verdict"] == "HOLD" and any("MISSING_EXPECTED_OUTCOMES" in e for e in out["errors"]),
            str(out),
        )

        # 4. Synthetic --test-only-policy -> SYNTHETIC_PASS_NOT_AUTHORISED (never Scoped PASS)
        rc, out = run_cli(json.dumps(base_payload), ["--test-only-policy"])
        check("test_only_synthetic_label", rc == 0 and out["verdict"] == "SYNTHETIC_PASS_NOT_AUTHORISED" and out["policy_mode"] == "TEST_ONLY_SYNTHETIC" and out["release_authorised"] is False, str(out))

        # 5. Probe: mutation replaced (even when required_cases dropped)
        mut = copy.deepcopy(base_payload)
        mut.pop("required_cases", None)
        mut["observations"][0]["mutation"] = "unrelated"
        rc, out = run_cli(json.dumps(mut), ["--policy", str(pol_path), "--policy-sha256", pol_sha])
        check("probe_mutation_replaced_locked", rc == 1 and out["verdict"] == "HOLD", str(out))
        rc2, out2 = run_cli(json.dumps(mut), ["--test-only-policy"])
        check("probe_mutation_replaced_synthetic", rc2 == 1 and out2["verdict"] == "HOLD", str(out2))

        # 6. Probe: rc=127 MISSING_CARGO rejected as expected -> MUST FAIL
        mut = copy.deepcopy(base_payload)
        mut["observations"][-1].update(status="REJECTED_AS_EXPECTED", rc=127, reason="MISSING_CARGO")
        rc, out = run_cli(json.dumps(mut), ["--policy", str(pol_path), "--policy-sha256", pol_sha])
        check("probe_rc127_missing_cargo", rc == 1 and out["verdict"] == "HOLD" and any("INVALID_REJECTION_RC" in e for e in out["errors"]), str(out))

        # 7. Probe: both identities changed (case & candidate required_cases rewritten together)
        mut = copy.deepcopy(base_payload)
        mut["observations"][0]["case"] = "substitute"
        mut["required_cases"][0][3] = "substitute"
        mut["required_counts"] = {k.replace("case_A1", "substitute"): v for k, v in mut["required_counts"].items()}
        rc, out = run_cli(json.dumps(mut), ["--policy", str(pol_path), "--policy-sha256", pol_sha])
        check("probe_both_identities_changed", rc == 1 and out["verdict"] == "HOLD" and any("POLICY_KEYS_MISMATCH" in e for e in out["errors"]), str(out))

        # 8. Probe: bad digest 'x' on both roots -> MUST FAIL
        mut = copy.deepcopy(base_payload)
        mut["root_a_candidate_sha256"] = "x"
        mut["root_b_candidate_sha256"] = "x"
        rc, out = run_cli(json.dumps(mut), ["--test-only-policy"])
        check("probe_bad_digest_x", rc == 1 and out["verdict"] == "HOLD" and any("INVALID_CANDIDATE_DIGEST_FORMAT" in e for e in out["errors"]), str(out))

        # 9. Extra unknown top-level key
        mut = copy.deepcopy(base_payload)
        mut["rogue_override"] = True
        rc, out = run_cli(json.dumps(mut), ["--policy", str(pol_path), "--policy-sha256", pol_sha])
        check("extra_top_key", rc == 1 and any("UNKNOWN_TOP_KEYS" in e for e in out["errors"]), str(out))

        # 10. Bool as int for rc
        mut = copy.deepcopy(base_payload)
        mut["observations"][0]["rc"] = False
        rc, out = run_cli(json.dumps(mut), ["--policy", str(pol_path), "--policy-sha256", pol_sha])
        check("bool_as_int_rc", rc == 1 and any("INVALID_RC_TYPE" in e for e in out["errors"]), str(out))

        # 11. Duplicate JSON key
        rc, out = run_cli('{"root_a_id":"A","root_a_id":"B"}', ["--test-only-policy"])
        check("duplicate_json_key", rc == 2 and any("MALFORMED_JSON" in e for e in out["errors"]), str(out))

        # 12. Non-finite JSON constant
        rc, out = run_cli('{"root_a_id": NaN}', ["--test-only-policy"])
        check("nonfinite_json", rc == 2 and any("MALFORMED_JSON" in e for e in out["errors"]), str(out))

        # 13. Root reuse
        mut = copy.deepcopy(base_payload)
        mut["root_b_id"] = "ROOT_A"
        rc, out = run_cli(json.dumps(mut), ["--policy", str(pol_path), "--policy-sha256", pol_sha])
        check("root_reuse", rc == 1 and any("REUSED_OR_MISSING_ROOT_ID" in e for e in out["errors"]), str(out))

        # 14. One-sided failure + summary override
        mut = copy.deepcopy(base_payload)
        mut["observations"][0]["status"] = "FAIL"
        mut["obligation_statuses"]["A1"] = "CLOSED"
        rc, out = run_cli(json.dumps(mut), ["--policy", str(pol_path), "--policy-sha256", pol_sha])
        check("one_sided_failure_summary_override", rc == 1 and any("SUMMARY_CONFLICT" in e for e in out["errors"]), str(out))

        # 15. Restored valid synthetic policy
        rc, out = run_cli(json.dumps(base_payload), ["--test-only-policy"])
        check("restored_valid_synthetic", rc == 0 and out["verdict"] == "SYNTHETIC_PASS_NOT_AUTHORISED" and out["release_authorised"] is False, str(out))

        # 16. E0 REVERSED: obsolete --trust-root-file with arbitrary issuer & verified_by_external_service=True MUST FAIL
        att_path = tmp / "trust_root.json"
        att_path.write_text(json.dumps({
            "verified_by_external_service": True,
            "purpose": "production",
            "issuer": "untrusted-local",
            "audience": "unrelated",
            "run_id": "unrelated",
            "candidate_sha256": base_payload["root_a_candidate_sha256"],
            "policy_sha256": prod_pol_sha,
        }), encoding="utf-8")
        rc, out = run_cli(json.dumps(base_payload), ["--policy", str(prod_pol_path), "--policy-sha256", prod_pol_sha, "--trust-root-file", str(att_path)])
        check(
            "e0_reject_obsolete_trust_root_file",
            rc == 1 and out["verdict"] == "HOLD" and out["independence_status"] == "BLOCKED"
            and out["release_authorised"] is False
            and any("OBSOLETE_TRUST_ROOT_FILE_IGNORED" in e for e in out["errors"])
            and any("UNTRUSTED_DECISION" in e for e in out["errors"]),
            str(out),
        )

        # Helper to build an operator-HMAC-signed decision envelope (isolated temp key)
        key_bytes = b"operator-test-hmac-key-0123456789abcdef"
        key_path = tmp / "operator.key"
        key_path.write_bytes(key_bytes)

        def sign_decision(**overrides):
            dec = {
                "issuer": "laras-operator-ci",
                "audience": "laras-prod-adjudicator",
                "run_id": "op-run-001",
                "nonce": "nonce-001",
                "purpose": "production",
                "candidate_sha256": base_payload["root_a_candidate_sha256"],
                "policy_sha256": prod_pol_sha,
            }
            dec.update(overrides)
            canon = json.dumps(dec, sort_keys=True, separators=(",", ":")).encode("utf-8")
            dec["hmac_sha256"] = hmac.new(key_bytes, canon, hashlib.sha256).hexdigest()
            p = tmp / "op_decision.json"
            p.write_text(json.dumps(dec), encoding="utf-8")
            return p

        # 17. E0 genuine operator-authenticated positive control (still release_authorised=False)
        dec_ok = sign_decision()
        rc, out = run_cli(
            json.dumps(base_payload),
            [
                "--policy", str(prod_pol_path),
                "--policy-sha256", prod_pol_sha,
                "--operator-decision", str(dec_ok),
                "--operator-hmac-key-file", str(key_path),
                "--expected-audience", "laras-prod-adjudicator",
            ],
        )
        check(
            "e0_operator_hmac_positive_control",
            rc == 0 and out["verdict"] == "Scoped PASS" and out["independence_status"] == "EXTERNALLY_ATTESTED"
            and out["release_authorised"] is False,
            str(out),
        )

        # 18. E0 auth-origin: arbitrary issuer rejected even with valid MAC
        dec_bad_iss = sign_decision(issuer="untrusted-local")
        rc, out = run_cli(
            json.dumps(base_payload),
            [
                "--policy", str(prod_pol_path),
                "--policy-sha256", prod_pol_sha,
                "--operator-decision", str(dec_bad_iss),
                "--operator-hmac-key-file", str(key_path),
                "--expected-audience", "laras-prod-adjudicator",
            ],
        )
        check("e0_reject_bad_issuer", rc == 1 and out["verdict"] == "HOLD" and any("UNTRUSTED_DECISION" in e for e in out["errors"]), str(out))

        # 19. E0 auth-context: wrong audience rejected in isolation
        dec_bad_aud = sign_decision(audience="other-service")
        rc, out = run_cli(
            json.dumps(base_payload),
            [
                "--policy", str(prod_pol_path),
                "--policy-sha256", prod_pol_sha,
                "--operator-decision", str(dec_bad_aud),
                "--operator-hmac-key-file", str(key_path),
                "--expected-audience", "laras-prod-adjudicator",
            ],
        )
        check("e0_reject_wrong_audience", rc == 1 and out["verdict"] == "HOLD" and any("AUDIENCE" in e for e in out["errors"]), str(out))

        # 20. E0 auth-replay: reused nonce rejected in isolation
        nonces_path = tmp / "consumed.json"
        nonces_path.write_text(json.dumps(["op-run-001:nonce-001"]), encoding="utf-8")
        dec_replay = sign_decision()
        rc, out = run_cli(
            json.dumps(base_payload),
            [
                "--policy", str(prod_pol_path),
                "--policy-sha256", prod_pol_sha,
                "--operator-decision", str(dec_replay),
                "--operator-hmac-key-file", str(key_path),
                "--expected-audience", "laras-prod-adjudicator",
                "--consumed-nonces-file", str(nonces_path),
            ],
        )
        check("e0_reject_replay", rc == 1 and out["verdict"] == "HOLD" and any("REPLAY" in e for e in out["errors"]), str(out))

        # 21. E0 auth-domain: wrong purpose rejected in isolation
        dec_bad_purp = sign_decision(purpose="synthetic")
        rc, out = run_cli(
            json.dumps(base_payload),
            [
                "--policy", str(prod_pol_path),
                "--policy-sha256", prod_pol_sha,
                "--operator-decision", str(dec_bad_purp),
                "--operator-hmac-key-file", str(key_path),
                "--expected-audience", "laras-prod-adjudicator",
            ],
        )
        check("e0_reject_wrong_purpose", rc == 1 and out["verdict"] == "HOLD" and any("POLICY" in e for e in out["errors"]), str(out))

    print(f"F03_ADJUDICATOR_TEST: passed={passed} failed={failed} total={passed + failed}")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
