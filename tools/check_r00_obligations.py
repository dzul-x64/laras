#!/usr/bin/env python3
"""Validate R00 obligations.json against frozen R00-R12/contract/requirements.json.

Rejects:
- Missing required IDs (must cover all 143 IDs from requirements.json)
- Extra / orphan IDs not present in requirements.json
- Missing mandatory fields on any obligation record
- Weakened capability / namesake substitution (requirement or source mismatch
  against the frozen requirements.json entry)
- Unauthorised status promotion (status must be in allowed enum)
"""
from __future__ import annotations

import hashlib
import json
import sys
from pathlib import Path

REQUIRED_FIELDS = (
    "id",
    "parent_id",
    "source",
    "primary_phase",
    "requirement",
    "claim_class",
    "production_consumer",
    "profile",
    "failure_modes",
    "expected_positive",
    "expected_negative",
    "independent_oracle",
    "dependencies",
    "reopening_triggers",
    "status",
)
VALID_CLAIM_CLASSES = {"inherited_claim", "design_target", "measurement"}
VALID_STATUSES = {"UNPROVEN", "PENDING", "BLOCKED", "FAIL", "CLOSED", "PASS", "REJECTED_AS_EXPECTED"}


def validate(obligations_path: Path, requirements_path: Path) -> tuple[bool, list[str]]:
    errors: list[str] = []
    req_raw = requirements_path.read_bytes()
    req_index = json.loads(req_raw.decode("utf-8"))
    if not isinstance(req_index, dict) or len(req_index) != 143:
        errors.append(f"INVALID_REQUIREMENTS_INDEX: expected 143 entries, got {len(req_index) if isinstance(req_index, dict) else type(req_index).__name__}")
        return False, errors

    ob_data = json.loads(obligations_path.read_text(encoding="utf-8"))
    if not isinstance(ob_data, dict):
        errors.append("MALFORMED_OBLIGATIONS: root must be a JSON object")
        return False, errors

    exp_digest = hashlib.sha256(req_raw).hexdigest()
    got_digest = ob_data.get("requirements_index_sha256", "")
    if got_digest != exp_digest:
        errors.append(f"INDEX_DIGEST_MISMATCH: expected={exp_digest} got={got_digest}")

    items = ob_data.get("obligations")
    if not isinstance(items, list):
        errors.append("MALFORMED_OBLIGATIONS: 'obligations' must be a list")
        return False, errors

    seen: dict[str, dict] = {}
    for idx, item in enumerate(items):
        if not isinstance(item, dict):
            errors.append(f"MALFORMED_ITEM[{idx}]")
            continue
        oid = item.get("id")
        if not isinstance(oid, str) or not oid:
            errors.append(f"MISSING_ID[{idx}]")
            continue
        if oid in seen:
            errors.append(f"DUPLICATE_ID: {oid}")
            continue
        seen[oid] = item

        missing = [f for f in REQUIRED_FIELDS if f not in item]
        if missing:
            errors.append(f"MISSING_FIELDS[{oid}]: {missing}")

        if item.get("claim_class") not in VALID_CLAIM_CLASSES:
            errors.append(f"INVALID_CLAIM_CLASS[{oid}]: {item.get('claim_class')}")
        if item.get("status") not in VALID_STATUSES:
            errors.append(f"INVALID_STATUS[{oid}]: {item.get('status')}")

        if oid in req_index:
            ref = req_index[oid]
            if item.get("source") != ref.get("source"):
                errors.append(f"SOURCE_SUBSTITUTION[{oid}]: expected={ref.get('source')!r} got={item.get('source')!r}")
            if item.get("requirement") != ref.get("requirement"):
                errors.append(f"REQUIREMENT_SUBSTITUTION[{oid}]: expected={ref.get('requirement')!r} got={item.get('requirement')!r}")
            if item.get("primary_phase") != ref.get("primary"):
                errors.append(f"PHASE_SUBSTITUTION[{oid}]: expected={ref.get('primary')!r} got={item.get('primary_phase')!r}")
            if not item.get("production_consumer") or not item.get("independent_oracle"):
                errors.append(f"EMPTY_ORACLE_OR_CONSUMER[{oid}]")
            if not isinstance(item.get("failure_modes"), list) or not item.get("failure_modes"):
                errors.append(f"EMPTY_FAILURE_MODES[{oid}]")

    missing_ids = sorted(set(req_index.keys()) - set(seen.keys()))
    extra_ids = sorted(set(seen.keys()) - set(req_index.keys()))
    if missing_ids:
        errors.append(f"MISSING_REQUIRED_IDS: {missing_ids}")
    if extra_ids:
        errors.append(f"ORPHAN_EXTRA_IDS: {extra_ids}")

    return len(errors) == 0, errors


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: check_r00_obligations.py <obligations.json> <requirements.json>", file=sys.stderr)
        return 2
    ok, errs = validate(Path(sys.argv[1]), Path(sys.argv[2]))
    if not ok:
        print(json.dumps({"status": "FAIL", "errors": errs}, indent=2))
        return 1
    print(json.dumps({"status": "PASS", "checked_ids": 143, "errors": []}, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
