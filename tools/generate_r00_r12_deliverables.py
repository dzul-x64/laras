#!/usr/bin/env python3
"""Pure verifier, aggregator, and renderer for LARAS R00-R12 evidence (repairs F01, G01, G02, G03).

Guarantees:
- Requires 64-char lowercase hex candidate_sha256 (rejects 40-char git SHA).
- Loads the frozen execution plan (tools/expected_plan.json) and verifies that
  every planned unit (including all 22 historical scripts replay_m00..replay_m21)
  is present, unmodified in argv/expected_rc, and completed.
- Rejects rc=127 / MISSING_TOOL / MISSING_SCRIPT even when relabelled as
  REJECTED_AS_EXPECTED.
- Cross-checks raw logs for contradictory failure markers when returncode==0.
- Verifies every referenced raw_log exists, is non-empty (unless planned),
  and matches its recomputed SHA-256 digest.
- Always keeps release_authorised=False and verdict=HOLD when external
  independent authority is absent or any integrity/verification error occurs.
"""
from __future__ import annotations

import argparse
import hashlib
import hmac
import json
import os
import re
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
CONTRADICTORY_LOG_RE = re.compile(
    r"(?:^|\n)\s*(?:"
    r"Traceback \(most recent call last\):"
    r"|\[COLLECTOR_MISSING_SCRIPT\]"
    r"|\[COLLECTOR_TIMEOUT\]"
    r"|\[COLLECTOR_EXEC_ERROR\]"
    r"|INTEGRITY_ERROR\b"
    r"|status=FAIL\b"
    r"|FAIL:\s"
    r"|\S+:\s*failed=[1-9]\d*\b"
    r")",
    re.MULTILINE,
)

