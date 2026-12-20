#!/usr/bin/env python3
"""Validate R00 obligations ledger against frozen requirements.json and faults.json.

Repairs F02:
- Requires all 143 IDs from requirements.json + optional/default 7 F01-F07 IDs
  from faults.json (150 anchors minimum).
- Strict duplicate JSON key detection.
- Rejects duplicate IDs even when total row count is unchanged.
- Rejects empty, whitespace-only, placeholder, boilerplate, or tautological
  strings in semantic fields (invariant, expected_positive, expected_negative,
  forbidden_effects, oracle_provenance, consumer_path, consumer_symbol,
  proof_method, concrete_denominator, independent_oracle).
- Rejects self-referential / non-executable consumers (obligations.json,
  REPORT.md, Cargo.toml) for executable behavior claims.
- Rejects non-existent consumer_path unless consumer_status == PENDING_IMPLEMENTATION
  and status != CLOSED / PASS.
- Rejects missing or cyclic dependencies.
- Rejects weakened same-name clauses (source, requirement, or phase mismatch,
  or expected_positive/expected_negative missing the anchor ID).
"""
from __future__ import annotations

import argparse
import ast
import hashlib
import json
import re
import sys
from pathlib import Path

REQUIRED_FIELDS = (
    "id",
    "anchor",
    "parent_id",
    "source",
    "primary_phase",
    "requirement",
    "invariant",
    "claim_class",
    "production_consumer",
    "consumer_path",
    "consumer_symbol",
    "consumer_status",
    "typed_inputs",
    "oracle_provenance",
    "profile",
    "failure_modes",
    "expected_positive",
    "expected_negative",
    "forbidden_effects",
    "commands",
    "concrete_denominator",
    "risk",
    "independent_oracle",
    "dependencies",
    "proof_method",
    "reopening_triggers",
    "owner",
    "status",
)
NONEMPTY_SEMANTIC_FIELDS = (
    "invariant",
    "consumer_path",
    "consumer_symbol",
    "typed_inputs",
    "oracle_provenance",
    "expected_positive",
    "expected_negative",
    "forbidden_effects",
    "concrete_denominator",
    "independent_oracle",
    "proof_method",
    "owner",
)
VALID_CLAIM_CLASSES = {"inherited_claim", "design_target", "measurement"}
VALID_CONSUMER_STATUSES = {"ACTIVE", "PENDING_IMPLEMENTATION"}
VALID_STATUSES = {"UNPROVEN", "PENDING", "BLOCKED", "FAIL", "CLOSED", "PASS", "REJECTED_AS_EXPECTED"}
BAD_EXACT = {"", "tbd", "todo", "n/a", "na", "none", "ok", "pass", "true", "false", "placeholder", "unknown", "-"}
BAD_TAUTOLOGY_RE = re.compile(
    r"^\s*(pass\s+if\s+pass|must\s+pass|passes\s+when\s+passes|verified\s+positive\s+control\s+satisfying\s+\S+|material\s+counterexample\s+rejected\s+with\s+intended\s+reason\s+for\s+\S+)\s*$",
    re.IGNORECASE,
)
FORBIDDEN_CONSUMERS = (
    "obligations.json",
    "obligations_initial.json",
    "obligations_derived.json",
    "report.md",
    "cargo.toml",
)


def _no_dup_object_pairs(pairs: list[tuple[str, object]]) -> dict[str, object]:
    obj: dict[str, object] = {}
    for k, v in pairs:
        if k in obj:
            raise ValueError(f"DUPLICATE_JSON_KEY: {k}")
        obj[k] = v
    return obj


def _strict_loads(text: str) -> object:
    return json.loads(
        text,
        object_pairs_hook=_no_dup_object_pairs,
        parse_constant=lambda c: (_ for _ in ()).throw(ValueError(f"NONFINITE_JSON_CONSTANT: {c}")),
    )


def _check_semantic_text(oid: str, field: str, val: object, errors: list[str]) -> None:
    if not isinstance(val, str):
        errors.append(f"NONSTRING_FIELD[{oid}.{field}]")
        return
    stripped = val.strip()
    if len(stripped) < 4 or stripped.lower() in BAD_EXACT:
        errors.append(f"EMPTY_OR_PLACEHOLDER[{oid}.{field}]: {val!r}")
        return
    if BAD_TAUTOLOGY_RE.match(stripped):
        errors.append(f"TAUTOLOGY_OR_GENERIC[{oid}.{field}]: {val!r}")


