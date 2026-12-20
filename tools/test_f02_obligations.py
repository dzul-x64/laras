#!/usr/bin/env python3
"""Adversarial regression suite for F02 (R00 semantic obligations validator)."""
from __future__ import annotations

import copy
import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_r00_obligations as chk


def main() -> int:
    repo = Path(__file__).resolve().parents[1]
    ob_path = repo / "evidence/r00_r12_v3/obligations_initial.json"
    req_path = repo / "R00-R12/contract/requirements.json"
    faults_path = repo / "R00-R12_repair/contract/faults.json"
    findings_path = repo / "R00-R12_e91381a/findings.json"

    base = json.loads(ob_path.read_text(encoding="utf-8"))
    passed = 0
    failed = 0

    def check_case(name: str, obj: dict, expect_ok: bool, expect_substr: str = "") -> None:
        nonlocal passed, failed
        with tempfile.NamedTemporaryFile("w", suffix=".json", delete=False, encoding="utf-8") as tf:
            json.dump(obj, tf)
            p = Path(tf.name)
        try:
            ok, errs, _ = chk.validate(p, req_path, faults_path, findings_path, repo)
            if ok != expect_ok:
                print(f"FAIL [{name}]: expect_ok={expect_ok} got={ok} errs={errs[:3]}")
                failed += 1
            elif not expect_ok and expect_substr and not any(expect_substr in e for e in errs):
                print(f"FAIL [{name}]: missing {expect_substr!r} in {errs[:3]}")
                failed += 1
            else:
                passed += 1
        finally:
            p.unlink(missing_ok=True)

    # 1. Positive control: intact 150-anchor ledger
    check_case("intact_positive", base, True)

    # 2. All 300 single-field blankings (expected_positive & expected_negative for all 150 anchors)
    blank_count = 0
    for idx, item in enumerate(base["obligations"]):
        for field in ("expected_positive", "expected_negative"):
            mut = copy.deepcopy(base)
            mut["obligations"][idx][field] = ""
            check_case(f"blank_{item['id']}_{field}", mut, False, "EMPTY_OR_PLACEHOLDER")
            blank_count += 1

    # 3. Bulk empty expectations (exact 0608332 probe)
    mut = copy.deepcopy(base)
    for item in mut["obligations"]:
        item["expected_positive"] = ""
        item["expected_negative"] = ""
    check_case("bulk_empty_expectations", mut, False, "EMPTY_OR_PLACEHOLDER")

    # 4. Tautology / generic boilerplate
    mut = copy.deepcopy(base)
    mut["obligations"][0]["expected_positive"] = "Verified positive control satisfying 1.1"
    check_case("generic_tautology", mut, False, "TAUTOLOGY_OR_GENERIC")

    # 5. Duplicate ID with unchanged total row count
    mut = copy.deepcopy(base)
    mut["obligations"][-1] = copy.deepcopy(mut["obligations"][0])
    check_case("duplicate_same_count", mut, False, "DUPLICATE_ID")

    # 6. Weakened same-name clause (drops anchor ID from expected_negative)
    mut = copy.deepcopy(base)
    mut["obligations"][0]["expected_negative"] = "Some unrelated check that exits nonzero eventually"
    check_case("weakened_clause", mut, False, "WEAKENED_EXPECTED_NEGATIVE")

    # 7. Self-referential / manifest consumer
    mut = copy.deepcopy(base)
    mut["obligations"][0]["consumer_path"] = "evidence/r00_r12/obligations.json"
    check_case("self_consumer", mut, False, "FORBIDDEN_SELF_OR_MANIFEST_CONSUMER")

    mut = copy.deepcopy(base)
    mut["obligations"][0]["consumer_path"] = "compiler/Cargo.toml"
    check_case("manifest_consumer", mut, False, "FORBIDDEN_SELF_OR_MANIFEST_CONSUMER")

    # 8. Fake / nonexistent consumer marked ACTIVE
    mut = copy.deepcopy(base)
    mut["obligations"][0]["consumer_path"] = "compiler/does_not_exist.rs"
    mut["obligations"][0]["consumer_status"] = "ACTIVE"
    check_case("fake_active_consumer", mut, False, "MISSING_CONSUMER_FILE")

    # 9. Missing dependency
    mut = copy.deepcopy(base)
    mut["obligations"][1]["dependencies"] = ["NONEXISTENT_DEP"]
    check_case("missing_dependency", mut, False, "MISSING_DEPENDENCY")

    # 10. Dependency cycle
    mut = copy.deepcopy(base)
    a_id = mut["obligations"][0]["id"]
    b_id = mut["obligations"][1]["id"]
    mut["obligations"][0]["dependencies"] = [b_id]
    mut["obligations"][1]["dependencies"] = [a_id]
    check_case("dependency_cycle", mut, False, "DEPENDENCY_CYCLE")

    # 11. Deleted anchor (R12)
    mut = copy.deepcopy(base)
    mut["obligations"] = [x for x in mut["obligations"] if x["id"] != "R12"]
    check_case("deleted_R12", mut, False, "MISSING_REQUIRED_IDS")

    # 12. Pending consumer illegally marked CLOSED
    mut = copy.deepcopy(base)
    for x in mut["obligations"]:
        if x["consumer_status"] == "PENDING_IMPLEMENTATION":
            x["status"] = "CLOSED"
            break
    check_case("closed_pending_consumer", mut, False, "CLOSED_PENDING_CONSUMER")

    # 13. G05: Fake consumer symbol on ACTIVE row MUST FAIL
    mut = copy.deepcopy(base)
    for x in mut["obligations"]:
        if x["consumer_status"] == "ACTIVE":
            x["consumer_symbol"] = "definitely_not_a_real_hova_consumer"
            break
    check_case("g05_fake_consumer_symbol", mut, False, "UNRESOLVED_CONSUMER_SYMBOL")

    # 14. G05: Old 150-row ledger rejected when 158-anchor findings.json is enforced
    old_150 = repo / "evidence/r00_r12_v2/obligations_initial.json"
    if old_150.is_file():
        old_obj = json.loads(old_150.read_text(encoding="utf-8"))
        check_case("g05_reject_150_row_ledger", old_obj, False, "MISSING_REQUIRED_IDS")

    # 15. Restored intact ledger
    check_case("restored_positive", base, True)

    total = passed + failed
    print(f"F02_OBLIGATIONS_TEST: passed={passed} failed={failed} total={total} (single_blankings={blank_count})")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