REQUIRED_EVENT_FIELDS = (
    "unit_id",
    "anchor",
    "phase",
    "argv",
    "cwd",
    "run_id",
    "candidate_sha256",
    "start_utc",
    "end_utc",
    "duration_monotonic_ms",
    "expected_rc",
    "returncode",
    "signal",
    "timed_out",
    "completed",
    "raw_log",
    "raw_bytes",
    "raw_sha256",
    "status",
    "reason",
)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def atomic_write_text(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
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


def _no_dup_pairs(pairs: list[tuple[str, object]]) -> dict[str, object]:
    d: dict[str, object] = {}
    for k, v in pairs:
        if k in d:
            raise ValueError(f"DUPLICATE_JSON_KEY: {k}")
        d[k] = v
    return d


def _strict_loads(text: str) -> object:
    return json.loads(
        text,
        object_pairs_hook=_no_dup_pairs,
        parse_constant=lambda c: (_ for _ in ()).throw(ValueError(f"NONFINITE_JSON: {c}")),
    )


def load_plan(plan_path: Path) -> tuple[dict[str, dict], list[str], list[str]]:
    if not plan_path.is_file():
        return {}, [], [f"MISSING_EXPECTED_PLAN: {plan_path}"]
    try:
        doc = _strict_loads(plan_path.read_text(encoding="utf-8"))
    except Exception as exc:
        return {}, [], [f"MALFORMED_EXPECTED_PLAN: {exc}"]
    if not isinstance(doc, dict) or doc.get("schema") != "laras.expected_plan.1":
        return {}, [], ["INVALID_EXPECTED_PLAN_SCHEMA"]
    units = doc.get("units")
    if not isinstance(units, list) or not units:
        return {}, [], ["EMPTY_EXPECTED_PLAN"]
    by_id: dict[str, dict] = {}
    order: list[str] = []
    for u in units:
        if not isinstance(u, dict) or not u.get("unit_id"):
            return {}, [], ["MALFORMED_EXPECTED_PLAN_UNIT"]
        uid = u["unit_id"]
        if uid in by_id:
            return {}, [], [f"DUPLICATE_EXPECTED_PLAN_UNIT: {uid}"]
        by_id[uid] = u
        order.append(uid)
    return by_id, order, []


def verify_and_load_run(
    run_dir: Path,
    plan_path: Path | None = None,
) -> tuple[dict, list[dict], list[str], dict[str, dict]]:
    integrity_errors: list[str] = []
    if plan_path is None:
        plan_path = Path(__file__).resolve().parents[1] / "tools/expected_plan.json"
    plan_by_id, plan_order, plan_errors = load_plan(plan_path)
    integrity_errors.extend(plan_errors)

    manifest_path = run_dir / "run_manifest.json"
    if not manifest_path.is_file():
        return {}, [], integrity_errors + [f"MISSING_RUN_MANIFEST: {manifest_path}"], plan_by_id

    try:
        manifest = _strict_loads(manifest_path.read_text(encoding="utf-8"))
    except Exception as exc:
        return {}, [], integrity_errors + [f"MALFORMED_RUN_MANIFEST: {exc}"], plan_by_id

    if not isinstance(manifest, dict):
        return {}, [], integrity_errors + ["MALFORMED_RUN_MANIFEST: root must be object"], plan_by_id

    run_id = manifest.get("run_id")
    candidate_sha = manifest.get("candidate_sha256")
    if not isinstance(run_id, str) or not run_id:
        integrity_errors.append("MISSING_RUN_ID")
    if not isinstance(candidate_sha, str) or not HEX64_RE.match(candidate_sha):
        integrity_errors.append(f"INVALID_CANDIDATE_SHA256: {candidate_sha!r} (expected 64-hex lowercase)")

    manifest_ids = manifest.get("expected_unit_ids")
    if not isinstance(manifest_ids, list) or not manifest_ids:
        integrity_errors.append("MISSING_EXPECTED_UNIT_IDS")
        manifest_ids = []

    if len(manifest_ids) != len(set(manifest_ids)):
        integrity_errors.append("DUPLICATE_EXPECTED_UNIT_IDS")

    # Enforce frozen expected_plan.json (detects joint omission from manifest + events)
    if plan_order:
        plan_set = set(plan_order)
        manifest_set = set(manifest_ids)
        omitted_from_plan = sorted(plan_set - manifest_set)
        extra_not_in_plan = sorted(manifest_set - plan_set)
        if omitted_from_plan:
            integrity_errors.append(f"OMITTED_FROM_EXPECTED_PLAN: {omitted_from_plan}")
        if extra_not_in_plan:
            integrity_errors.append(f"EXTRA_NOT_IN_EXPECTED_PLAN: {extra_not_in_plan}")
        expected_ids = plan_order
    else:
        expected_ids = list(manifest_ids)

    event_files = manifest.get("event_files")
    if not isinstance(event_files, list):
        integrity_errors.append("MISSING_EVENT_FILES")
        event_files = []

    # Load all events listed by manifest plus any extra files on disk in events/
    seen_ids: set[str] = set()
    observations: list[dict] = []

    events_dir = run_dir / "events"
    on_disk_events = sorted(p.relative_to(run_dir).as_posix() for p in events_dir.glob("*.json")) if events_dir.is_dir() else []
    listed_set = set(event_files)
    extra_on_disk = sorted(set(on_disk_events) - listed_set)
    if extra_on_disk:
        integrity_errors.append(f"UNLISTED_EVENT_FILES: {extra_on_disk}")

    for ef in event_files:
        ep = run_dir / ef
        if not ep.is_file():
            integrity_errors.append(f"MISSING_EVENT_FILE: {ef}")
            continue
        try:
            ev = _strict_loads(ep.read_text(encoding="utf-8"))
        except Exception as exc:
            integrity_errors.append(f"MALFORMED_EVENT_FILE[{ef}]: {exc}")
            continue
        if not isinstance(ev, dict):
            integrity_errors.append(f"MALFORMED_EVENT_ROOT[{ef}]")
            continue

        uid = ev.get("unit_id")
        if not isinstance(uid, str) or not uid:
            integrity_errors.append(f"MISSING_UNIT_ID[{ef}]")
            continue
        if uid in seen_ids:
            integrity_errors.append(f"DUPLICATE_EVENT_UNIT_ID: {uid}")
            continue
        seen_ids.add(uid)

        missing_fields = [f for f in REQUIRED_EVENT_FIELDS if f not in ev]
        if missing_fields:
            integrity_errors.append(f"MISSING_EVENT_FIELDS[{uid}]: {missing_fields}")

        unit_identity_err = False
        if ev.get("run_id") != run_id:
            integrity_errors.append(f"RUN_ID_MISMATCH[{uid}]")
            unit_identity_err = True
        ev_cand = ev.get("candidate_sha256")
        if not isinstance(ev_cand, str) or not HEX64_RE.match(ev_cand):
            integrity_errors.append(f"INVALID_EVENT_CANDIDATE_SHA256[{uid}]: {ev_cand!r}")
            unit_identity_err = True
        elif ev_cand != candidate_sha:
            integrity_errors.append(f"CANDIDATE_MISMATCH[{uid}]")
            unit_identity_err = True

        man_tc = manifest.get("toolchain_sha256")
        ev_tc = ev.get("toolchain_sha256")
        if isinstance(man_tc, str) and man_tc and ev_tc != man_tc:
            integrity_errors.append(f"TOOLCHAIN_MISMATCH[{uid}]: expected={man_tc} got={ev_tc!r}")
            unit_identity_err = True

        planned = plan_by_id.get(uid)
        if planned is not None:
            if list(ev.get("argv", [])) != list(planned["argv"]):
                integrity_errors.append(f"ARGV_MISMATCH[{uid}]: got={ev.get('argv')} expected={planned['argv']}")
                unit_identity_err = True
            if ev.get("expected_rc") != planned.get("expected_rc", 0):
                integrity_errors.append(
                    f"EXPECTED_RC_TAMPERED[{uid}]: got={ev.get('expected_rc')} expected={planned.get('expected_rc', 0)}"
                )
                unit_identity_err = True
            allow_empty = bool(planned.get("allow_empty_log", False))
            plan_group = planned.get("group", "suite")
        else:
            allow_empty = bool(ev.get("allow_empty_log", False))
            plan_group = ev.get("group", "suite")

        if ev.get("completed") is not True:
            integrity_errors.append(f"INCOMPLETE_EVENT[{uid}]")
            unit_identity_err = True
        dur = ev.get("duration_monotonic_ms")
        if not isinstance(dur, (int, float)) or isinstance(dur, bool) or dur < 0:
            integrity_errors.append(f"INVALID_DURATION[{uid}]: {dur!r}")
            unit_identity_err = True

        rc = ev.get("returncode")
        exp_rc = ev.get("expected_rc")
        if type(rc) is not int or type(exp_rc) is not int:
            integrity_errors.append(f"INVALID_RC_TYPE[{uid}]")
            unit_identity_err = True

        raw_rel = ev.get("raw_log")
        raw_path = (run_dir / raw_rel) if isinstance(raw_rel, str) else None
        recomputed_sha = None
        recomputed_bytes = None
        raw_text = ""
        log_ok = False
        if raw_path is None or not raw_path.is_file():
            integrity_errors.append(f"MISSING_RAW_LOG[{uid}]: {raw_rel}")
        else:
            raw_bytes = raw_path.read_bytes()
            recomputed_bytes = len(raw_bytes)
            recomputed_sha = hashlib.sha256(raw_bytes).hexdigest()
            raw_text = raw_bytes.decode("utf-8", errors="replace")
            if not allow_empty and recomputed_bytes == 0:
                integrity_errors.append(f"EMPTY_RAW_LOG[{uid}]")
            elif recomputed_sha != ev.get("raw_sha256"):
                integrity_errors.append(f"RAW_LOG_SHA256_MISMATCH[{uid}]")
            elif recomputed_bytes != ev.get("raw_bytes"):
                integrity_errors.append(f"RAW_LOG_SIZE_MISMATCH[{uid}]")
            else:
                log_ok = True

        # Reject rc=127 / missing tool relabelled as REJECTED_AS_EXPECTED
        ev_reason = str(ev.get("reason", ""))
        if rc == 127 or ev_reason.startswith("MISSING_TOOL") or ev_reason == "MISSING_SCRIPT":
            integrity_errors.append(f"MISSING_TOOL_OR_SCRIPT_NOT_PASS[{uid}]: rc={rc} reason={ev_reason}")
            v_status = "FAIL"
            v_reason = ev_reason or "MISSING_TOOL"
        elif ev.get("timed_out") is True:
            v_status = "FAIL"
            v_reason = "TIMEOUT"
        elif ev.get("signal") is not None:
            v_status = "FAIL"
            v_reason = f"SIGNAL_{ev.get('signal')}"
        elif not log_ok:
            v_status = "FAIL"
            v_reason = "RAW_LOG_INVALID"
        elif unit_identity_err:
            v_status = "FAIL"
            v_reason = "EXECUTION_MISMATCH"
        elif rc == exp_rc:
            if exp_rc == 0 and CONTRADICTORY_LOG_RE.search(raw_text):
                integrity_errors.append(f"RAW_LOG_CONFLICT[{uid}]: failure marker found in rc=0 log")
                v_status = "FAIL"
                v_reason = "RAW_LOG_CONFLICT"
            else:
                v_status = "PASS" if exp_rc == 0 else "REJECTED_AS_EXPECTED"
                v_reason = "OK" if exp_rc == 0 else f"EXPECTED_RC_{exp_rc}"
        else:
            v_status = "FAIL"
            v_reason = f"UNEXPECTED_RC_{rc}"

        obs = {
            "unit_id": uid,
            "group": plan_group,
            "anchor": ev.get("anchor"),
            "phase": ev.get("phase"),
            "argv": ev.get("argv"),
            "run_id": ev.get("run_id"),
            "candidate_sha256": ev.get("candidate_sha256"),
            "git_head": ev.get("git_head"),
            "toolchain_sha256": ev.get("toolchain_sha256"),
            "start_utc": ev.get("start_utc"),
            "end_utc": ev.get("end_utc"),
            "duration_monotonic_ms": dur,
            "expected_rc": exp_rc,
            "returncode": rc,
            "signal": ev.get("signal"),
            "timed_out": ev.get("timed_out"),
            "raw_log": raw_rel,
            "recomputed_raw_bytes": recomputed_bytes,
            "recomputed_raw_sha256": recomputed_sha,
            "claimed_status": ev.get("status"),
            "verified_status": v_status,
            "verified_reason": v_reason,
        }
        if ev.get("status") != v_status:
            integrity_errors.append(f"STATUS_MISMATCH[{uid}]: claimed={ev.get('status')} verified={v_status}")
        observations.append(obs)

    missing_ids = sorted(set(expected_ids) - seen_ids)
    extra_ids = sorted(seen_ids - set(expected_ids))
    if missing_ids:
        integrity_errors.append(f"OMITTED_UNIT_IDS: {missing_ids}")
    if extra_ids:
        integrity_errors.append(f"EXTRA_UNIT_IDS: {extra_ids}")
    if not observations:
        integrity_errors.append("EMPTY_RUN: zero observed units")

    return manifest, observations, integrity_errors, plan_by_id


def _verify_parent_journal(
    journal_path: Path,
    key_path: Path | None,
    observations: list[dict],
) -> tuple[bool, list[str]]:
    errs: list[str] = []
    if not journal_path.is_file():
        return False, [f"JOURNAL: missing parent journal {journal_path}"]
    if key_path is None or not key_path.is_file():
        return False, ["JOURNAL: missing journal HMAC key file"]
    try:
        jdoc = _strict_loads(journal_path.read_text(encoding="utf-8"))
    except Exception as exc:
        return False, [f"JOURNAL: malformed parent journal: {exc}"]
    if not isinstance(jdoc, dict) or not isinstance(jdoc.get("entries"), dict):
        return False, ["JOURNAL: invalid parent journal structure"]
    mac = jdoc.get("hmac_sha256")
    if not isinstance(mac, str) or not HEX64_RE.match(mac):
        return False, ["JOURNAL: missing or invalid hmac_sha256"]
    canon = json.dumps(jdoc["entries"], sort_keys=True, separators=(",", ":")).encode("utf-8")
    expected_mac = hmac.new(key_path.read_bytes().strip(), canon, hashlib.sha256).hexdigest()
    if not hmac.compare_digest(expected_mac, mac):
        return False, ["JOURNAL: HMAC verification failed"]
    j_entries = jdoc["entries"]
    for obs in observations:
        uid = obs["unit_id"]
        if uid not in j_entries:
            errs.append(f"JOURNAL: missing unit {uid} in parent journal")
            obs["verified_status"] = "FAIL"
            obs["verified_reason"] = "JOURNAL"
            continue
        je = j_entries[uid]
        if (
            je.get("raw_sha256") != obs.get("recomputed_raw_sha256")
            or je.get("raw_bytes") != obs.get("recomputed_raw_bytes")
            or list(je.get("argv", [])) != list(obs.get("argv", []))
            or je.get("returncode") != obs.get("returncode")
        ):
            errs.append(f"JOURNAL: mismatch for unit {uid} against authenticated parent journal")
            obs["verified_status"] = "FAIL"
            obs["verified_reason"] = "JOURNAL"
    return len(errs) == 0, errs


def build_deliverables(
    run_dir: Path,
    out_dir: Path,
    obligations_initial: Path | None = None,
    plan_path: Path | None = None,
    parent_journal: Path | None = None,
    journal_hmac_key_file: Path | None = None,
) -> tuple[int, dict]:
    manifest, observations, integrity_errors, plan_by_id = verify_and_load_run(run_dir, plan_path=plan_path)
    authenticated_observation = False
    if parent_journal is not None:
        j_ok, j_errs = _verify_parent_journal(parent_journal, journal_hmac_key_file, observations)
        integrity_errors.extend(j_errs)
        authenticated_observation = j_ok and len(integrity_errors) == 0

    local_consistency_valid = len(integrity_errors) == 0
    if not local_consistency_valid:
        execution_integrity = "INVALID"
    elif authenticated_observation:
        execution_integrity = "AUTHENTICATED_JOURNAL_MATCH"
    else:
        execution_integrity = "UNVERIFIED"
    # E1: offline candidate files can NEVER assert integrity_valid=True without authenticated observation.
    integrity_valid = bool(authenticated_observation and local_consistency_valid)

    pass_count = sum(1 for o in observations if o["verified_status"] == "PASS")
    rej_count = sum(1 for o in observations if o["verified_status"] == "REJECTED_AS_EXPECTED")
    fail_count = sum(1 for o in observations if o["verified_status"] == "FAIL")
    missing_count = sum(1 for o in observations if o["verified_status"] == "MISSING")
    total_obs = len(observations)
    expected_total = len(plan_by_id) if plan_by_id else (len(manifest.get("expected_unit_ids", [])) if isinstance(manifest, dict) else 0)

    hist_obs = [o for o in observations if o.get("group") == "historical" or o["unit_id"].startswith("replay_m")]
    hist_pass = sum(1 for o in hist_obs if o["verified_status"] == "PASS")
    hist_expected = sum(1 for u in plan_by_id.values() if u.get("group") == "historical") if plan_by_id else len(hist_obs)

    suite_obs = [o for o in observations if o not in hist_obs]
    suite_pass = sum(1 for o in suite_obs if o["verified_status"] == "PASS")
    suite_expected = sum(1 for u in plan_by_id.values() if u.get("group") != "historical") if plan_by_id else len(suite_obs)

    decision = {
        "schema": "laras.decision.4",
        "supersedes": "evidence/r00_r12_v3/decision.json",
        "generated_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ"),
        "run_id": manifest.get("run_id") if isinstance(manifest, dict) else None,
        "candidate_sha256": manifest.get("candidate_sha256") if isinstance(manifest, dict) else None,
        "git_head": manifest.get("git_head") if isinstance(manifest, dict) else None,
        "git_dirty": manifest.get("git_dirty") if isinstance(manifest, dict) else None,
        "toolchain_sha256": manifest.get("toolchain_sha256") if isinstance(manifest, dict) else None,
        "verdict": "HOLD",
        "release_authorised": False,
        "independence_status": "BLOCKED",
        "execution_integrity": execution_integrity,
        "authenticated_observation": authenticated_observation,
        "local_consistency_valid": local_consistency_valid,
        "integrity_valid": integrity_valid,
        "integrity_errors": integrity_errors,
        "counts": {
            "expected_units": expected_total,
            "observed_units": total_obs,
            "pass": pass_count,
            "rejected_as_expected": rej_count,
            "fail": fail_count,
            "missing": missing_count,
            "historical_replay_pass": hist_pass,
            "historical_replay_total": hist_expected,
            "suite_pass": suite_pass,
            "suite_total": suite_expected,
        },
        "distinct_start_timestamps": len({o.get("start_utc") for o in observations if o.get("start_utc")}),
        "reasons": (
            (["INTEGRITY_INVALID"] if not integrity_valid else [])
            + (["UNIT_FAILURES_PRESENT"] if fail_count > 0 else [])
            + (["MISSING_UNITS_PRESENT"] if missing_count > 0 else [])
            + ["EXTERNAL_INDEPENDENCE_BLOCKED"]
        ),
    }

    obs_jsonl = "".join(json.dumps(o, sort_keys=True) + "\n" for o in observations)
    atomic_write_text(out_dir / "observations.jsonl", obs_jsonl)
    atomic_write_text(out_dir / "decision.json", json.dumps(decision, indent=2) + "\n")

    proofs = {
        "schema": "laras.proofs.3",
        "supersedes": "evidence/r00_r12_v2/proofs.json",
        "run_id": decision["run_id"],
        "candidate_sha256": decision["candidate_sha256"],
        "git_head": decision["git_head"],
        "integrity_valid": integrity_valid,
        "lean_toolchain": "4.37.1",
        "units": [
            {
                "unit_id": o["unit_id"],
                "anchor": o["anchor"],
                "status": o["verified_status"],
                "returncode": o["returncode"],
                "raw_sha256": o["recomputed_raw_sha256"],
            }
            for o in observations
            if o["anchor"] in {"A1", "A2", "A3", "A5", "A6", "F05", "F07", "R06"} or o["unit_id"].startswith("replay_m")
        ],
    }
    atomic_write_text(out_dir / "proofs.json", json.dumps(proofs, indent=2) + "\n")

    if obligations_initial and obligations_initial.is_file():
        init_doc = json.loads(obligations_initial.read_text(encoding="utf-8"))
        by_anchor: dict[str, list[dict]] = {}
        for o in observations:
            by_anchor.setdefault(o["anchor"], []).append(o)
        derived_rows = []
        for row in init_doc.get("obligations", []):
            drow = dict(row)
            matched = by_anchor.get(row["id"], [])
            if not matched:
                drow["derived_status"] = "UNPROVEN"
                drow["evidence_units"] = []
            elif any(m["verified_status"] in {"FAIL", "MISSING"} for m in matched):
                drow["derived_status"] = "FAIL"
                drow["evidence_units"] = [m["unit_id"] for m in matched]
            else:
                drow["derived_status"] = "LOCAL_PASS_PENDING_INDEPENDENCE"
                drow["evidence_units"] = [m["unit_id"] for m in matched]
            derived_rows.append(drow)
        derived_doc = {
            "schema": "laras.obligations_derived.3",
            "ledger_role": "DERIVED_FROM_VALIDATED_RUN",
            "initial_ledger": str(obligations_initial),
            "run_id": decision["run_id"],
            "integrity_valid": integrity_valid,
            "total_ids": len(derived_rows),
            "obligations": derived_rows,
        }
        atomic_write_text(out_dir / "obligations_derived.json", json.dumps(derived_doc, indent=2) + "\n")

    lines = [
        "# LARAS R00-R12 Corrective Report v3 (Computed From Verified Raw Events)",
        "",
        f"- **Verdict**: `{decision['verdict']}`",
        f"- **release_authorised**: `{decision['release_authorised']}`",
        f"- **independence_status**: `{decision['independence_status']}`",
        f"- **integrity_valid**: `{integrity_valid}`",
        f"- **run_id**: `{decision['run_id']}`",
        f"- **candidate_sha256** (content manifest): `{decision['candidate_sha256']}`",
        f"- **git_head** (separate): `{decision['git_head']}` (dirty={decision['git_dirty']})",
        f"- **toolchain_sha256**: `{decision['toolchain_sha256']}`",
        f"- **observed / expected units**: `{total_obs} / {expected_total}`",
        f"- **PASS**: `{pass_count}` | **REJECTED_AS_EXPECTED**: `{rej_count}` | **FAIL**: `{fail_count}` | **MISSING**: `{missing_count}`",
        f"- **historical replay scripts (M00–M21)**: `{hist_pass} / {hist_expected}`",
        f"- **R00–R12 test suites**: `{suite_pass} / {suite_expected}`",
        f"- **distinct start timestamps**: `{decision['distinct_start_timestamps']}`",
        "",
    ]
    if integrity_errors:
        lines.append("## Integrity Errors")
        lines.append("")
        for err in integrity_errors:
            lines.append(f"- `{err}`")
        lines.append("")

    lines.extend([
        "## Observed Units",
        "",
        "| Unit | Group | Anchor | Phase | RC | Expected RC | Status | Reason | Duration (ms) | SHA-256 (prefix) |",
        "|---|---|---|---|---:|---:|---|---|---:|---|",
    ])
    for o in observations:
        sha_p = (o.get("recomputed_raw_sha256") or "NONE")[:12]
        lines.append(
            f"| `{o['unit_id']}` | `{o['group']}` | `{o['anchor']}` | `{o['phase']}` | {o['returncode']} | {o['expected_rc']} | `{o['verified_status']}` | `{o['verified_reason']}` | {o['duration_monotonic_ms']} | `{sha_p}` |"
        )
    lines.append("")
    atomic_write_text(out_dir / "REPORT.md", "\n".join(lines))

    rc_out = 0 if (local_consistency_valid and fail_count == 0 and missing_count == 0 and total_obs > 0) else 1
    return rc_out, decision


