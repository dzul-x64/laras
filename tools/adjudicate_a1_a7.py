#!/usr/bin/env python3
"""Fail-closed A7 decision adjudicator for LARAS R01 (repairs F03, A7.1, A7.2).

Enforces:
- Strict JSON parsing (rejects duplicate keys, non-finite numbers, bool-as-int,
  and unknown/extra keys at top level and inside observation records).
- Locked external policy required in STANDARD mode (--policy + --policy-sha256).
  Candidate-supplied required_counts, required_cases, expected_keys, reviewer,
  and obligation_statuses are never treated as authority in STANDARD mode.
- --test-only-policy is strictly synthetic (policy_mode="TEST_ONLY_SYNTHETIC",
  verdict="SYNTHETIC_PASS_NOT_AUTHORISED", release_authorised=False).
- 64-char lowercase hex SHA-256 validation for candidate digests (optional
  --artifact-root verification recomputes digest from disk).
- Complete 7-tuple observation identity:
  (obligation, root, phase, case, configuration, mutation, attempt).
- Strict negative control rules for REJECTED_AS_EXPECTED:
  rc must be int (not bool) in 1..125 (rejects rc=127, rc=0, negative rc),
  reason must be a specific semantic rejection (rejects MISSING_CARGO/MISSING_*),
  mutation must be non-"none", effect (if present/required) must be "NO_COMMIT".
- Rejects root reuse, one-sided failures, summary override, retry laundering,
  and missing/removed theorem dependencies.
"""
from __future__ import annotations

import argparse
import hashlib
import hmac
import json
import re
import sys
from pathlib import Path

REQUIRED_OBLIGATIONS = ["A1", "A2", "A3", "A4", "A5", "A6", "A7"]
PASSING_OBS_STATUSES = {"PASS", "REJECTED_AS_EXPECTED"}
BLOCKING_OBS_STATUSES = {"FAIL", "BLOCKED", "UNPROVEN", "PENDING"}
VALID_OBS_STATUSES = PASSING_OBS_STATUSES | BLOCKING_OBS_STATUSES
SEVERITY_ORDER = {"FAIL": 4, "BLOCKED": 3, "UNPROVEN": 2, "PENDING": 1}
KEY_FIELDS = ("obligation", "root", "phase", "case", "configuration", "mutation", "attempt")
HEX64_RE = re.compile(r"^[0-9a-f]{64}$")

ALLOWED_TOP_KEYS = {
    "root_a_id",
    "root_b_id",
    "root_a_candidate_sha256",
    "root_b_candidate_sha256",
    "root_a_elf_digests",
    "root_b_elf_digests",
    "independent_reviewer",
    "author",
    "required_capabilities",
    "observed_capabilities",
    "theorem_dependencies",
    "required_theorem_dependencies",
    "obligation_statuses",
    "observations",
    "required_counts",
    "required_cases",
    "expected_keys",
}
ALLOWED_OBS_KEYS = {
    "obligation",
    "root",
    "phase",
    "case",
    "configuration",
    "mutation",
    "attempt",
    "status",
    "rc",
    "reason",
    "effect",
    "raw_sha256",
    "consumer",
    "observable",
}
INFRA_REASON_PREFIXES = ("MISSING_", "TOOL_ERROR", "INFRA_", "TIMEOUT", "EXEC_ERROR", "ENOENT")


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


def _is_hex64(v: object) -> bool:
    return isinstance(v, str) and bool(HEX64_RE.match(v))


def _sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def _derive_worst_status(statuses: list[str]) -> str:
    if not statuses:
        return "MISSING"
    bad = [s for s in statuses if s in BLOCKING_OBS_STATUSES]
    if bad:
        return max(bad, key=lambda s: SEVERITY_ORDER[s])
    if all(s in PASSING_OBS_STATUSES for s in statuses):
        return "CLOSED"
    return "UNKNOWN"


