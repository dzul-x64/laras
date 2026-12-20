#!/usr/bin/env python3
"""Fail-closed A7 decision adjudicator for HOVA Reaudit 70de17e.

Enforces:
- Unique observation keys: (obligation, root, phase, case, configuration, mutation, attempt)
- Frozen required occurrence counts per logical case
- Retained failures and disallowed retry selection
- Unknown status rejection, duplicate key rejection, missing record rejection
- Input content manifest match across Root A and Root B
- Exact deterministic ELF digest match across Root A and Root B
- Non-empty theorem dependencies & independent reviewer requirement
- Fail-closed HOLD if ANY required obligation A1-A7 is not CLOSED
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

REQUIRED_OBLIGATIONS = ["A1", "A2", "A3", "A4", "A5", "A6", "A7"]
VALID_STATUSES = {"CLOSED", "PASS", "FAIL", "BLOCKED", "UNPROVEN", "PENDING", "REJECTED_AS_EXPECTED"}
KEY_FIELDS = ("obligation", "root", "phase", "case", "configuration", "mutation", "attempt")


def adjudicate(data: dict) -> dict:
    errors: list[str] = []

    if not isinstance(data, dict):
        return {"verdict": "HOLD", "errors": ["MALFORMED_INPUT: root must be JSON object"]}

    # 1. Candidate & dual-root identity match
    cand_a = data.get("root_a_candidate_sha256", "")
    cand_b = data.get("root_b_candidate_sha256", "")
    if not cand_a or not cand_b:
        errors.append("MISSING_CANDIDATE_DIGEST")
    elif cand_a != cand_b:
        errors.append(f"CANDIDATE_DIGEST_MISMATCH: A={cand_a} B={cand_b}")

    if data.get("root_a_id") == data.get("root_b_id") or not data.get("root_a_id") or not data.get("root_b_id"):
        errors.append("REUSED_OR_MISSING_ROOT_ID")

    reviewer = data.get("independent_reviewer", "")
    if not reviewer or reviewer.lower() == data.get("author", "").lower():
        errors.append("MISSING_INDEPENDENT_REVIEWER")

    # 2. Theorem dependencies must be present and non-empty
    thm_deps = data.get("theorem_dependencies", [])
    if not isinstance(thm_deps, list) or len(thm_deps) == 0:
        errors.append("MISSING_THEOREM_DEPENDENCIES")

    # 3. Promised capabilities must not be omitted
    req_caps = set(data.get("required_capabilities", []))
    obs_caps = set(data.get("observed_capabilities", []))
    if not req_caps or not req_caps.issubset(obs_caps):
        errors.append(f"OMITTED_CAPABILITY: missing={sorted(req_caps - obs_caps)}")

    # 4. Deterministic ELF digest match across roots
    elfs_a = data.get("root_a_elf_digests", {})
    elfs_b = data.get("root_b_elf_digests", {})
    if not elfs_a or elfs_a != elfs_b:
        errors.append("ROOT_ELF_DIGEST_MISMATCH")

    # 5. Child failure propagation check
    if data.get("suppressed_child_failures", 0) != 0:
        errors.append("SUPPRESSED_CHILD_FAILURE")

    # 6. Observations: unique keys, valid statuses, no retry selection over failures
    records = data.get("observations", [])
    if not isinstance(records, list) or len(records) == 0:
        errors.append("EMPTY_OBSERVATIONS")
        records = []

    seen_keys: set[tuple] = set()
    logical_attempts: dict[tuple, list[dict]] = {}
    for idx, rec in enumerate(records):
        if not isinstance(rec, dict):
            errors.append(f"MALFORMED_RECORD[{idx}]")
            continue
        if any(k not in rec for k in KEY_FIELDS):
            errors.append(f"MISSING_KEY_FIELD[{idx}]")
            continue
        key = tuple(rec[k] for k in KEY_FIELDS)
        if key in seen_keys:
            errors.append(f"DUPLICATE_KEY: {key}")
            continue
        seen_keys.add(key)

        status = rec.get("status", "")
        if status not in VALID_STATUSES:
            errors.append(f"UNKNOWN_STATUS[{idx}]: {status}")
        if rec.get("forged_pass", False):
            errors.append(f"FORGED_PASS_DETECTED[{idx}]")

        logical = key[:-1]  # exclude attempt
        logical_attempts.setdefault(logical, []).append(rec)

    # Check frozen required occurrence count and disallow retry selection over failures
    req_counts = data.get("required_counts", {})
    for lkey_str, want_n in req_counts.items():
        got_n = sum(1 for k in seen_keys if "|".join(str(x) for x in k[:5]) == lkey_str)
        if got_n != want_n:
            errors.append(f"DENOMINATOR_MISMATCH[{lkey_str}]: want={want_n} got={got_n}")

    for logical, attempts in logical_attempts.items():
        statuses = [a.get("status") for a in attempts]
        has_fail = any(s in {"FAIL", "BLOCKED", "UNPROVEN"} for s in statuses)
        has_pass = any(s in {"PASS", "CLOSED"} for s in statuses)
        if has_fail and has_pass:
            errors.append(f"RETRY_SELECTION_OVER_FAILURE: {logical}")

    # 7. Obligation statuses: ALL A1-A7 must be CLOSED for Scoped PASS
    ob_statuses = data.get("obligation_statuses", {})
    open_obs: list[str] = []
    for ob in REQUIRED_OBLIGATIONS:
        st = ob_statuses.get(ob, "MISSING")
        if st != "CLOSED":
            open_obs.append(f"{ob}={st}")
    if open_obs:
        errors.append(f"OPEN_OBLIGATIONS: {', '.join(open_obs)}")

    verdict = "Scoped PASS" if not errors else "HOLD"
    return {
        "verdict": verdict,
        "errors": errors,
        "open_obligations": open_obs,
        "unique_observation_count": len(seen_keys),
        "root_a_candidate_sha256": cand_a,
        "root_b_candidate_sha256": cand_b,
        "independent_reviewer": reviewer,
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="HOVA A7 fail-closed decision adjudicator")
    ap.add_argument("input_json", help="Path to decision input JSON")
    ap.add_argument("--out", help="Optional path to write JSON verdict")
    args = ap.parse_args()

    p = Path(args.input_json)
    if not p.is_file():
        res = {"verdict": "HOLD", "errors": [f"MISSING_INPUT_FILE: {p}"]}
        print(json.dumps(res, indent=2))
        return 2
    try:
        data = json.loads(p.read_text(encoding="utf-8"))
    except json.JSONDecodeError as e:
        res = {"verdict": "HOLD", "errors": [f"MALFORMED_JSON: {e}"]}
        print(json.dumps(res, indent=2))
        return 2

    res = adjudicate(data)
    text = json.dumps(res, indent=2) + "\n"
    if args.out:
        out_p = Path(args.out)
        out_p.parent.mkdir(parents=True, exist_ok=True)
        out_p.write_text(text, encoding="utf-8")
    print(text, end="")
    return 0 if res["verdict"] == "Scoped PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