def main() -> int:
    parser = argparse.ArgumentParser(description="Compute R00-R12 deliverables from validated raw events.")
    parser.add_argument("--run-dir", type=Path, default=Path("evidence/r00_r12_v4/run_final"))
    parser.add_argument("--out-dir", type=Path, default=Path("evidence/r00_r12_v4"))
    parser.add_argument("--obligations-initial", type=Path, default=Path("evidence/r00_r12_v4/obligations_initial.json"))
    parser.add_argument("--plan", type=Path, default=None, help="Override expected_plan.json path")
    parser.add_argument("--parent-journal", type=Path, default=None, help="Authenticated external parent journal JSON")
    parser.add_argument("--journal-hmac-key-file", type=Path, default=None, help="HMAC key for parent journal verification")
    args = parser.parse_args()

    rc, decision = build_deliverables(
        args.run_dir,
        args.out_dir,
        args.obligations_initial,
        plan_path=args.plan,
        parent_journal=args.parent_journal,
        journal_hmac_key_file=args.journal_hmac_key_file,
    )
    print(json.dumps({
        "verdict": decision["verdict"],
        "execution_integrity": decision["execution_integrity"],
        "local_consistency_valid": decision["local_consistency_valid"],
        "integrity_valid": decision["integrity_valid"],
        "counts": decision["counts"],
        "integrity_errors": decision["integrity_errors"][:10],
    }, indent=2))
    return rc


if __name__ == "__main__":
    sys.exit(main())
