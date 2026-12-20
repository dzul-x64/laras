#!/usr/bin/env python3
"""Adversarial regression suite for F01, G01, G02, G03 (provenance, inventory, authentic evidence)."""
from __future__ import annotations

import hashlib
import json
import shutil
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import collect_evidence as col
import generate_r00_r12_deliverables as rep

REPO = Path(__file__).resolve().parents[1]


def sha_bytes(b: bytes) -> str:
    return hashlib.sha256(b).hexdigest()


def make_plan_and_run(tmp: Path) -> tuple[Path, Path]:
    plan_units = [
        {"unit_id": "replay_m00", "group": "historical", "anchor": "M00", "phase": "R08", "argv": [sys.executable, "-c", "print('M00_OK')"], "expected_rc": 0, "allow_empty_log": False},
        {"unit_id": "r06_vcgen", "group": "suite", "anchor": "R06", "phase": "R06", "argv": [sys.executable, "-c", "print('R06_VCGEN: ok=1 failed=0 total=1')"], "expected_rc": 0, "allow_empty_log": False},
        {"unit_id": "neg_ctrl", "group": "suite", "anchor": "F01", "phase": "R01", "argv": [sys.executable, "-c", "import sys; print('EXPECTED_REJECT'); sys.exit(2)"], "expected_rc": 2, "allow_empty_log": False},
    ]
    plan = {"schema": "hova.expected_plan.1", "historical_count": 1, "units": plan_units}
    plan_path = tmp / "plan.json"
    plan_raw = (json.dumps(plan, indent=2) + "\n").encode("utf-8")
    plan_path.write_bytes(plan_raw)
    plan_sha = sha_bytes(plan_raw)

    run_dir = tmp / "run_base"
    (run_dir / "logs").mkdir(parents=True)
    (run_dir / "events").mkdir(parents=True)
    cand_sha = "b" * 64
    git_head = "e" * 40
    tc_sha = "c" * 64
    events = []
    for u in plan_units:
        ev = col.run_unit(u, run_dir, "run-test-1", cand_sha, git_head, tc_sha, plan_sha, tmp, {})
        events.append(ev)
    manifest = {
        "schema": "hova.run_manifest.2",
        "run_id": "run-test-1",
        "candidate_sha256": cand_sha,
        "git_head": git_head,
        "git_dirty": False,
        "toolchain_sha256": tc_sha,
        "expected_plan_sha256": plan_sha,
        "expected_unit_ids": [u["unit_id"] for u in plan_units],
        "event_files": [f"events/{u['unit_id']}.json" for u in plan_units],
        "counts": {"total": len(events), "pass": 2, "rejected_as_expected": 1, "fail": 0},
    }
    (run_dir / "run_manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return plan_path, run_dir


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

    # G01: Real candidate manifest produces 64-hex lowercase digest (never 40-char git SHA)
    cm = col.compute_candidate_manifest(REPO)
    check(
        "g01_candidate_manifest_64hex",
        len(cm["candidate_sha256"]) == 64 and cm["file_count"] > 50,
        f"cm={cm}",
    )

    # G02: Default repo expected_plan.json includes all 22 historical scripts replay_m00..replay_m21
    plan_repo, _ = col.load_expected_plan(REPO / "tools/expected_plan.json")
    hist_ids = {u["unit_id"] for u in plan_repo["units"] if u.get("group") == "historical"}
    expected_22 = {f"replay_m{i:02d}" for i in range(22)}
    check("g02_exact_22_historical_plan", hist_ids == expected_22, f"diff={expected_22 ^ hist_ids}")

    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        plan_path, base_run = make_plan_and_run(tmp)

        def run_case(case: str, mutate) -> tuple[int, dict]:
            u = tmp / f"run_{case}"
            shutil.copytree(base_run, u)
            mutate(u)
            out = tmp / f"out_{case}"
            return rep.build_deliverables(u, out, obligations_initial=None, plan_path=plan_path)

        # Baseline valid
        rc, dec = run_case("baseline", lambda u: None)
        check("g03_baseline_valid_hold", rc == 0 and dec["integrity_valid"] and dec["verdict"] == "HOLD" and not dec["release_authorised"], f"rc={rc} dec={dec}")

        # Missing log
        def m_no_log(u: Path) -> None:
            (u / "logs/r06_vcgen.log").unlink()
        rc, dec = run_case("no_log", m_no_log)
        check("g03_reject_no_log", rc != 0 and not dec["integrity_valid"] and any("MISSING_RAW_LOG" in e for e in dec["integrity_errors"]), str(dec["integrity_errors"]))

        # False log with updated local hash (G03 probe)
        def m_false_log(u: Path) -> None:
            ev_p = u / "events/r06_vcgen.json"
            ev = json.loads(ev_p.read_text(encoding="utf-8"))
            log_p = u / ev["raw_log"]
            data = b"R06_VCGEN: failed=7 total=7\n"
            log_p.write_bytes(data)
            ev["raw_sha256"] = sha_bytes(data)
            ev["raw_bytes"] = len(data)
            ev_p.write_text(json.dumps(ev), encoding="utf-8")
        rc, dec = run_case("false_log_new_hash", m_false_log)
        check("g03_reject_false_log_new_hash", rc != 0 and not dec["integrity_valid"] and any("RAW_LOG_CONFLICT" in e for e in dec["integrity_errors"]), str(dec["integrity_errors"]))

        # rc=127 relabelled expected
        def m_expect127(u: Path) -> None:
            ev_p = u / "events/r06_vcgen.json"
            ev = json.loads(ev_p.read_text(encoding="utf-8"))
            ev.update(returncode=127, expected_rc=127, status="REJECTED_AS_EXPECTED", reason="MISSING_TOOL")
            ev_p.write_text(json.dumps(ev), encoding="utf-8")
        rc, dec = run_case("expect127", m_expect127)
        check("g03_reject_expect127", rc != 0 and not dec["integrity_valid"] and any("MISSING_TOOL" in e or "EXPECTED_RC_TAMPERED" in e for e in dec["integrity_errors"]), str(dec["integrity_errors"]))

        # Joint omission of unit from manifest and events
        def m_omit_joint(u: Path) -> None:
            (u / "events/r06_vcgen.json").unlink()
            (u / "logs/r06_vcgen.log").unlink()
            mp = u / "run_manifest.json"
            m = json.loads(mp.read_text(encoding="utf-8"))
            m["expected_unit_ids"].remove("r06_vcgen")
            m["event_files"].remove("events/r06_vcgen.json")
            mp.write_text(json.dumps(m), encoding="utf-8")
        rc, dec = run_case("omit_unit_joint", m_omit_joint)
        check("g03_reject_omit_unit_joint", rc != 0 and not dec["integrity_valid"] and any("OMITTED_FROM_EXPECTED_PLAN" in e for e in dec["integrity_errors"]), str(dec["integrity_errors"]))

        # Other candidate digest
        def m_other_cand(u: Path) -> None:
            ev_p = u / "events/r06_vcgen.json"
            ev = json.loads(ev_p.read_text(encoding="utf-8"))
            ev["candidate_sha256"] = "a" * 64
            ev_p.write_text(json.dumps(ev), encoding="utf-8")
        rc, dec = run_case("other_candidate", m_other_cand)
        check("g01_reject_other_candidate", rc != 0 and not dec["integrity_valid"] and any("CANDIDATE_MISMATCH" in e for e in dec["integrity_errors"]), str(dec["integrity_errors"]))

        # 40-char git SHA substituted as candidate_sha256
        def m_40char(u: Path) -> None:
            mp = u / "run_manifest.json"
            m = json.loads(mp.read_text(encoding="utf-8"))
            m["candidate_sha256"] = "2cf590b37095cefe44102ed69544fc162479e90e"
            mp.write_text(json.dumps(m), encoding="utf-8")
        rc, dec = run_case("40char_git_sha", m_40char)
        check("g01_reject_40char_git_sha", rc != 0 and not dec["integrity_valid"] and any("INVALID_CANDIDATE_SHA256" in e for e in dec["integrity_errors"]), str(dec["integrity_errors"]))

        # argv=["true"] substitution
        def m_other_cmd(u: Path) -> None:
            ev_p = u / "events/r06_vcgen.json"
            ev = json.loads(ev_p.read_text(encoding="utf-8"))
            ev["argv"] = ["true"]
            ev_p.write_text(json.dumps(ev), encoding="utf-8")
        rc, dec = run_case("other_command", m_other_cmd)
        check("g03_reject_argv_true", rc != 0 and not dec["integrity_valid"] and any("ARGV_MISMATCH" in e for e in dec["integrity_errors"]), str(dec["integrity_errors"]))

        # Missing M00
        def m_missing_m00(u: Path) -> None:
            (u / "events/replay_m00.json").unlink()
            mp = u / "run_manifest.json"
            m = json.loads(mp.read_text(encoding="utf-8"))
            m["expected_unit_ids"].remove("replay_m00")
            m["event_files"].remove("events/replay_m00.json")
            mp.write_text(json.dumps(m), encoding="utf-8")
        rc, dec = run_case("missing_m00", m_missing_m00)
        check("g02_reject_missing_m00", rc != 0 and not dec["integrity_valid"] and any("OMITTED_FROM_EXPECTED_PLAN" in e for e in dec["integrity_errors"]), str(dec["integrity_errors"]))

        # Restored control
        rc, dec = run_case("restored", lambda u: None)
        check("g03_restored_valid", rc == 0 and dec["integrity_valid"] and dec["counts"]["pass"] == 2 and dec["counts"]["rejected_as_expected"] == 1, str(dec))

        # Missing script in collector stays in denominator as FAIL
        miss_ev = col.run_unit(
            {"unit_id": "missing_script", "group": "historical", "anchor": "M99", "phase": "R08", "argv": ["bash", "tools/does_not_exist_m99.sh"], "expected_rc": 0},
            tmp / "miss_run",
            "run-miss",
            "b" * 64,
            "e" * 40,
            "c" * 64,
            "d" * 64,
            tmp,
            {},
        )
        check("g02_collector_missing_script_fails", miss_ev["status"] == "FAIL" and miss_ev["reason"] == "MISSING_SCRIPT" and miss_ev["returncode"] == -1, str(miss_ev))

    print(f"F01_G01_G02_G03_TEST: passed={passed} failed={failed} total={passed + failed}")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
