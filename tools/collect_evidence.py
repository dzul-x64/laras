#!/usr/bin/env python3
"""Independent process collector for HOVA R00-R12 evidence (repairs F01).

Runs pinned commands directly as subprocesses (never via a masking wrapper),
records individual child process lifecycle metadata, monotonic durations,
actual UTC start/end timestamps, OS returncode/signal/timeout, stdout+stderr
raw logs, and SHA-256 digests. Writes run_manifest.json atomically.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ")


def atomic_write_text(path: Path, text: str) -> None:
    tmp = path.parent / f".{path.name}.tmp.{os.getpid()}.{time.monotonic_ns()}"
    try:
        with tmp.open("w", encoding="utf-8") as f:
            f.write(text)
            f.flush()
            os.fsync(f.fileno())
        os.replace(tmp, path)
    finally:
        if tmp.exists():
            tmp.unlink(missing_ok=True)


def run_unit(
    spec: dict,
    run_dir: Path,
    run_id: str,
    candidate_sha: str,
    cwd: Path,
    env: dict[str, str],
) -> dict:
    uid = spec["unit_id"]
    argv = list(spec["argv"])
    expected_rc = spec.get("expected_rc", 0)
    timeout_s = spec.get("timeout_s", 300)
    allow_empty_log = bool(spec.get("allow_empty_log", False))

    log_path = run_dir / "logs" / f"{uid}.log"
    event_path = run_dir / "events" / f"{uid}.json"

    start_utc = utc_now()
    t0 = time.monotonic()
    timed_out = False
    signal_num: int | None = None
    rc: int | None = None
    output_bytes = b""

    try:
        proc = subprocess.run(
            argv,
            cwd=cwd,
            env=env,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            timeout=timeout_s,
            check=False,
        )
        rc = proc.returncode
        if rc is not None and rc < 0:
            signal_num = -rc
        output_bytes = proc.stdout or b""
    except subprocess.TimeoutExpired as exc:
        timed_out = True
        rc = -999
        out = exc.stdout or b""
        output_bytes = (out if isinstance(out, bytes) else out.encode("utf-8")) + b"\n[COLLECTOR_TIMEOUT]\n"
    except FileNotFoundError as exc:
        rc = 127
        output_bytes = f"[COLLECTOR_EXEC_ERROR] {exc}\n".encode("utf-8")
    except Exception as exc:
        rc = 126
        output_bytes = f"[COLLECTOR_ERROR] {exc}\n".encode("utf-8")

    duration_ms = round((time.monotonic() - t0) * 1000.0, 3)
    end_utc = utc_now()

    log_path.parent.mkdir(parents=True, exist_ok=True)
    log_path.write_bytes(output_bytes)
    raw_sha = sha256_bytes(output_bytes)

    if timed_out:
        status = "FAIL"
        reason = "TIMEOUT"
    elif signal_num is not None:
        status = "FAIL"
        reason = f"SIGNAL_{signal_num}"
    elif rc == expected_rc:
        if not allow_empty_log and len(output_bytes) == 0:
            status = "FAIL"
            reason = "EMPTY_LOG"
        else:
            status = "PASS" if expected_rc == 0 else "REJECTED_AS_EXPECTED"
            reason = "OK" if expected_rc == 0 else f"EXPECTED_RC_{expected_rc}"
    else:
        status = "FAIL"
        reason = f"UNEXPECTED_RC_{rc}"

    event = {
        "schema": "hova.event.1",
        "unit_id": uid,
        "anchor": spec.get("anchor", uid),
        "phase": spec.get("phase", "R08"),
        "argv": argv,
        "cwd": str(cwd),
        "run_id": run_id,
        "candidate_sha256": candidate_sha,
        "start_utc": start_utc,
        "end_utc": end_utc,
        "duration_monotonic_ms": duration_ms,
        "expected_rc": expected_rc,
        "returncode": rc,
        "signal": signal_num,
        "timed_out": timed_out,
        "completed": True,
        "allow_empty_log": allow_empty_log,
        "raw_log": str(log_path.relative_to(run_dir).as_posix()),
        "raw_bytes": len(output_bytes),
        "raw_sha256": raw_sha,
        "status": status,
        "reason": reason,
    }
    event_path.parent.mkdir(parents=True, exist_ok=True)
    atomic_write_text(event_path, json.dumps(event, indent=2) + "\n")
    return event


def default_units(repo: Path) -> list[dict]:
    units: list[dict] = [
        {"unit_id": "f02_obligations", "anchor": "F02", "phase": "R00", "argv": [sys.executable, "-I", "-B", "tools/test_f02_obligations.py"]},
        {"unit_id": "f01_collector_report", "anchor": "F01", "phase": "R01", "argv": [sys.executable, "-I", "-B", "tools/test_f01_collector_and_report.py"]},
        {"unit_id": "r01_judges", "anchor": "A7", "phase": "R01", "argv": [sys.executable, "-I", "-B", "tools/test_r01_judges.py"]},
        {"unit_id": "f03_adjudicator", "anchor": "F03", "phase": "R01", "argv": [sys.executable, "-I", "-B", "tools/test_f03_adjudicator.py"]},
        {"unit_id": "a4_corpus_gate", "anchor": "A4", "phase": "R01", "argv": ["bash", "tools/test_a4_corpus_gate.sh"]},
        {"unit_id": "a4_evaluator_challenges", "anchor": "A4", "phase": "R01", "argv": ["bash", "tools/test_a4_evaluator_challenges.sh"]},
        {"unit_id": "f04_capabilities", "anchor": "F04", "phase": "R02", "argv": [sys.executable, "-I", "-B", "tools/test_r02_semantics_and_deferred.py"]},
        {"unit_id": "f05_canonical_ir", "anchor": "F05", "phase": "R03", "argv": [sys.executable, "-I", "-B", "tools/test_r03_canonical_ir_a2.py"]},
        {"unit_id": "f06_tx_and_r04", "anchor": "F06", "phase": "R04", "argv": [sys.executable, "-I", "-B", "tools/test_f06_transaction_and_r04.py"]},
        {"unit_id": "r05_contracts", "anchor": "R05", "phase": "R05", "argv": [sys.executable, "-I", "-B", "tools/test_r05_contracts_erasure.py"]},
        {"unit_id": "r06_vcgen", "anchor": "R06", "phase": "R06", "argv": [sys.executable, "-I", "-B", "tools/test_r06_vcgen.py"]},
        {"unit_id": "f07_proof_authority", "anchor": "F07", "phase": "R07", "argv": [sys.executable, "-I", "-B", "tools/test_r07_proof_authority.py"]},
        {"unit_id": "a3_requalification", "anchor": "A3", "phase": "R08", "argv": [sys.executable, "-I", "-B", "tools/test_a3_requalification.py"]},
        {"unit_id": "r09_backend_qual", "anchor": "R09", "phase": "R09", "argv": [sys.executable, "-I", "-B", "tools/test_r09_backend_qual.py"]},
        {"unit_id": "r10_bootstrap_closure", "anchor": "R10", "phase": "R10", "argv": [sys.executable, "-I", "-B", "tools/test_r10_bootstrap_closure.py"]},
        {"unit_id": "r11_differential", "anchor": "R11", "phase": "R11", "argv": [sys.executable, "-I", "-B", "tools/test_r11_differential.py"]},
        {"unit_id": "r12_reproducibility", "anchor": "R12", "phase": "R12", "argv": [sys.executable, "-I", "-B", "tools/test_r12_reproducibility.py"]},
        {"unit_id": "cargo_test", "anchor": "R08", "phase": "R08", "argv": ["cargo", "test", "--offline", "--manifest-path", "compiler/Cargo.toml"]},
    ]
    # Expand each historical replay_m00..replay_m21 script individually (never hide behind replay_all.sh)
    for i in range(0, 22):
        script = repo / f"tools/replay_m{i:02d}.sh"
        if script.is_file():
            units.append(
                {
                    "unit_id": f"replay_m{i:02d}",
                    "anchor": f"M{i:02d}",
                    "phase": "R08",
                    "argv": ["bash", f"tools/replay_m{i:02d}.sh"],
                }
            )
    return units


def main() -> int:
    parser = argparse.ArgumentParser(description="Collect raw HOVA evidence events.")
    parser.add_argument("--run-dir", type=Path, required=True)
    parser.add_argument("--manifest", type=Path, default=None, help="JSON list of unit specs")
    parser.add_argument("--run-id", type=str, default=None)
    parser.add_argument("--candidate-sha256", type=str, default=None)
    parser.add_argument("--cwd", type=Path, default=None)
    args = parser.parse_args()

    repo = Path(__file__).resolve().parents[1]
    cwd = args.cwd.resolve() if args.cwd else repo
    run_dir = args.run_dir.resolve()
    (run_dir / "logs").mkdir(parents=True, exist_ok=True)
    (run_dir / "events").mkdir(parents=True, exist_ok=True)

    run_id = args.run_id or f"run-{datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')}-{os.getpid()}"
    if args.candidate_sha256:
        candidate_sha = args.candidate_sha256
    else:
        p = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, text=True, capture_output=True)
        candidate_sha = p.stdout.strip() if p.returncode == 0 else "UNKNOWN"

    env = dict(os.environ)
    elan_home = Path.home() / ".cache/m00/elan-home"
    if elan_home.is_dir():
        env["ELAN_HOME"] = str(elan_home)
        env["PATH"] = f"{elan_home / 'bin'}:{env.get('PATH', '')}"

    if args.manifest is not None:
        units = json.loads(args.manifest.read_text(encoding="utf-8"))
    else:
        units = default_units(repo)

    started_utc = utc_now()
    t_all = time.monotonic()
    events: list[dict] = []
    expected_ids: list[str] = []

    for spec in units:
        uid = spec["unit_id"]
        expected_ids.append(uid)
        ev = run_unit(spec, run_dir, run_id, candidate_sha, cwd, env)
        events.append(ev)
        print(f"[{ev['status']}] {uid} rc={ev['returncode']} {ev['duration_monotonic_ms']}ms ({ev['reason']})", flush=True)

    ended_utc = utc_now()
    manifest = {
        "schema": "hova.run_manifest.1",
        "run_id": run_id,
        "candidate_sha256": candidate_sha,
        "started_utc": started_utc,
        "ended_utc": ended_utc,
        "total_duration_monotonic_ms": round((time.monotonic() - t_all) * 1000.0, 3),
        "expected_unit_ids": expected_ids,
        "event_files": [f"events/{uid}.json" for uid in expected_ids],
        "counts": {
            "total": len(events),
            "pass": sum(1 for e in events if e["status"] == "PASS"),
            "rejected_as_expected": sum(1 for e in events if e["status"] == "REJECTED_AS_EXPECTED"),
            "fail": sum(1 for e in events if e["status"] == "FAIL"),
        },
    }
    atomic_write_text(run_dir / "run_manifest.json", json.dumps(manifest, indent=2) + "\n")
    return 0 if manifest["counts"]["fail"] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