def _load_locked_policy(policy_path: Path, expected_sha: str) -> tuple[dict | None, str | None]:
    if not policy_path.is_file():
        return None, f"MISSING_LOCKED_POLICY: {policy_path}"
    if not _is_hex64(expected_sha):
        return None, f"INVALID_POLICY_SHA256_PIN: {expected_sha!r}"
    actual_sha = _sha256_file(policy_path)
    if actual_sha != expected_sha:
        return None, f"POLICY_SHA256_MISMATCH: expected={expected_sha} actual={actual_sha}"
    try:
        pol = json.loads(
            policy_path.read_text(encoding="utf-8"),
            object_pairs_hook=_reject_duplicate_keys,
            parse_constant=_reject_nonfinite,
        )
    except Exception as exc:
        return None, f"MALFORMED_LOCKED_POLICY: {exc}"
    if not isinstance(pol, dict):
        return None, "MALFORMED_LOCKED_POLICY: root must be object"
    return pol, None


def _canonical_decision_bytes(dec: dict) -> bytes:
    fields = {
        k: dec.get(k)
        for k in (
            "issuer",
            "audience",
            "run_id",
            "nonce",
            "purpose",
            "candidate_sha256",
            "policy_sha256",
        )
    }
    return json.dumps(fields, sort_keys=True, separators=(",", ":")).encode("utf-8")


def _load_consumed_nonces(path: Path | None) -> tuple[set[str], str | None]:
    if path is None or not path.exists():
        return set(), None
    try:
        raw = path.read_text(encoding="utf-8")
        obj = json.loads(raw, object_pairs_hook=_reject_duplicate_keys, parse_constant=_reject_nonfinite)
    except Exception as exc:
        return set(), f"REPLAY: malformed consumed nonces file: {exc}"
    if isinstance(obj, list) and all(isinstance(x, str) for x in obj):
        return set(obj), None
    return set(), "REPLAY: consumed nonces file must be a JSON list of strings"


def _verify_operator_decision(
    dec_path: Path,
    key_path: Path | None,
    locked_policy: dict | None,
    expected_cand: str,
    expected_pol_sha: str | None,
    expected_audience: str | None,
    consumed_nonces_path: Path | None,
) -> tuple[dict | None, str | None]:
    if not dec_path.is_file():
        return None, f"UNTRUSTED_DECISION: missing operator decision file {dec_path}"
    if key_path is None or not key_path.is_file():
        return None, "UNTRUSTED_DECISION: missing operator HMAC key file"
    try:
        dec = json.loads(
            dec_path.read_text(encoding="utf-8"),
            object_pairs_hook=_reject_duplicate_keys,
            parse_constant=_reject_nonfinite,
        )
    except Exception as exc:
        return None, f"UNTRUSTED_DECISION: malformed operator decision: {exc}"
    if not isinstance(dec, dict):
        return None, "UNTRUSTED_DECISION: operator decision root must be object"

    for req_k in ("issuer", "audience", "run_id", "nonce", "purpose", "candidate_sha256", "policy_sha256", "hmac_sha256"):
        if not isinstance(dec.get(req_k), str) or not dec.get(req_k).strip():
            return None, f"UNTRUSTED_DECISION: missing operator decision field {req_k}"

    if not _is_hex64(dec["hmac_sha256"]):
        return None, "UNTRUSTED_DECISION: invalid hmac_sha256 format"

    key_bytes = key_path.read_bytes().strip()
    if len(key_bytes) < 16:
        return None, "UNTRUSTED_DECISION: operator key too short"

    expected_mac = hmac.new(key_bytes, _canonical_decision_bytes(dec), hashlib.sha256).hexdigest()
    if not hmac.compare_digest(expected_mac, dec["hmac_sha256"]):
        return None, "UNTRUSTED_DECISION: invalid operator decision MAC"

    if dec["purpose"] != "production":
        return None, f"POLICY: invalid operator decision purpose {dec['purpose']!r}"

    trusted_issuers = (locked_policy or {}).get("trusted_issuers")
    if not isinstance(trusted_issuers, list) or not trusted_issuers or dec["issuer"] not in trusted_issuers:
        return None, f"UNTRUSTED_DECISION: issuer {dec['issuer']!r} not in operator trusted_issuers"

    req_aud = expected_audience or (locked_policy or {}).get("audience")
    if not isinstance(req_aud, str) or not req_aud.strip():
        return None, "AUDIENCE: missing expected audience"
    if dec["audience"] != req_aud:
        return None, f"AUDIENCE: expected={req_aud!r} got={dec['audience']!r}"

    if dec["candidate_sha256"] != expected_cand:
        return None, "UNTRUSTED_DECISION: operator decision candidate_sha256 mismatch"
    if expected_pol_sha is not None and dec["policy_sha256"] != expected_pol_sha:
        return None, "POLICY: operator decision policy_sha256 mismatch"

    consumed, nonce_err = _load_consumed_nonces(consumed_nonces_path)
    if nonce_err:
        return None, nonce_err
    replay_token = f"{dec['run_id']}:{dec['nonce']}"
    if dec["nonce"] in consumed or replay_token in consumed or dec["run_id"] in consumed:
        return None, f"REPLAY: decision nonce/run_id already consumed ({replay_token})"

    return dec, None