def _strip_rust_comments_and_strings(src: str) -> str:
    """Strip Rust //, nested /* */, string/char literals, and #[cfg(test)] items."""
    out: list[str] = []
    i = 0
    n = len(src)
    while i < n:
        c = src[i]
        # Line comment
        if c == "/" and i + 1 < n and src[i + 1] == "/":
            i += 2
            while i < n and src[i] != "\n":
                i += 1
            continue
        # Nested block comment
        if c == "/" and i + 1 < n and src[i + 1] == "*":
            depth = 1
            i += 2
            while i < n and depth > 0:
                if src[i] == "/" and i + 1 < n and src[i + 1] == "*":
                    depth += 1
                    i += 2
                elif src[i] == "*" and i + 1 < n and src[i + 1] == "/":
                    depth -= 1
                    i += 2
                else:
                    if src[i] == "\n":
                        out.append("\n")
                    i += 1
            continue
        # Raw string r#"..."#
        if c == "r" and i + 1 < n and src[i + 1] in ('"', "#"):
            j = i + 1
            hashes = 0
            while j < n and src[j] == "#":
                hashes += 1
                j += 1
            if j < n and src[j] == '"':
                end_tok = '"' + "#" * hashes
                end = src.find(end_tok, j + 1)
                if end == -1:
                    break
                out.append(" ")
                i = end + len(end_tok)
                continue
        # Regular string literal
        if c == '"':
            i += 1
            while i < n:
                if src[i] == "\\" and i + 1 < n:
                    i += 2
                elif src[i] == '"':
                    i += 1
                    break
                else:
                    if src[i] == "\n":
                        out.append("\n")
                    i += 1
            out.append(" ")
            continue
        out.append(c)
        i += 1
    cleaned = "".join(out)
    # Remove #[cfg(test)] items (handles `mod tests { ... }` and `fn foo() { ... }`)
    res: list[str] = []
    pos = 0
    cfg_re = re.compile(r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]")
    while True:
        m = cfg_re.search(cleaned, pos)
        if not m:
            res.append(cleaned[pos:])
            break
        res.append(cleaned[pos : m.start()])
        j = m.end()
        while j < len(cleaned) and cleaned[j].isspace():
            j += 1
        # Skip until end of braced block or semicolon
        brace = 0
        saw_brace = False
        while j < len(cleaned):
            ch = cleaned[j]
            if ch == "{":
                brace += 1
                saw_brace = True
            elif ch == "}":
                brace -= 1
                if saw_brace and brace == 0:
                    j += 1
                    break
            elif ch == ";" and not saw_brace:
                j += 1
                break
            j += 1
        pos = j
    return "".join(res)


def _strip_lean_comments_and_strings(src: str) -> str:
    out: list[str] = []
    i = 0
    n = len(src)
    while i < n:
        c = src[i]
        if c == "-" and i + 1 < n and src[i + 1] == "-":
            i += 2
            while i < n and src[i] != "\n":
                i += 1
            continue
        if c == "/" and i + 1 < n and src[i + 1] == "-":
            depth = 1
            i += 2
            while i < n and depth > 0:
                if src[i] == "/" and i + 1 < n and src[i + 1] == "-":
                    depth += 1
                    i += 2
                elif src[i] == "-" and i + 1 < n and src[i + 1] == "/":
                    depth -= 1
                    i += 2
                else:
                    if src[i] == "\n":
                        out.append("\n")
                    i += 1
            continue
        if c == '"':
            i += 1
            while i < n:
                if src[i] == "\\" and i + 1 < n:
                    i += 2
                elif src[i] == '"':
                    i += 1
                    break
                else:
                    i += 1
            out.append(" ")
            continue
        out.append(c)
        i += 1
    return "".join(out)


def _strip_sh_comments(src: str) -> str:
    lines: list[str] = []
    for line in src.splitlines():
        s = line.lstrip()
        if s.startswith("#"):
            lines.append("")
        else:
            lines.append(re.sub(r"\s+#.*$", "", line))
    return "\n".join(lines)


_STRIP_CACHE: dict[tuple[str, str, int, int], str] = {}
_PY_SYM_CACHE: dict[tuple[str, int, int], set[str] | None] = {}


