#!/usr/bin/env python3
"""Dedicated R01 assertion harness for repaired A4.1/A4.2/A7.1/A7.2 judges.

Runs isolated temp copies only (never mutates the live checkout) and logs
every variant's exit code, first cause, and assertion outcome to
evidence/r00_r12_v2/replay/r01_post_fix_probe.log.
"""
from __future__ import annotations

import copy
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
VERIFIER = ROOT / "tools/verify_corpus_inventory.py"
ADJUDICATOR = ROOT / "tools/adjudicate_a1_a7.py"
LOG_PATH = ROOT / "evidence/r00_r12_v4/replay/r01_post_fix_probe.log"
MANIFEST_OUT = ROOT / "evidence/r00_r12_v4/replay/r01_a4_unit_manifest.json"


def sha256_file(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def make_valid_a7_payload() -> dict:
    h = "a" * 64
    obs = [
        {
            "obligation": f"A{i}",
            "root": r,
            "phase": "test",
            "case": "test",
            "configuration": "none",
            "mutation": "none",
            "attempt": 1,
            "status": "PASS",
        }
        for i in range(1, 8)
        for r in ("A", "B")
    ]
    return {
        "root_a_id": "A",
        "root_b_id": "B",
        "root_a_candidate_sha256": h,
        "root_b_candidate_sha256": h,
        "root_a_elf_digests": {"one": h},
        "root_b_elf_digests": {"one": h},
        "independent_reviewer": "B",
        "author": "A",
        "required_capabilities": ["baseline64"],
        "observed_capabilities": ["baseline64"],
        "theorem_dependencies": ["connected_semantic_preservation_checkedAddU8"],
        "required_theorem_dependencies": ["connected_semantic_preservation_checkedAddU8"],
        "obligation_statuses": {f"A{i}": "CLOSED" for i in range(1, 8)},
        "observations": obs,
        "required_counts": {"|".join(str(o[k]) for k in ("obligation", "root", "phase", "case", "configuration")): 1 for o in obs},
        "required_cases": [[o[k] for k in ("obligation", "root", "phase", "case", "configuration", "mutation", "attempt")] for o in obs],
    }


def main() -> int:
    log_lines: list[str] = []
    passed = 0
    failed = 0

    def record(name: str, ok: bool, detail: str) -> None:
        nonlocal passed, failed
        tag = "PASS" if ok else "FAIL"
        line = f"[{tag}] {name}: {detail}"
        log_lines.append(line)
        print(line)
        if ok:
            passed += 1
        else:
            failed += 1

    # --- A4.1 & A4.2 ---
    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        shutil.copytree(ROOT / "tests", d / "tests")
        env = dict(os.environ, LARAS_RUN_ID="r01-post-fix")

        def run_a4(extra_args: list[str] | None = None, extra_env: dict[str, str] | None = None) -> subprocess.CompletedProcess:
            cmd = ["python3", str(VERIFIER), "--root", str(d)] + (extra_args or [])
            e = dict(env)
            if extra_env:
                e.update(extra_env)
            return subprocess.run(cmd, capture_output=True, text=True, env=e)

        # 1. Valid baseline + unit manifest export
        r0 = run_a4(["--manifest-out", str(MANIFEST_OUT)])
        record("A4_valid_control", r0.returncode == 0 and "A4_OK" in r0.stdout, f"rc={r0.returncode} out={r0.stdout.strip()!r}")
        if MANIFEST_OUT.is_file():
            mf = json.loads(MANIFEST_OUT.read_text(encoding="utf-8"))
            ok_mf = (
                mf["corpus_file_count"] == 20
                and len(mf["positive_case_ids"]) == 45
                and len(mf["negative_case_ids"]) == 7
                and mf["holdout_file_count"] == 3
            )
            record(
                "A4_unit_manifest_counts",
                ok_mf,
                f"corpus={mf['corpus_file_count']} pos_cases={len(mf['positive_case_ids'])} neg_cases={len(mf['negative_case_ids'])} holdouts={mf['holdout_file_count']}",
            )
        else:
            record("A4_unit_manifest_counts", False, "manifest file missing")

        # 2. Mutate checked_add_u8 fixture alone (+ -> -) -> rc=16 HASH_MISMATCH
        f = d / "tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.laras"
        inv = d / "tests/a4/corpus_inventory.json"
        roots = d / "tests/a4/inventory_roots.sha256"
        orig_f_sha = sha256_file(f)
        orig_inv_sha = sha256_file(inv)

        f.write_text(f.read_text(encoding="utf-8").replace("a + b", "a - b"), encoding="utf-8")
        r1 = run_a4()
        record(
            "A4.1_fixture_mutated_only",
            r1.returncode == 16 and "HASH_MISMATCH" in r1.stderr and "01_arith_u8_checked.laras" in r1.stderr and "r01-post-fix" in r1.stderr,
            f"rc={r1.returncode} err={r1.stderr.strip().replace(chr(10), ' | ')}",
        )

        # 3. Mutate fixture + inventory -> rc=11 ROOT_DIGEST_MISMATCH
        inv.write_text(inv.read_text(encoding="utf-8").replace(orig_f_sha, sha256_file(f)), encoding="utf-8")
        r2 = run_a4()
        record(
            "A4.2_fixture_and_inventory",
            r2.returncode == 11 and "ROOT_DIGEST_MISMATCH" in r2.stderr,
            f"rc={r2.returncode} err={r2.stderr.strip().replace(chr(10), ' | ')}",
        )

        # 4. Mutate fixture + inventory + local roots file -> MUST REJECT rc=11 EXTERNAL_ANCHOR_MISMATCH
        roots.write_text(roots.read_text(encoding="utf-8").replace(orig_inv_sha, sha256_file(inv)), encoding="utf-8")
        r3 = run_a4()
        record(
            "A4.2_joint_local_root_substitution",
            r3.returncode == 11 and "EXTERNAL_ANCHOR_MISMATCH" in r3.stderr,
            f"rc={r3.returncode} err={r3.stderr.strip().replace(chr(10), ' | ')}",
        )

        # 5. Substituted --roots-file CLI path -> MUST REJECT rc=11 EXTERNAL_ANCHOR_MISMATCH
        alt_roots = d / "alt_roots.sha256"
        alt_roots.write_text(roots.read_text(encoding="utf-8"), encoding="utf-8")
        r4 = run_a4(["--roots-file", str(alt_roots)])
        record(
            "A4.2_substituted_cli_roots_file",
            r4.returncode == 11 and "EXTERNAL_ANCHOR_MISMATCH" in r4.stderr,
            f"rc={r4.returncode} err={r4.stderr.strip().replace(chr(10), ' | ')}",
        )

        # 6. Substituted LARAS_EXTERNAL_ROOTS_SHA256 env -> MUST REJECT rc=11
        shutil.copytree(ROOT / "tests", d / "tests", dirs_exist_ok=True)
        r5 = run_a4(extra_env={"LARAS_EXTERNAL_ROOTS_SHA256": "0" * 64})
        record(
            "A4.2_wrong_external_env_sha",
            r5.returncode == 11 and "EXTERNAL_ANCHOR_MISMATCH" in r5.stderr,
            f"rc={r5.returncode} err={r5.stderr.strip().replace(chr(10), ' | ')}",
        )

        # 7. Restored valid control with real external authority mirror if present
        r6 = run_a4(
            extra_args=(
                ["--external-roots-file", "/tmp/laras_r00_authority/inventory_roots.sha256"]
                if Path("/tmp/laras_r00_authority/inventory_roots.sha256").is_file()
                else []
            )
        )
        record("A4_restored_valid_control", r6.returncode == 0 and "A4_OK" in r6.stdout, f"rc={r6.returncode} out={r6.stdout.strip()!r}")

        # 8. Inner duplicate-path detector still exits rc=14 (DUPLICATE_PATH) independently of external anchor
        dup_code = (
            "import json, sys; from pathlib import Path; "
            "sys.path.insert(0, str(Path('tools').resolve())); "
            "import verify_corpus_inventory as v; "
            "root = Path(sys.argv[1]); "
            "inv = json.loads((root / 'tests/a4/corpus_inventory.json').read_text()); "
            "inv['files'][0] = dict(inv['files'][1]); "
            "v.verify_corpus(root, inv)"
        )
        r7 = subprocess.run(["python3", "-c", dup_code, str(d)], capture_output=True, text=True, cwd=str(ROOT), env=env)
        record(
            "A4.1_inner_duplicate_path_unit",
            r7.returncode == 14 and "DUPLICATE_PATH" in r7.stderr,
            f"rc={r7.returncode} err={r7.stderr.strip().replace(chr(10), ' | ')}",
        )

    # --- A7.1 & A7.2 ---
    with tempfile.TemporaryDirectory() as td:
        p = Path(td) / "case.json"

        def run_a7(payload: dict | str, test_only: bool = True) -> tuple[int, dict]:
            if isinstance(payload, str):
                p.write_text(payload, encoding="utf-8")
            else:
                p.write_text(json.dumps(payload), encoding="utf-8")
            cmd = ["python3", str(ADJUDICATOR), str(p)] + (["--test-only-policy"] if test_only else [])
            res = subprocess.run(cmd, capture_output=True, text=True)
            return res.returncode, json.loads(res.stdout)

        # 1. Valid 14-record test-only control
        base = make_valid_a7_payload()
        rc, out = run_a7(base, test_only=True)
        record(
            "A7_valid_test_only_control",
            rc == 0 and out["verdict"] == "SYNTHETIC_PASS_NOT_AUTHORISED" and out["release_authorised"] is False and out["policy_mode"] == "TEST_ONLY_SYNTHETIC",
            f"rc={rc} verdict={out['verdict']} release_authorised={out['release_authorised']}",
        )

        # 2. A7.1: single FAIL / BLOCKED / UNPROVEN / PENDING / UNKNOWN / CLOSED obs with CLOSED summaries
        for bad_st in ("FAIL", "BLOCKED", "UNPROVEN", "PENDING", "UNKNOWN", "CLOSED"):
            m = copy.deepcopy(base)
            m["observations"][0]["status"] = bad_st
            rc, out = run_a7(m)
            record(
                f"A7.1_single_obs_{bad_st}",
                rc == 1 and out["verdict"] == "HOLD",
                f"rc={rc} verdict={out['verdict']} errors={out['errors'][:2]}",
            )

        # 3. A7.1: conflicting summary (obs PASS, declared UNPROVEN)
        m = copy.deepcopy(base)
        m["obligation_statuses"]["A1"] = "UNPROVEN"
        rc, out = run_a7(m)
        record("A7.1_summary_conflict", rc == 1 and any("SUMMARY_CONFLICT" in e for e in out["errors"]), f"rc={rc} errors={out['errors']}")

        # 4. A7.1: retry laundering (FAIL attempt 1 + PASS attempt 2)
        m = copy.deepcopy(base)
        dup_retry = copy.deepcopy(m["observations"][0])
        dup_retry["attempt"] = 2
        m["observations"][0]["status"] = "FAIL"
        m["observations"].append(dup_retry)
        rc, out = run_a7(m)
        record(
            "A7.1_retry_laundering",
            rc == 1 and any("MULTIPLE_ATTEMPTS_FOR_LOGICAL_CASE" in e for e in out["errors"]),
            f"rc={rc} errors={out['errors'][:2]}",
        )

        # 5. A7.2: 1 record with missing required_counts
        m = copy.deepcopy(base)
        m["observations"] = m["observations"][:1]
        m.pop("required_counts")
        rc, out = run_a7(m)
        record(
            "A7.2_single_obs_missing_required_counts",
            rc == 1 and "MISSING_OR_EMPTY_REQUIRED_COUNTS" in out["errors"],
            f"rc={rc} errors={out['errors'][:2]}",
        )

        # 6. A7.2: duplicated logical case (same key)
        m = copy.deepcopy(base)
        m["observations"].append(copy.deepcopy(m["observations"][0]))
        rc, out = run_a7(m)
        record(
            "A7.2_duplicate_key",
            rc == 1 and any("DUPLICATE_OBSERVATION_KEY" in e for e in out["errors"]),
            f"rc={rc} errors={out['errors'][:2]}",
        )

        # 7. A7.2: omission + extra record at constant total (14 == 14)
        m = copy.deepcopy(base)
        m["observations"].pop(0)  # drop A1/A
        extra = copy.deepcopy(m["observations"][0])  # A1/B
        extra["case"] = "extra_case"
        m["observations"].append(extra)
        rc, out = run_a7(m)
        record(
            "A7.2_omission_plus_extra_constant_total",
            rc == 1 and any("DENOMINATOR_MISMATCH" in e for e in out["errors"]) and any("REQUIRED_CASES_MISMATCH" in e for e in out["errors"]),
            f"rc={rc} errors={out['errors'][:2]}",
        )

        # 8. A7.2: altered mutation ID
        m = copy.deepcopy(base)
        m["observations"][0]["mutation"] = "altered_mut"
        rc, out = run_a7(m)
        record(
            "A7.2_altered_mutation_id",
            rc == 1 and any("REQUIRED_CASES_MISMATCH" in e for e in out["errors"]),
            f"rc={rc} errors={out['errors'][:2]}",
        )

        # 9. A7.2: missing root coverage (all observations under A, none under B)
        m = copy.deepcopy(base)
        m["observations"] = [o for o in m["observations"] if o["root"] == "A"]
        rc, out = run_a7(m)
        record(
            "A7.2_missing_root_coverage",
            rc == 1 and any("MISSING_ROOT_OBSERVATION" in e for e in out["errors"]),
            f"rc={rc} errors={out['errors'][:2]}",
        )

        # 10. A7.2: removed required proof dependency
        m = copy.deepcopy(base)
        m["theorem_dependencies"] = ["unrelated_thm"]
        rc, out = run_a7(m)
        record(
            "A7.2_removed_proof_dependency",
            rc == 1 and any("MISSING_REQUIRED_THEOREM_DEPENDENCIES" in e for e in out["errors"]),
            f"rc={rc} errors={out['errors'][:2]}",
        )

        # 11. Duplicate JSON field rejection
        raw_dup = '{"root_a_id":"A","root_a_id":"B"}'
        rc, out = run_a7(raw_dup)
        record(
            "A7.2_duplicate_json_field",
            rc == 2 and any("MALFORMED_JSON" in e for e in out["errors"]),
            f"rc={rc} errors={out['errors']}",
        )

        # 12. Restored valid control
        rc, out = run_a7(base, test_only=True)
        record(
            "A7_restored_valid_control",
            rc == 0 and out["verdict"] == "SYNTHETIC_PASS_NOT_AUTHORISED",
            f"rc={rc} verdict={out['verdict']}",
        )

    summary = f"R01_JUDGES_HARNESS: passed={passed} failed={failed} total={passed + failed}"
    log_lines.append(summary)
    print(summary)
    LOG_PATH.parent.mkdir(parents=True, exist_ok=True)
    LOG_PATH.write_text("\n".join(log_lines) + "\n", encoding="utf-8")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