def adjudicate(
    data: dict,
    test_only_policy: bool = False,
    locked_policy: dict | None = None,
    policy_error: str | None = None,
    policy_sha256: str | None = None,
    operator_decision: dict | None = None,
    operator_decision_error: str | None = None,
    obsolete_trust_root_supplied: bool = False,
) -> dict:
    errors: list[str] = []
    authority_errors: list[str] = []
    policy_mode = "TEST_ONLY_SYNTHETIC" if test_only_policy else "STANDARD"
    independence_status = "SYNTHETIC_ONLY" if test_only_policy else "BLOCKED"

    if not isinstance(data, dict):
        return {
            "verdict": "HOLD",
            "errors": ["MALFORMED_INPUT: root must be JSON object"],
            "release_authorised": False,
            "policy_mode": policy_mode,
            "independence_status": independence_status,
            "local_analysis_status": "LOCAL_FAIL",
        }

    # 0. Reject unknown top-level keys
    extra_top = sorted(set(data.keys()) - ALLOWED_TOP_KEYS)
    if extra_top:
        errors.append(f"UNKNOWN_TOP_KEYS: {extra_top}")

    # 0b. In STANDARD mode, enforce strict policy domain separation & operator-authenticated decision
    if not test_only_policy:
        if obsolete_trust_root_supplied:
            authority_errors.append(
                "OBSOLETE_TRUST_ROOT_FILE_IGNORED: --trust-root-file cannot grant external authority"
            )
            authority_errors.append(
                "UNTRUSTED_DECISION: self-asserted trust root attestation rejected"
            )
        if policy_error:
            errors.append(policy_error)
        elif locked_policy is None:
            errors.append("MISSING_OR_INVALID_LOCKED_POLICY: STANDARD mode requires --policy and --policy-sha256")
        else:
            pol_schema = locked_policy.get("schema")
            pol_purpose = locked_policy.get("purpose")
            if pol_schema == "laras.policy.test.1" or pol_purpose != "production":
                errors.append(
                    f"POLICY: TEST_POLICY_ON_PRODUCTION_ROUTE: schema={pol_schema!r} purpose={pol_purpose!r}"
                )
        if operator_decision_error:
            authority_errors.append(operator_decision_error)
        elif operator_decision is None:
            authority_errors.append(
                "UNTRUSTED_DECISION: no operator-authenticated decision envelope supplied"
            )
        elif not obsolete_trust_root_supplied:
            independence_status = "EXTERNALLY_ATTESTED"

    # 1. Candidate & dual-root identity match (strict 64-hex SHA-256)
    cand_a = data.get("root_a_candidate_sha256", "")
    cand_b = data.get("root_b_candidate_sha256", "")
    if not cand_a or not cand_b:
        errors.append("MISSING_CANDIDATE_DIGEST")
    elif not _is_hex64(cand_a) or not _is_hex64(cand_b):
        errors.append(f"INVALID_CANDIDATE_DIGEST_FORMAT: A={cand_a!r} B={cand_b!r}")
    elif cand_a != cand_b:
        errors.append(f"CANDIDATE_DIGEST_MISMATCH: A={cand_a} B={cand_b}")

    if locked_policy is not None and "candidate_sha256" in locked_policy:
        if cand_a != locked_policy["candidate_sha256"] or cand_b != locked_policy["candidate_sha256"]:
            errors.append("LOCKED_POLICY_CANDIDATE_MISMATCH")

    root_a = data.get("root_a_id", "")
    root_b = data.get("root_b_id", "")
    if not isinstance(root_a, str) or not isinstance(root_b, str) or not root_a or not root_b or root_a == root_b:
        errors.append("REUSED_OR_MISSING_ROOT_ID")
    valid_roots = {r for r in (root_a, root_b) if isinstance(r, str) and r}

    if locked_policy is not None and "roots" in locked_policy:
        pol_roots = set(locked_policy["roots"])
        if valid_roots != pol_roots:
            errors.append(f"LOCKED_POLICY_ROOTS_MISMATCH: expected={sorted(pol_roots)} got={sorted(valid_roots)}")

    reviewer = data.get("independent_reviewer", "")
    author = data.get("author", "")
    if not isinstance(reviewer, str) or not reviewer or (isinstance(author, str) and reviewer.lower() == author.lower()):
        errors.append("MISSING_INDEPENDENT_REVIEWER")

    # 2. Theorem dependencies must be present, non-empty, and complete
    thm_deps = data.get("theorem_dependencies", [])
    if not isinstance(thm_deps, list) or len(thm_deps) == 0 or not all(isinstance(t, str) and t.strip() for t in thm_deps):
        errors.append("MISSING_THEOREM_DEPENDENCIES")
        thm_deps = []
    req_thm = (locked_policy or {}).get("required_theorem_dependencies")
    if req_thm is None:
        req_thm = data.get("required_theorem_dependencies")
    if isinstance(req_thm, list) and len(req_thm) > 0:
        missing_thm = sorted(set(req_thm) - set(thm_deps))
        if missing_thm:
            errors.append(f"MISSING_REQUIRED_THEOREM_DEPENDENCIES: {missing_thm}")

    # 3. Capability match
    req_caps = (locked_policy or {}).get("required_capabilities", data.get("required_capabilities", []))
    obs_caps = data.get("observed_capabilities", [])
    if isinstance(req_caps, list) and isinstance(obs_caps, list):
        missing_caps = sorted(set(req_caps) - set(obs_caps))
        if missing_caps:
            errors.append(f"MISSING_CAPABILITIES: {missing_caps}")

    # 4. Deterministic ELF digest match across Root A and Root B (strict 64-hex SHA-256 values)
    elf_a = data.get("root_a_elf_digests", {})
    elf_b = data.get("root_b_elf_digests", {})
    if not isinstance(elf_a, dict) or not isinstance(elf_b, dict) or not elf_a or elf_a != elf_b:
        errors.append("ELF_DIGEST_MISMATCH_BETWEEN_ROOTS")
    else:
        for k, v in sorted(elf_a.items()):
            if not _is_hex64(v):
                errors.append(f"INVALID_ELF_DIGEST[{k}]: {v!r} (expected 64-hex lowercase SHA-256)")

    # 5. Validate observations strictly
    observations = data.get("observations")
    if not isinstance(observations, list) or len(observations) == 0:
        errors.append("MISSING_OBSERVATIONS")
        observations = []

    seen_keys: set[tuple[str, ...]] = set()
    logical_attempts: dict[tuple[str, ...], list[str]] = {}
    obs_by_ob: dict[str, list[str]] = {}
    obs_by_ob_root: dict[tuple[str, str], list[str]] = {}
    obs_by_key7: dict[tuple[str, ...], dict] = {}

    for idx, obs in enumerate(observations):
        if not isinstance(obs, dict):
            errors.append(f"MALFORMED_OBSERVATION[{idx}]")
            continue

        extra_obs = sorted(set(obs.keys()) - ALLOWED_OBS_KEYS)
        if extra_obs:
            errors.append(f"UNKNOWN_OBS_KEYS[{idx}]: {extra_obs}")

        key_vals: list[str] = []
        missing_kf = []
        for kf in KEY_FIELDS:
            v = obs.get(kf)
            if kf == "attempt" and _is_int(v) and v >= 1:
                key_vals.append(str(v))
            elif not isinstance(v, str) or not v.strip():
                missing_kf.append(kf)
                key_vals.append("")
            else:
                key_vals.append(v)
        if missing_kf:
            errors.append(f"MISSING_KEY_FIELDS[{idx}]: {missing_kf}")
            continue

        key7 = tuple(key_vals)
        if key7 in seen_keys:
            errors.append(f"DUPLICATE_OBSERVATION_KEY: {key7}")
            continue
        seen_keys.add(key7)
        obs_by_key7[key7] = obs

        ob, rt, ph, case_id, cfg, mut, att = key7
        logical6 = (ob, rt, ph, case_id, cfg, mut)
        logical_attempts.setdefault(logical6, []).append(att)

        status = obs.get("status")
        if status not in VALID_OBS_STATUSES:
            errors.append(f"INVALID_OBSERVATION_STATUS[{idx}]: {ob} {status!r}")
            continue

        rc = obs.get("rc")
        if rc is not None and not _is_int(rc):
            errors.append(f"INVALID_RC_TYPE[{idx}]: {rc!r} (must be int, not bool)")
            continue

        reason = obs.get("reason", "")
        if not isinstance(reason, str):
            errors.append(f"INVALID_REASON_TYPE[{idx}]")
            continue

        effect = obs.get("effect")
        if status == "PASS":
            if rc is not None and rc != 0:
                errors.append(f"PASS_WITH_NONZERO_RC[{idx}]: {ob} rc={rc}")
            if mut != "none":
                errors.append(f"PASS_WITH_MUTATION[{idx}]: {ob} mutation={mut!r}")
        elif status == "REJECTED_AS_EXPECTED":
            # F03: strictly forbid rc=127, rc=0, negative rc, and infra/missing reasons
            if rc is None or not (1 <= rc <= 125):
                errors.append(f"INVALID_REJECTION_RC[{idx}]: {ob} rc={rc!r} (must be int in 1..125)")
            if not reason.strip() or any(reason.upper().startswith(p) for p in INFRA_REASON_PREFIXES):
                errors.append(f"INFRA_OR_MISSING_REJECTION_REASON[{idx}]: {ob} reason={reason!r}")
            if mut == "none":
                errors.append(f"REJECTION_WITHOUT_MUTATION[{idx}]: {ob}")
            if effect is not None and effect != "NO_COMMIT":
                errors.append(f"REJECTION_WITH_FORBIDDEN_EFFECT[{idx}]: {ob} effect={effect!r}")
        else:
            errors.append(f"OBSERVATION_NOT_PASSING[{idx}]: {ob} {status}")

        obs_by_ob.setdefault(ob, []).append(status)
        obs_by_ob_root.setdefault((ob, rt), []).append(status)

    # 6. Retry laundering detection
    for lkey6, atts in logical_attempts.items():
        if len(atts) > 1:
            errors.append(f"MULTIPLE_ATTEMPTS_FOR_LOGICAL_CASE: {lkey6} attempts={atts}")

    # 7. Exact key/count reconciliation (locked policy wins in STANDARD mode)
    if locked_policy is not None:
        exp_keys_raw = locked_policy.get("expected_keys", [])
        if not isinstance(exp_keys_raw, list) or not exp_keys_raw:
            errors.append("LOCKED_POLICY_MISSING_EXPECTED_KEYS")
        else:
            exp_set = {tuple(x) for x in exp_keys_raw if isinstance(x, list)}
            if len(exp_set) != len(exp_keys_raw):
                errors.append("LOCKED_POLICY_DUPLICATE_EXPECTED_KEYS")
            if exp_set != seen_keys:
                errors.append(f"POLICY_KEYS_MISMATCH: missing={sorted(exp_set - seen_keys)} extra={sorted(seen_keys - exp_set)}")
            # Require expected_outcomes to be present and cover every expected key
            exp_map = locked_policy.get("expected_outcomes")
            if not isinstance(exp_map, dict) or not exp_map:
                errors.append("MISSING_EXPECTED_OUTCOMES: locked policy must declare expected_outcomes for all keys")
            else:
                exp_key_strs = {"|".join(str(p) for p in k) for k in exp_set}
                missing_outcomes = sorted(exp_key_strs - set(exp_map.keys()))
                if missing_outcomes:
                    errors.append(f"INCOMPLETE_EXPECTED_OUTCOMES: missing {len(missing_outcomes)} key(s)")
                for k7_str, spec in exp_map.items():
                    k7 = tuple(k7_str.split("|"))
                    if k7 in obs_by_key7 and isinstance(spec, dict):
                        o = obs_by_key7[k7]
                        for field in ("status", "rc", "reason", "effect"):
                            if field in spec and o.get(field) != spec[field]:
                                errors.append(f"POLICY_OUTCOME_MISMATCH[{k7_str}.{field}]: want={spec[field]!r} got={o.get(field)!r}")
    else:
        # Even in TEST_ONLY_SYNTHETIC mode, require mandatory required_counts AND exact 7-tuple required_cases
        req_counts = data.get("required_counts")
        if not isinstance(req_counts, dict) or len(req_counts) == 0:
            errors.append("MISSING_OR_EMPTY_REQUIRED_COUNTS")
        else:
            # Reconcile total count and logical 6-tuple (including mutation!) counts
            logical6_counts: dict[str, int] = {}
            for key7 in seen_keys:
                l6 = "|".join(key7[:6])
                logical6_counts[l6] = logical6_counts.get(l6, 0) + 1
            total_expected = 0
            for lkey_str, want_n in req_counts.items():
                if not _is_int(want_n) or want_n <= 0:
                    errors.append(f"INVALID_REQUIRED_COUNT[{lkey_str}]: {want_n!r}")
                    continue
                total_expected += want_n
                got_n = logical6_counts.get(lkey_str, 0)
                if got_n != want_n:
                    # Fallback compatibility for 5-tuple legacy keys in synthetic mode only
                    l5_got = sum(1 for k7 in seen_keys if "|".join(k7[:5]) == lkey_str)
                    if l5_got != want_n:
                        errors.append(f"DENOMINATOR_MISMATCH[{lkey_str}]: want={want_n} got={got_n}")
            if total_expected != len(seen_keys):
                errors.append(f"TOTAL_COUNT_MISMATCH: expected={total_expected} got={len(seen_keys)}")

        req_cases = data.get("required_cases") if "required_cases" in data else data.get("expected_keys")
        if req_cases is None:
            errors.append("MISSING_REQUIRED_CASES_7TUPLE")
        elif not isinstance(req_cases, list) or len(req_cases) == 0:
            errors.append("INVALID_REQUIRED_CASES")
        else:
            exp_set = {tuple(str(z) for z in x) for x in req_cases if isinstance(x, list) and len(x) == 7}
            if len(exp_set) != len(req_cases):
                errors.append("MALFORMED_OR_DUPLICATE_REQUIRED_CASES")
            if exp_set != seen_keys:
                errors.append(
                    f"REQUIRED_CASES_MISMATCH: missing={sorted(exp_set - seen_keys)} extra={sorted(seen_keys - exp_set)}"
                )

    # 8. Independently derive obligation statuses across both roots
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

    local_analysis_status = "LOCAL_PASS_PENDING_INDEPENDENCE" if not errors else "LOCAL_FAIL"
    all_errors = errors + authority_errors

    if all_errors:
        verdict = "HOLD"
    elif test_only_policy:
        verdict = "SYNTHETIC_PASS_NOT_AUTHORISED"
    else:
        verdict = "Scoped PASS"

    return {
        "verdict": verdict,
        "errors": all_errors,
        "local_analysis_status": local_analysis_status,
        "open_obligations": open_obs,
        "derived_obligation_statuses": derived_statuses,
        "unique_observation_count": len(seen_keys),
        "root_a_candidate_sha256": cand_a,
        "root_b_candidate_sha256": cand_b,
        "independent_reviewer": reviewer,
        "release_authorised": False,
        "policy_mode": policy_mode,
        "independence_status": independence_status,
    }