def _verify_consumer_symbol(file_path: Path, symbol_spec: str) -> list[str]:
    """Verify every slash-separated symbol in symbol_spec is a real semantic definition."""
    if not file_path.is_file():
        return [symbol_spec]
    st = file_path.stat()
    ck = (str(file_path), st.st_mtime_ns, st.st_size)
    syms = [s.strip() for s in symbol_spec.split("/") if s.strip()]
    if not syms:
        return [symbol_spec]

    if file_path.suffix == ".py":
        defined = _PY_SYM_CACHE.get(ck)
        if ck not in _PY_SYM_CACHE:
            raw_text = file_path.read_text(encoding="utf-8", errors="replace")
            try:
                tree = ast.parse(raw_text, filename=str(file_path))
            except SyntaxError:
                _PY_SYM_CACHE[ck] = None
                return syms
            defined = set()
            for node in ast.walk(tree):
                if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                    # Reject pass-only / docstring-only empty stubs
                    stmts = [
                        st_n for st_n in node.body
                        if not (isinstance(st_n, ast.Expr) and isinstance(st_n.value, ast.Constant) and isinstance(st_n.value.value, str))
                    ]
                    if not stmts or (len(stmts) == 1 and isinstance(stmts[0], ast.Pass)):
                        continue
                    defined.add(node.name)
            _PY_SYM_CACHE[ck] = defined
        if defined is None:
            return syms
        return [s for s in syms if s not in defined]

    missing: list[str] = []
    if file_path.suffix == ".rs":
        sck = ("rs", str(file_path), st.st_mtime_ns, st.st_size)
        text = _STRIP_CACHE.get(sck)
        if text is None:
            raw_text = file_path.read_text(encoding="utf-8", errors="replace")
            text = _strip_rust_comments_and_strings(raw_text)
            _STRIP_CACHE[sck] = text
        for sym in syms:
            escaped = re.escape(sym)
            # Check non-empty body for fn items
            fn_m = re.search(rf"\bfn\s+{escaped}\b[^{{;]*\{{", text)
            if fn_m:
                # Find matching closing brace and check body is non-empty
                start = fn_m.end()
                depth = 1
                j = start
                while j < len(text) and depth > 0:
                    if text[j] == "{":
                        depth += 1
                    elif text[j] == "}":
                        depth -= 1
                    j += 1
                body = text[start : j - 1].strip() if depth == 0 else "nonempty"
                if not body:
                    missing.append(sym)
                continue
            pat = re.compile(rf"\b(?:struct|enum|trait|const|type|static|mod)\s+{escaped}\b")
            if not pat.search(text):
                missing.append(sym)
        return missing

    if file_path.suffix == ".lean":
        sck = ("lean", str(file_path), st.st_mtime_ns, st.st_size)
        text = _STRIP_CACHE.get(sck)
        if text is None:
            raw_text = file_path.read_text(encoding="utf-8", errors="replace")
            text = _strip_lean_comments_and_strings(raw_text)
            _STRIP_CACHE[sck] = text
        for sym in syms:
            escaped = re.escape(sym)
            pat = re.compile(
                rf"\b(?:def|theorem|lemma|structure|inductive|abbrev|noncomputable\s+def|private\s+def|private\s+theorem)\s+{escaped}\b"
            )
            if not pat.search(text):
                missing.append(sym)
        return missing

    if file_path.suffix == ".sh":
        sck = ("sh", str(file_path), st.st_mtime_ns, st.st_size)
        text = _STRIP_CACHE.get(sck)
        if text is None:
            raw_text = file_path.read_text(encoding="utf-8", errors="replace")
            text = _strip_sh_comments(raw_text)
            _STRIP_CACHE[sck] = text
        for sym in syms:
            escaped = re.escape(sym)
            pat = re.compile(rf"^\s*(?:function\s+)?{escaped}\s*\(\s*\)", re.MULTILINE)
            if not pat.search(text):
                missing.append(sym)
        return missing

    raw_text = file_path.read_text(encoding="utf-8", errors="replace")
    for sym in syms:
        if not re.search(rf"\b{re.escape(sym)}\b", raw_text):
            missing.append(sym)
    return missing


