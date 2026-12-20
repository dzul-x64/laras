#!/usr/bin/env python3
"""Fail-closed A7 decision adjudicator for HOVA R01 (A7.1 & A7.2).

Enforces:
- Strict JSON parsing (rejects duplicate keys and non-finite numbers)
- Unique observation keys: (obligation, root, phase, case, configuration, mutation, attempt)
- Independent status derivation from raw observations (NEVER trusts summary status)
- Any single FAIL, BLOCKED, UNPROVEN, or PENDING observation forces HOLD
- Both root_a_id and root_b_id must cover every required obligation A1-A7
- Rejects conflicting declared obligation_statuses vs derived status
- Rejects unknown observation statuses (including raw "CLOSED")
- Rejects retry laundering / multiple attempts per logical case
- Mandatory non-empty required_counts matching every logical key AND total count
  (catches omission, extra record at constant total, and missing required_counts)
- Exact required_cases / expected_keys set match when supplied (including mutation ID)
- Non-empty theorem_dependencies and no removed required_theorem_dependencies
- Input content manifest match and deterministic ELF digest match across Root A and Root B
- Independent reviewer requirement and release_authorised=False without external authority
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

REQUIRED_OBLIGATIONS = ["A1", "A2", "A3", "A4", "A5", "A6", "A7"]
PASSING_OBS_STATUSES = {"PASS", "REJECTED_AS_EXPECTED"}
BLOCKING_OBS_STATUSES = {"FAIL", "BLOCKED", "UNPROVEN", "PENDING"}
VALID_OBS_STATUSES = PASSING_OBS_STATUSES | BLOCKING_OBS_STATUSES
SEVERITY_ORDER = {"FAIL": 4, "BLOCKED": 3, "UNPROVEN": 2, "PENDING": 1}
KEY_FIELDS = ("obligation", "root", "phase", "case", "configuration", "mutation", "attempt")


def _reject_duplicate_keys(pairs: list[tuple[str, object]]) -> dict:
    obj: dict = {}
    for k, v in pairs:
        if k in obj:
            raise ValueError(f"duplicate JSON field '{k}'")
        obj[k] = v
    return obj


def _reject_nonfinite(val: str) -> None:
    raise ValueError(f"non-finite JSON number '{val}'")


def _is_int(v: object) -> bool:
    return type(v) is int


def _derive_worst_status(statuses: list[str]) -> str:
    if not statuses:
        return "MISSING"
    bad = [s for s in statuses if s in BLOCKING_OBS_STATUSES]
    if bad:
        return max(bad, key=lambda s: SEVERITY_ORDER[s])
    if all(s in PASSING_OBS_STATUSES for s in statuses):
        return "CLOSED"
    return "UNKNOWN"


def adjudicate(data: dict, test_only_policy: bool = False) -> dict:
    errors: list[str] = []

    if not isinstance(data, dict):
        return {
            "verdict": "HOLD",
            "errors": ["MALFORMED_INPUT: root must be JSON object"],
            "release_authorised": False,
            "policy_mode": "TEST_ONLY" if test_only_policy else "STANDARD",
        }

    # 1. Candidate & dual-root identity match
    cand_a = data.get("root_a_candidate_sha256", "")
    cand_b = data.get("root_b_candidate_sha256", "")
    if not isinstance(cand_a, str) or not isinstance(cand_b, str) or not cand_a or not cand_b:
        errors.append("MISSING_CANDIDATE_DIGEST")
    elif cand_a != cand_b:
        errors.append(f"CANDIDATE_DIGEST_MISMATCH: A={cand_a} B={cand_b}")

    root_a = data.get("root_a_id", "")
    root_b = data.get("root_b_id", "")
    if not isinstance(root_a, str) or not isinstance(root_b, str) or not root_a or not root_b or root_a == root_b:
        errors.append("REUSED_OR_MISSING_ROOT_ID")
    valid_roots = {r for r in (root_a, root_b) if isinstance(r, str) and r}

    reviewer = data.get("independent_reviewer", "")
    author = data.get("author", "")
    if not isinstance(reviewer, str) or not reviewer or (isinstance(author, str) and reviewer.lower() == author.lower()):
        errors.append("MISSING_INDEPENDENT_REVIEWER")

    # 2. Theorem dependencies must be present, non-empty, and complete
    thm_deps = data.get("theorem_dependencies", [])
    if not isinstance(thm_deps, list) or len(thm_deps) == 0 or not all(isinstance(t, str) and t.strip() for t in thm_deps):
        errors.append("MISSING_THEOREM_DEPENDENCIES")
        thm_dep_set: set[str] = set()
    else:
        thm_dep_set = set(thm_deps)

    req_thm_deps = data.get("required_theorem_dependencies")
    if req_thm_deps is not None:
        if not isinstance(req_thm_deps, list) or len(req_thm_deps) == 0:
            errors.append("INVALID_REQUIRED_THEOREM_DEPENDENCIES")
        else:
            missing_thms = sorted(set(req_thm_deps) - thm_dep_set)
            if missing_thms:
                errors.append(f"MISSING_THEOREM_DEPENDENCY: {missing_thms}")

    # 3. Promised capabilities must not be omitted
    req_caps_raw = data.get("required_capabilities", [])
    obs_caps_raw = data.get("observed_capabilities", [])
    if not isinstance(req_caps_raw, list) or not isinstance(obs_caps_raw, list):
        errors.append("INVALID_CAPABILITIES_TYPE")
        req_caps: set[str] = set()
        obs_caps: set[str] = set()
    else:
        req_caps = set(req_caps_raw)
        obs_caps = set(obs_caps_raw)
    if not req_caps or not req_caps.issubset(obs_caps):
        errors.append(f"OMITTED_CAPABILITY: missing={sorted(req_caps - obs_caps)}")

    # 4. Deterministic ELF digest match across roots
    elfs_a = data.get("root_a_elf_digests", {})
    elfs_b = data.get("root_b_elf_digests", {})
    if not isinstance(elfs_a, dict) or not isinstance(elfs_b, dict) or not elfs_a or elfs_a != elfs_b:
        errors.append("ROOT_ELF_DIGEST_MISMATCH")

    # 5. Child failure propagation check
    suppressed = data.get("suppressed_child_failures", 0)
    if not _is_int(suppressed) or suppressed != 0:
        errors.append("SUPPRESSED_CHILD_FAILURE")

    # 6. Observations: unique keys, strict statuses, root validity, no retry laundering
    records = data.get("observations", [])
    if not isinstance(records, list) or len(records) == 0:
        errors.append("EMPTY_OBSERVATIONS")
        records = []

    seen_keys: set[tuple] = set()
    logical_attempts: dict[tuple, list[dict]] = {}
    obs_by_ob_root: dict[tuple[str, str], list[str]] = {}
    obs_by_ob: dict[str, list[str]] = {}
    logical_key5_counts: dict[str, int] = {}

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

        ob, r_id = key[0], key[1]
        if valid_roots and r_id not in valid_roots:
            errors.append(f"UNKNOWN_ROOT[{idx}]: {r_id}")

        status = rec.get("status", "")
        if not isinstance(status, str) or status not in VALID_OBS_STATUSES:
            errors.append(f"UNKNOWN_STATUS[{idx}]: {status}")
        elif status in BLOCKING_OBS_STATUSES:
            errors.append(f"OBSERVATION_NOT_PASSING[{idx}]: {ob} {status}")

        if rec.get("forged_pass", False):
            errors.append(f"FORGED_PASS_DETECTED[{idx}]")

        if isinstance(ob, str) and isinstance(r_id, str) and isinstance(status, str):
            obs_by_ob_root.setdefault((ob, r_id), []).append(status)
            obs_by_ob.setdefault(ob, []).append(status)

        logical_case = key[:-1]  # (obligation, root, phase, case, configuration, mutation)
        logical_attempts.setdefault(logical_case, []).append(rec)

        lkey5 = "|".join(str(x) for x in key[:5])
        logical_key5_counts[lkey5] = logical_key5_counts.get(lkey5, 0) + 1

    # Check retry laundering / multiple attempts per logical case
    for logical, attempts in logical_attempts.items():
        if len(attempts) > 1:
            errors.append(f"RETRY_LAUNDERING_OR_FAILURE: multiple attempts ({len(attempts)}) for {logical}")
        statuses = [a.get("status") for a in attempts]
        has_fail = any(s in BLOCKING_OBS_STATUSES for s in statuses)
        has_pass = any(s in PASSING_OBS_STATUSES for s in statuses)
        if has_fail and has_pass:
            errors.append(f"RETRY_SELECTION_OVER_FAILURE: {logical}")

    # 7. A7.2: Mandatory required_counts matching every logical key and total count
    req_counts = data.get("required_counts")
    if not isinstance(req_counts, dict) or len(req_counts) == 0:
        errors.append("MISSING_REQUIRED_COUNTS")
    else:
        total_expected = 0
        for lkey_str, want_n in req_counts.items():
            if not isinstance(lkey_str, str) or not _is_int(want_n) or want_n <= 0:
                errors.append(f"INVALID_REQUIRED_COUNT[{lkey_str}]: {want_n!r}")
                continue
            total_expected += want_n
            got_n = logical_key5_counts.get(lkey_str, 0)
            if got_n != want_n:
                errors.append(f"DENOMINATOR_MISMATCH[{lkey_str}]: want={want_n} got={got_n}")
        extra_keys = sorted(set(logical_key5_counts.keys()) - set(req_counts.keys()))
        if extra_keys:
            errors.append(f"UNCOUNTED_EXTRA_OBSERVATIONS: {extra_keys}")
        if total_expected != len(seen_keys):
            errors.append(f"TOTAL_COUNT_MISMATCH: expected={total_expected} got={len(seen_keys)}")

    # Optional exact expected key set check (catches altered mutation/phase/case IDs)
    req_cases = data.get("required_cases") or data.get("expected_keys")
    if req_cases is not None:
        if not isinstance(req_cases, list) or len(req_cases) == 0:
            errors.append("INVALID_REQUIRED_CASES")
        else:
            exp_set = {tuple(x) for x in req_cases if isinstance(x, list)}
            if len(exp_set) != len(req_cases):
                errors.append("MALFORMED_OR_DUPLICATE_REQUIRED_CASES")
            if exp_set != seen_keys:
                missing_c = sorted(exp_set - seen_keys)
                extra_c = sorted(seen_keys - exp_set)
                errors.append(f"REQUIRED_CASES_MISMATCH: missing={missing_c} extra={extra_c}")

    # 8. A7.1: Independently derive obligation statuses from observations across both roots
    declared_statuses = data.get("obligation_statuses", {})
    if not isinstance(declared_statuses, dict):
        errors.append("MALFORMED_OBLIGATION_STATUSES")
        declared_statuses = {}

    derived_statuses: dict[str, str] = {}
    open_obs: list[str] = []
    for ob in REQUIRED_OBLIGATIONS:
        for r_id in sorted(valid_roots):
            if not obs_by_ob_root.get((ob, r_id)):
                errors.append(f"MISSING_ROOT_OBSERVATION: {ob} {r_id}")
        derived = _derive_worst_status(obs_by_ob.get(ob, []))
        derived_statuses[ob] = derived
        if ob in declared_statuses and declared_statuses[ob] != derived:
            errors.append(f"SUMMARY_CONFLICT: {ob} declared={declared_statuses[ob]} derived={derived}")
        if derived != "CLOSED":
            open_obs.append(f"{ob}={derived}")
    if open_obs:
        errors.append(f"OPEN_OBLIGATIONS: {', '.join(open_obs)}")

    verdict = "Scoped PASS" if not errors else "HOLD"
    return {
        "verdict": verdict,
        "errors": errors,
        "open_obligations": open_obs,
        "derived_obligation_statuses": derived_statuses,
        "unique_observation_count": len(seen_keys),
        "root_a_candidate_sha256": cand_a,
        "root_b_candidate_sha256": cand_b,
        "independent_reviewer": reviewer,
        "release_authorised": False,
        "policy_mode": "TEST_ONLY" if test_only_policy else "STANDARD",
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="HOVA A7 fail-closed decision adjudicator")
    ap.add_argument("input_json", help="Path to decision input JSON")
    ap.add_argument("--out", help="Optional path to write JSON verdict")
    ap.add_argument(
        "--test-only-policy",
        action="store_true",
        help="Run under test-only policy (never authorises release)",
    )
    args = ap.parse_args()

    p = Path(args.input_json)
    if not p.is_file():
        res = {"verdict": "HOLD", "errors": [f"MISSING_INPUT_FILE: {p}"], "release_authorised": False}
        print(json.dumps(res, indent=2))
        return 2
    try:
        data = json.loads(
            p.read_text(encoding="utf-8"),
            object_pairs_hook=_reject_duplicate_keys,
            parse_constant=_reject_nonfinite,
        )
    except (json.JSONDecodeError, ValueError, UnicodeDecodeError) as e:
        res = {"verdict": "HOLD", "errors": [f"MALFORMED_JSON: {e}"], "release_authorised": False}
        print(json.dumps(res, indent=2))
        return 2

    res = adjudicate(data, test_only_policy=args.test_only_policy)
    text = json.dumps(res, indent=2) + "\n"
    if args.out:
        out_p = Path(args.out)
        out_p.parent.mkdir(parents=True, exist_ok=True)
        out_p.write_text(text, encoding="utf-8")
    print(text, end="")
    return 0 if res["verdict"] == "Scoped PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