def main() -> int:
    ap = argparse.ArgumentParser(description="LARAS A7 fail-closed decision adjudicator (E0/F03 hardened)")
    ap.add_argument("input_json", help="Path to decision input JSON")
    ap.add_argument("--out", help="Optional path to write JSON verdict")
    ap.add_argument("--policy", type=Path, help="Locked external policy JSON (required in STANDARD mode)")
    ap.add_argument("--policy-sha256", type=str, help="Pinned SHA-256 of locked external policy")
    ap.add_argument(
        "--trust-root-file",
        type=Path,
        help="OBSOLETE (rejected): self-asserted trust root files can never grant authority",
    )
    ap.add_argument("--operator-decision", type=Path, help="Operator-authenticated decision envelope JSON")
    ap.add_argument("--operator-hmac-key-file", type=Path, help="External operator HMAC-SHA256 verification key file")
    ap.add_argument("--expected-audience", type=str, help="Expected audience for operator decision verification")
    ap.add_argument("--consumed-nonces-file", type=Path, help="JSON list of consumed nonces/run_ids for anti-replay")
    ap.add_argument(
        "--test-only-policy",
        action="store_true",
        help="Run under synthetic test-only policy (never emits Scoped PASS or authorises release)",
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

    locked_policy = None
    policy_error = None
    op_dec = None
    op_dec_err = None
    obsolete_tr = bool(args.trust_root_file)
    if not args.test_only_policy:
        if args.policy and args.policy_sha256:
            locked_policy, policy_error = _load_locked_policy(args.policy, args.policy_sha256)
        else:
            policy_error = "MISSING_OR_INVALID_LOCKED_POLICY: STANDARD mode requires --policy and --policy-sha256"
        if args.operator_decision:
            op_dec, op_dec_err = _verify_operator_decision(
                args.operator_decision,
                args.operator_hmac_key_file,
                locked_policy,
                str(data.get("root_a_candidate_sha256", "")),
                args.policy_sha256,
                args.expected_audience,
                args.consumed_nonces_file,
            )

    res = adjudicate(
        data,
        test_only_policy=args.test_only_policy,
        locked_policy=locked_policy,
        policy_error=policy_error,
        policy_sha256=args.policy_sha256,
        operator_decision=op_dec,
        operator_decision_error=op_dec_err,
        obsolete_trust_root_supplied=obsolete_tr,
    )
    text = json.dumps(res, indent=2) + "\n"
    if args.out:
        out_p = Path(args.out)
        out_p.parent.mkdir(parents=True, exist_ok=True)
        out_p.write_text(text, encoding="utf-8")
    print(text, end="")
    return 0 if res["verdict"] in {"Scoped PASS", "SYNTHETIC_PASS_NOT_AUTHORISED"} else 1


if __name__ == "__main__":
    sys.exit(main())
