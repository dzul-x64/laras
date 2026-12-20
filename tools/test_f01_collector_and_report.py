#!/usr/bin/env python3
"""Adversarial regression suite for F01 (computed collector & pure reporter)."""
from __future__ import annotations

import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import collect_evidence as col
import generate_r00_r12_deliverables as rep


def make_fixture(tmp: Path, specs: list[dict]) -> Path:
    tmp.mkdir(parents=True, exist_ok=True)
    run_dir = tmp / "run"
    manifest_path = tmp / "specs.json"
    manifest_path.write_text(json.dumps(specs), encoding="utf-8")
    subprocess.run(
        [sys.executable, "-I", "-B", str(Path(__file__).parent / "collect_evidence.py"),
         "--run-dir", str(run_dir), "--manifest", str(manifest_path),
         "--run-id", "f01-test-run", "--candidate-sha256", "a" * 64],
        check=False,
        capture_output=True,
        text=True,
    )
    return run_dir


def main() -> int:
    passed = 0
    failed = 0

    def check(name: str, cond: bool, detail: str = "") -> None:
        nonlocal passed, failed
        if cond:
            passed += 1
        else:
            print(f"FAIL [{name}]: {detail}")
            failed += 1

    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        base_specs = [
            {"unit_id": "unit_ok", "anchor": "F01", "phase": "R01", "argv": [sys.executable, "-c", "print('hello_ok')"]},
            {"unit_id": "replay_m00", "anchor": "M00", "phase": "R08", "argv": [sys.executable, "-c", "print('m00_ok')"]},
        ]
        good_run = make_fixture(tmp / "good", base_specs)

        # 1. Intact complete fixture
        rc, dec = rep.build_deliverables(good_run, tmp / "out_good")
        check("intact_fixture", rc == 0 and dec["integrity_valid"] and dec["counts"]["pass"] == 2 and dec["verdict"] == "HOLD", str(dec))

        # 2. Absent replay logs (must NOT produce 17 PASS or 22/22)
        rc, dec = rep.build_deliverables(tmp / "nonexistent_run", tmp / "out_absent")
        check("absent_run", rc != 0 and not dec["integrity_valid"] and dec["counts"]["pass"] == 0 and dec["counts"]["historical_replay_total"] == 0, str(dec))

        # 3. Single explicit aggregate failure (real failed child process via collector!)
        fail_specs = [
            {"unit_id": "unit_ok", "anchor": "F01", "phase": "R01", "argv": [sys.executable, "-c", "print('still_ok')"]},
            {"unit_id": "replay_m00", "anchor": "M00", "phase": "R08", "argv": [sys.executable, "-c", "import sys; print('boom'); sys.exit(7)"]},
        ]
        fail_run = make_fixture(tmp / "fail", fail_specs)
        rc, dec = rep.build_deliverables(fail_run, tmp / "out_fail")
        check("real_failed_child", rc != 0 and dec["integrity_valid"] and dec["counts"]["pass"] == 1 and dec["counts"]["fail"] == 1, str(dec))

        # 4. Failed child under a successful wrapper (collector captures direct child exit)
        #    Simulate a wrapper script returning 0 while its claimed replay_m00 event failed
        wrap_run = tmp / "wrap_copy"
        shutil.copytree(fail_run, wrap_run)
        ev_p = wrap_run / "events/replay_m00.json"
        ev = json.loads(ev_p.read_text(encoding="utf-8"))
        ev["status"] = "PASS"  # Lie in status field while returncode is 7
        ev_p.write_text(json.dumps(ev), encoding="utf-8")
        rc, dec = rep.build_deliverables(wrap_run, tmp / "out_wrap")
        check("status_conflict_caught", rc != 0 and not dec["integrity_valid"] and any("STATUS_CONFLICT" in e for e in dec["integrity_errors"]), str(dec))

        # 5. Nonempty unrelated log (extra unlisted event file)
        extra_run = tmp / "extra_copy"
        shutil.copytree(good_run, extra_run)
        (extra_run / "events/rogue.json").write_text("{}", encoding="utf-8")
        rc, dec = rep.build_deliverables(extra_run, tmp / "out_extra")
        check("extra_unlisted_event", rc != 0 and not dec["integrity_valid"] and any("EXTRA_UNLISTED_EVENT_FILES" in e for e in dec["integrity_errors"]), str(dec))

        # 6. Stale previous success (run_id mismatch)
        stale_run = tmp / "stale_copy"
        shutil.copytree(good_run, stale_run)
        ev_p = stale_run / "events/unit_ok.json"
        ev = json.loads(ev_p.read_text(encoding="utf-8"))
        ev["run_id"] = "old-stale-run"
        ev_p.write_text(json.dumps(ev), encoding="utf-8")
        rc, dec = rep.build_deliverables(stale_run, tmp / "out_stale")
        check("stale_run_id", rc != 0 and not dec["integrity_valid"] and any("STALE_RUN_ID" in e for e in dec["integrity_errors"]), str(dec))

        # 7. Truncated log
        trunc_run = tmp / "trunc_copy"
        shutil.copytree(good_run, trunc_run)
        (trunc_run / "logs/unit_ok.log").write_bytes(b"")
        rc, dec = rep.build_deliverables(trunc_run, tmp / "out_trunc")
        check("truncated_log", rc != 0 and not dec["integrity_valid"] and any("EMPTY_RAW_LOG" in e for e in dec["integrity_errors"]), str(dec))

        # 8. Wrong digest (log modified after collection)
        bad_sha_run = tmp / "badsha_copy"
        shutil.copytree(good_run, bad_sha_run)
        (bad_sha_run / "logs/unit_ok.log").write_text("tampered_log\n", encoding="utf-8")
        rc, dec = rep.build_deliverables(bad_sha_run, tmp / "out_badsha")
        check("wrong_digest", rc != 0 and not dec["integrity_valid"] and any("RAW_DIGEST_MISMATCH" in e for e in dec["integrity_errors"]), str(dec))

        # 9. Omitted unit ID in event_files
        omit_run = tmp / "omit_copy"
        shutil.copytree(good_run, omit_run)
        mp = omit_run / "run_manifest.json"
        m = json.loads(mp.read_text(encoding="utf-8"))
        m["event_files"] = m["event_files"][:1]
        mp.write_text(json.dumps(m), encoding="utf-8")
        rc, dec = rep.build_deliverables(omit_run, tmp / "out_omit")
        check("omitted_id", rc != 0 and not dec["integrity_valid"] and any("OMITTED_UNIT_IDS" in e for e in dec["integrity_errors"]), str(dec))

        # 10. Interrupted write (corrupt JSON event file)
        corrupt_run = tmp / "corrupt_copy"
        shutil.copytree(good_run, corrupt_run)
        (corrupt_run / "events/unit_ok.json").write_text('{"unit_id": "unit_ok",', encoding="utf-8")
        rc, dec = rep.build_deliverables(corrupt_run, tmp / "out_corrupt")
        check("corrupt_interrupted_event", rc != 0 and not dec["integrity_valid"] and any("CORRUPT_EVENT_JSON" in e for e in dec["integrity_errors"]), str(dec))

        # 11. Restored intact fixture
        rc, dec = rep.build_deliverables(good_run, tmp / "out_restored")
        check("restored_fixture", rc == 0 and dec["integrity_valid"] and dec["counts"]["pass"] == 2 and dec["counts"]["fail"] == 0, str(dec))

    print(f"F01_COLLECTOR_REPORT_TEST: passed={passed} failed={failed} total={passed + failed}")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