def validate(
    obligations_path: Path,
    requirements_path: Path,
    faults_path: Path | None = None,
    findings_path: Path | None = None,
    repo_root: Path | None = None,
) -> tuple[bool, list[str], int]:
    errors: list[str] = []
    if repo_root is None:
        repo_root = Path(__file__).resolve().parents[1]

    try:
        req_raw = requirements_path.read_bytes()
        req_index = _strict_loads(req_raw.decode("utf-8"))
    except Exception as exc:
        return False, [f"INVALID_REQUIREMENTS_JSON: {exc}"], 0

    if not isinstance(req_index, dict) or len(req_index) != 143:
        errors.append(
            f"INVALID_REQUIREMENTS_INDEX: expected 143 entries, got {len(req_index) if isinstance(req_index, dict) else type(req_index).__name__}"
        )
        return False, errors, 0

    expected_refs: dict[str, dict] = {}
    for oid, ref in req_index.items():
        expected_refs[oid] = dict(ref)

    faults_sha: str | None = None
    if faults_path is not None and faults_path.is_file():
        try:
            faults_raw = faults_path.read_bytes()
            faults_sha = hashlib.sha256(faults_raw).hexdigest()
            faults_index = _strict_loads(faults_raw.decode("utf-8"))
        except Exception as exc:
            return False, [f"INVALID_FAULTS_JSON: {exc}"], 0
        if not isinstance(faults_index, dict) or len(faults_index) != 7:
            return False, [f"INVALID_FAULTS_INDEX: expected 7 F01-F07 entries"], 0
        for fid, row in faults_index.items():
            expected_refs[fid] = {
                "primary": row[0],
                "source": "R00-R12_repair/contract/faults.json",
                "requirement": f"{fid} | {row[1]} | {row[2]} | Fault: {row[3]} | Expected: {row[4]} | AUD: {row[5]}",
            }

    findings_sha: str | None = None
    if findings_path is not None and findings_path.is_file():
        try:
            findings_raw = findings_path.read_bytes()
            findings_sha = hashlib.sha256(findings_raw).hexdigest()
            findings_index = _strict_loads(findings_raw.decode("utf-8"))
        except Exception as exc:
            return False, [f"INVALID_FINDINGS_JSON: {exc}"], 0
        if not isinstance(findings_index, dict) or len(findings_index) != 8:
            return False, ["INVALID_FINDINGS_INDEX: expected 8 G01-G08 entries"], 0
        for gid, meta in findings_index.items():
            if not isinstance(meta, dict):
                return False, [f"INVALID_FINDINGS_ENTRY: {gid}"], 0
            aud_str = ",".join(meta.get("audit", []))
            expected_refs[gid] = {
                "primary": meta["phase"],
                "source": "R00-R12_e91381a/findings.json",
                "requirement": (
                    f"{gid} | {meta['risk']} | {meta['reject']} | "
                    f"Invariant: {meta['invariant']} | Mutant: {meta['mutant']} | AUD: {aud_str}"
                ),
            }

    try:
        ob_data = _strict_loads(obligations_path.read_text(encoding="utf-8"))
    except Exception as exc:
        return False, [f"MALFORMED_OBLIGATIONS_JSON: {exc}"], 0

    if not isinstance(ob_data, dict):
        return False, ["MALFORMED_OBLIGATIONS: root must be a JSON object"], 0

    exp_digest = hashlib.sha256(req_raw).hexdigest()
    got_digest = ob_data.get("requirements_index_sha256", "")
    if got_digest != exp_digest:
        errors.append(f"INDEX_DIGEST_MISMATCH: expected={exp_digest} got={got_digest}")

    if faults_sha is not None:
        got_fsha = ob_data.get("faults_index_sha256", "")
        if got_fsha != faults_sha:
            errors.append(f"FAULTS_DIGEST_MISMATCH: expected={faults_sha} got={got_fsha}")

    if findings_sha is not None:
        got_gsha = ob_data.get("findings_index_sha256", "")
        if got_gsha != findings_sha:
            errors.append(f"FINDINGS_DIGEST_MISMATCH: expected={findings_sha} got={got_gsha}")

    items = ob_data.get("obligations")
    if not isinstance(items, list):
        return False, ["MALFORMED_OBLIGATIONS: 'obligations' must be a list"], 0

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
        cstatus = item.get("consumer_status")
        if cstatus not in VALID_CONSUMER_STATUSES:
            errors.append(f"INVALID_CONSUMER_STATUS[{oid}]: {cstatus}")

        for field in NONEMPTY_SEMANTIC_FIELDS:
            _check_semantic_text(oid, field, item.get(field), errors)

        for list_field in ("failure_modes", "commands", "reopening_triggers", "profile"):
            lv = item.get(list_field)
            if not isinstance(lv, list) or not lv or not all(isinstance(x, str) and x.strip() for x in lv):
                errors.append(f"EMPTY_OR_INVALID_LIST[{oid}.{list_field}]")

        deps = item.get("dependencies")
        if not isinstance(deps, list) or not all(isinstance(x, str) and x.strip() for x in deps):
            errors.append(f"INVALID_DEPENDENCIES[{oid}]")
        elif oid in deps:
            errors.append(f"SELF_DEPENDENCY[{oid}]")

        cpath = str(item.get("consumer_path", ""))
        cpath_low = cpath.lower()
        if any(cpath_low.endswith(bad) for bad in FORBIDDEN_CONSUMERS):
            errors.append(f"FORBIDDEN_SELF_OR_MANIFEST_CONSUMER[{oid}]: {cpath}")
        if cstatus == "ACTIVE" and cpath and not (repo_root / cpath).exists():
            errors.append(f"MISSING_CONSUMER_FILE[{oid}]: {cpath}")
        elif cstatus == "ACTIVE" and cpath:
            csym = str(item.get("consumer_symbol", ""))
            missing_syms = _verify_consumer_symbol(repo_root / cpath, csym)
            if missing_syms:
                errors.append(f"UNRESOLVED_CONSUMER_SYMBOL[{oid}]: {cpath}::{missing_syms}")
        if cstatus == "PENDING_IMPLEMENTATION" and item.get("status") in {"CLOSED", "PASS"}:
            errors.append(f"CLOSED_PENDING_CONSUMER[{oid}]: {cpath}")

        if oid in expected_refs:
            ref = expected_refs[oid]
            if item.get("source") != ref.get("source"):
                errors.append(f"SOURCE_SUBSTITUTION[{oid}]: expected={ref.get('source')!r} got={item.get('source')!r}")
            if item.get("requirement") != ref.get("requirement"):
                errors.append(f"REQUIREMENT_SUBSTITUTION[{oid}]: expected={ref.get('requirement')!r} got={item.get('requirement')!r}")
            if item.get("primary_phase") != ref.get("primary"):
                errors.append(f"PHASE_SUBSTITUTION[{oid}]: expected={ref.get('primary')!r} got={item.get('primary_phase')!r}")
            exp_pos = str(item.get("expected_positive", ""))
            exp_neg = str(item.get("expected_negative", ""))
            if oid not in exp_pos:
                errors.append(f"WEAKENED_EXPECTED_POSITIVE[{oid}]: missing anchor id")
            if oid not in exp_neg:
                errors.append(f"WEAKENED_EXPECTED_NEGATIVE[{oid}]: missing anchor id")

    # Verify dependency targets exist and check for direct/indirect cycles
    for oid, item in seen.items():
        deps = item.get("dependencies", [])
        if isinstance(deps, list):
            for d in deps:
                if d not in seen:
                    errors.append(f"MISSING_DEPENDENCY[{oid}]: {d}")

    visiting: set[str] = set()
    visited: set[str] = set()

    def dfs(node: str) -> None:
        if node in visiting:
            errors.append(f"DEPENDENCY_CYCLE: {node}")
            return
        if node in visited:
            return
        visiting.add(node)
        deps = seen.get(node, {}).get("dependencies", [])
        if isinstance(deps, list):
            for d in deps:
                if d in seen:
                    dfs(d)
        visiting.remove(node)
        visited.add(node)

    for oid in seen:
        dfs(oid)

    missing_ids = sorted(set(expected_refs.keys()) - set(seen.keys()))
    extra_ids = sorted(set(seen.keys()) - set(expected_refs.keys()))
    if missing_ids:
        errors.append(f"MISSING_REQUIRED_IDS: {missing_ids}")
    if extra_ids:
        errors.append(f"ORPHAN_EXTRA_IDS: {extra_ids}")

    return len(errors) == 0, errors, len(seen)


def main() -> int:
    parser = argparse.ArgumentParser(description="Validate R00 obligations ledger (F02/G05 strict).")
    parser.add_argument("obligations", type=Path)
    parser.add_argument("requirements", type=Path)
    parser.add_argument("--faults", type=Path, default=None)
    parser.add_argument("--findings", type=Path, default=None)
    args = parser.parse_args()

    repo_root = Path(__file__).resolve().parents[1]
    faults_path = args.faults
    if faults_path is None:
        default_faults = repo_root / "R00-R12_repair/contract/faults.json"
        if default_faults.is_file():
            faults_path = default_faults

    findings_path = args.findings
    if findings_path is None:
        default_findings = repo_root / "R00-R12_e91381a/findings.json"
        if default_findings.is_file():
            findings_path = default_findings

    ok, errs, count = validate(args.obligations, args.requirements, faults_path, findings_path, repo_root=repo_root)
    if not ok:
        print(json.dumps({"status": "FAIL", "checked_ids": count, "errors": errs}, indent=2))
        return 1
    print(json.dumps({"status": "PASS", "checked_ids": count, "errors": []}, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
