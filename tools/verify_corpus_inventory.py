#!/usr/bin/env python3
"""Strict, fail-closed A4 corpus & holdout inventory verifier.

Exit codes:
  0  - All inventories, root digests, file sets, symlinks, SHA-256s, and
       expected.json case counts match.
  10 - Verifier prerequisite / missing inventory or root digest file.
  11 - Root SHA-256 mismatch (jointly modified inventory + corpus).
  12 - Malformed JSON / schema error / bad digest syntax.
  13 - Unsafe path (absolute, traversal, symlink, symlink escape, non-regular).
  14 - Duplicate path or duplicate case ID.
  15 - Missing file or extra unexpected file.
  16 - File SHA-256 or byte-size mismatch.
  17 - Expected/observed count or expected.json case-ID mismatch.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
from pathlib import Path

SHA256_RE = re.compile(r"^[0-9a-f]{64}$")

EXIT_OK = 0
EXIT_MISSING_ROOT = 10
EXIT_ROOT_MISMATCH = 11
EXIT_MALFORMED = 12
EXIT_UNSAFE_PATH = 13
EXIT_DUPLICATE = 14
EXIT_FILESET = 15
EXIT_HASH_MISMATCH = 16
EXIT_COUNT_MISMATCH = 17

APPROVED_INVENTORY_ROOTS_SHA256 = "1efbaf3c8c52e670e0f98a42d52ae02bf973c64eef3d2e6a5e7852d5175fbd0b"


def die(code: int, tag: str, msg: str, **fields: object) -> None:
    run_id = os.environ.get("LARAS_RUN_ID", "unset")
    print(f"A4_FAIL [{tag}] {msg}", file=sys.stderr)
    extra = " ".join(f"{k}={v}" for k, v in fields.items() if v is not None)
    print(
        f"CORPUS_VERIFY_STATUS=FAIL CODE={code} REASON={tag} RUN_ID={run_id}"
        + (f" {extra}" if extra else ""),
        file=sys.stderr,
    )
    sys.exit(code)


def sha256_file(path: Path) -> tuple[str, int]:
    h = hashlib.sha256()
    total = 0
    try:
        with path.open("rb") as f:
            while True:
                chunk = f.read(65536)
                if not chunk:
                    break
                h.update(chunk)
                total += len(chunk)
    except OSError as e:
        die(EXIT_MISSING_ROOT, "UNREADABLE_FILE", f"{path}: {e}")
    return h.hexdigest(), total


def check_sha_syntax(digest: object, label: str) -> str:
    if not isinstance(digest, str) or not SHA256_RE.match(digest):
        die(EXIT_MALFORMED, "BAD_DIGEST_SYNTAX", f"{label}: invalid sha256 '{digest}'")
    return digest


def check_safe_rel_path(base_dir: Path, rel: object, label: str) -> Path:
    if not isinstance(rel, str) or not rel:
        die(EXIT_MALFORMED, "BAD_PATH", f"{label}: empty or non-string path")
    if rel.startswith("/") or "\\" in rel or "\x00" in rel:
        die(EXIT_UNSAFE_PATH, "UNSAFE_PATH", f"{label}: non-canonical path '{rel}'")
    parts = rel.split("/")
    if any(p in ("", ".", "..") for p in parts):
        die(EXIT_UNSAFE_PATH, "PATH_TRAVERSAL", f"{label}: unsafe segment in '{rel}'")
    candidate = base_dir
    for p in parts:
        candidate = candidate / p
        if candidate.is_symlink():
            die(EXIT_UNSAFE_PATH, "SYMLINK_FORBIDDEN", f"{label}: symlink encountered at '{candidate}'")
    if not candidate.exists():
        die(EXIT_FILESET, "MISSING_FILE", f"{label}: missing file '{rel}' under {base_dir}")
    if not candidate.is_file():
        die(EXIT_UNSAFE_PATH, "NON_REGULAR_FILE", f"{label}: not a regular file '{rel}'")
    base_real = os.path.realpath(base_dir)
    cand_real = os.path.realpath(candidate)
    if os.path.commonpath([base_real, cand_real]) != base_real:
        die(EXIT_UNSAFE_PATH, "SYMLINK_ESCAPE", f"{label}: path escapes '{base_dir}'")
    return candidate


def load_root_digests(roots_path: Path) -> dict[str, str]:
    if not roots_path.is_file():
        die(EXIT_MISSING_ROOT, "MISSING_ROOT_DIGESTS", f"missing {roots_path}")
    if roots_path.is_symlink():
        die(EXIT_UNSAFE_PATH, "SYMLINK_FORBIDDEN", f"root digests file is symlink: {roots_path}")
    out: dict[str, str] = {}
    for lineno, raw in enumerate(roots_path.read_text(encoding="utf-8").splitlines(), 1):
        line = raw.strip()
        if not line:
            continue
        m = re.match(r"^([0-9a-f]{64})  (\S+)$", line)
        if not m:
            die(EXIT_MALFORMED, "BAD_ROOT_LINE", f"{roots_path}:{lineno}: malformed line")
        digest, rel = m.group(1), m.group(2)
        if rel in out:
            die(EXIT_DUPLICATE, "DUPLICATE_ROOT", f"{roots_path}:{lineno}: duplicate '{rel}'")
        out[rel] = digest
    return out


def verify_inventory_root(repo_root: Path, roots: dict[str, str], inv_rel: str) -> dict:
    if inv_rel not in roots:
        die(EXIT_ROOT_MISMATCH, "UNPINNED_INVENTORY", f"'{inv_rel}' missing from inventory_roots.sha256")
    inv_path = check_safe_rel_path(repo_root, inv_rel, inv_rel)
    actual_sha, _ = sha256_file(inv_path)
    expected_sha = roots[inv_rel]
    if actual_sha != expected_sha:
        die(
            EXIT_ROOT_MISMATCH,
            "ROOT_DIGEST_MISMATCH",
            f"{inv_rel}: expected {expected_sha}, got {actual_sha}",
        )
    try:
        data = json.loads(inv_path.read_text(encoding="utf-8"))
    except (json.JSONDecodeError, UnicodeDecodeError) as e:
        die(EXIT_MALFORMED, "BAD_JSON", f"{inv_rel}: {e}")
    if not isinstance(data, dict) or data.get("schema_version") != 1:
        die(EXIT_MALFORMED, "BAD_SCHEMA", f"{inv_rel}: unsupported schema_version")
    return data


def collect_actual_regular_files(base_dir: Path) -> set[str]:
    if not base_dir.is_dir() or base_dir.is_symlink():
        die(EXIT_UNSAFE_PATH, "BAD_BASE_DIR", f"missing or symlink base_dir: {base_dir}")
    actual: set[str] = set()
    for dirpath, dirnames, filenames in os.walk(base_dir, followlinks=False):
        dp = Path(dirpath)
        for d in dirnames:
            sub = dp / d
            if sub.is_symlink():
                die(EXIT_UNSAFE_PATH, "SYMLINK_FORBIDDEN", f"symlink directory found: {sub}")
        for fn in filenames:
            fp = dp / fn
            if fp.is_symlink():
                die(EXIT_UNSAFE_PATH, "SYMLINK_FORBIDDEN", f"symlink file found: {fp}")
            if not fp.is_file():
                die(EXIT_UNSAFE_PATH, "NON_REGULAR_FILE", f"non-regular file found: {fp}")
            rel = fp.relative_to(base_dir).as_posix()
            actual.add(rel)
    return actual


def verify_corpus(repo_root: Path, inv: dict) -> dict[str, int]:
    base_rel = inv.get("base_dir")
    if not isinstance(base_rel, str):
        die(EXIT_MALFORMED, "BAD_SCHEMA", "corpus inventory missing base_dir")
    base_dir = repo_root / base_rel
    actual_files = collect_actual_regular_files(base_dir)

    seen_paths: set[str] = set()
    seen_case_ids: set[str] = set()
    pos_files = 0
    neg_files = 0
    pos_cases_inv = 0
    neg_cases_inv = 0

    # Verify manifest.md & expected.json
    for key in ("manifest_md", "expected_json"):
        rec = inv.get(key)
        if not isinstance(rec, dict):
            die(EXIT_MALFORMED, "BAD_SCHEMA", f"corpus missing '{key}'")
        rel = rec.get("path")
        exp_sha = check_sha_syntax(rec.get("sha256"), f"corpus.{key}")
        fp = check_safe_rel_path(base_dir, rel, f"corpus.{key}")
        act_sha, _ = sha256_file(fp)
        if act_sha != exp_sha:
            die(
                EXIT_HASH_MISMATCH,
                "HASH_MISMATCH",
                f"{base_rel}/{rel}: expected {exp_sha}, got {act_sha}",
            )
        seen_paths.add(rel)

    files = inv.get("files")
    if not isinstance(files, list) or not files:
        die(EXIT_MALFORMED, "BAD_SCHEMA", "corpus 'files' must be a non-empty list")

    for rec in files:
        if not isinstance(rec, dict):
            die(EXIT_MALFORMED, "BAD_SCHEMA", "corpus file record is not an object")
        rel = rec.get("path")
        kind = rec.get("kind")
        exp_sha = check_sha_syntax(rec.get("sha256"), f"corpus.{rel}")
        exp_bytes = rec.get("bytes")
        case_ids = rec.get("case_ids")
        if kind not in ("positive", "negative"):
            die(EXIT_MALFORMED, "BAD_KIND", f"{rel}: invalid kind '{kind}'")
        if not isinstance(exp_bytes, int) or exp_bytes < 0:
            die(EXIT_MALFORMED, "BAD_BYTES", f"{rel}: invalid bytes '{exp_bytes}'")
        if not isinstance(case_ids, list) or not case_ids:
            die(EXIT_MALFORMED, "BAD_CASE_IDS", f"{rel}: empty case_ids")
        if rel in seen_paths:
            die(EXIT_DUPLICATE, "DUPLICATE_PATH", f"duplicate corpus path '{rel}'")
        seen_paths.add(rel)

        fp = check_safe_rel_path(base_dir, rel, f"corpus.{rel}")
        act_sha, act_bytes = sha256_file(fp)
        if act_sha != exp_sha or act_bytes != exp_bytes:
            die(
                EXIT_HASH_MISMATCH,
                "HASH_MISMATCH",
                f"{base_rel}/{rel}: expected ({exp_sha}, {exp_bytes}B), got ({act_sha}, {act_bytes}B)",
                REL_PATH=f"{base_rel}/{rel}",
                EXPECTED_SHA256=exp_sha,
                OBSERVED_SHA256=act_sha,
                EXPECTED_BYTES=exp_bytes,
                OBSERVED_BYTES=act_bytes,
            )
        if kind == "positive":
            pos_files += 1
            pos_cases_inv += len(case_ids)
        else:
            neg_files += 1
            neg_cases_inv += len(case_ids)
        for cid in case_ids:
            if not isinstance(cid, str) or not cid:
                die(EXIT_MALFORMED, "BAD_CASE_ID", f"{rel}: invalid case_id '{cid}'")
            if cid in seen_case_ids:
                die(EXIT_DUPLICATE, "DUPLICATE_CASE_ID", f"duplicate case_id '{cid}'")
            seen_case_ids.add(cid)

    missing = seen_paths - actual_files
    extra = actual_files - seen_paths
    if missing:
        die(EXIT_FILESET, "MISSING_FILE", f"corpus missing files: {sorted(missing)}")
    if extra:
        die(EXIT_FILESET, "EXTRA_FILE", f"corpus unexpected extra files: {sorted(extra)}")

    # Reconcile counts against inventory header
    for label, exp, act in (
        ("positive_files", inv.get("positive_files"), pos_files),
        ("negative_files", inv.get("negative_files"), neg_files),
        ("total_laras_files", inv.get("total_laras_files"), pos_files + neg_files),
        ("positive_cases", inv.get("positive_cases"), pos_cases_inv),
        ("negative_cases", inv.get("negative_cases"), neg_cases_inv),
    ):
        if exp != act:
            die(EXIT_COUNT_MISMATCH, "COUNT_MISMATCH", f"corpus {label}: expected {exp}, observed {act}")

    # Reconcile expected.json contents directly
    exp_json_path = base_dir / inv["expected_json"]["path"]
    try:
        ej = json.loads(exp_json_path.read_text(encoding="utf-8"))
    except (json.JSONDecodeError, UnicodeDecodeError) as e:
        die(EXIT_MALFORMED, "BAD_EXPECTED_JSON", str(e))

    ej_ids: set[str] = set()
    ej_pos = 0
    ej_neg = 0

    def walk_cases(obj: object) -> None:
        nonlocal ej_pos, ej_neg
        if isinstance(obj, dict):
            if "id" in obj and ("file" in obj or "path" in obj):
                cid = obj["id"]
                if not isinstance(cid, str):
                    die(EXIT_MALFORMED, "BAD_EXPECTED_JSON", f"non-string id: {cid}")
                if cid in ej_ids:
                    die(EXIT_DUPLICATE, "DUPLICATE_CASE_ID", f"expected.json duplicate id '{cid}'")
                ej_ids.add(cid)
                fval = str(obj.get("file", obj.get("path", "")))
                if fval.startswith("positive/"):
                    ej_pos += 1
                elif fval.startswith("negative/"):
                    ej_neg += 1
                return
            for v in obj.values():
                walk_cases(v)
        elif isinstance(obj, list):
            for item in obj:
                walk_cases(item)

    walk_cases(ej)
    if ej_ids != seen_case_ids:
        only_ej = sorted(ej_ids - seen_case_ids)
        only_inv = sorted(seen_case_ids - ej_ids)
        die(
            EXIT_COUNT_MISMATCH,
            "CASE_ID_MISMATCH",
            f"expected.json vs inventory mismatch: only_expected={only_ej} only_inventory={only_inv}",
        )
    if ej_pos != pos_cases_inv or ej_neg != neg_cases_inv:
        die(
            EXIT_COUNT_MISMATCH,
            "CASE_COUNT_MISMATCH",
            f"expected.json counts (pos={ej_pos}, neg={ej_neg}) != inventory (pos={pos_cases_inv}, neg={neg_cases_inv})",
        )

    return {
        "positive_files": pos_files,
        "negative_files": neg_files,
        "total_laras_files": pos_files + neg_files,
        "positive_cases": ej_pos,
        "negative_cases": ej_neg,
    }


def verify_holdout(repo_root: Path, inv: dict) -> dict[str, int]:
    base_rel = inv.get("base_dir")
    if not isinstance(base_rel, str):
        die(EXIT_MALFORMED, "BAD_SCHEMA", "holdout inventory missing base_dir")
    base_dir = repo_root / base_rel
    actual_files = collect_actual_regular_files(base_dir)

    seen_paths: set[str] = set()
    rec = inv.get("manifest_md")
    if not isinstance(rec, dict):
        die(EXIT_MALFORMED, "BAD_SCHEMA", "holdout missing manifest_md")
    m_rel = rec.get("path")
    m_sha = check_sha_syntax(rec.get("sha256"), "holdout.manifest_md")
    m_fp = check_safe_rel_path(base_dir, m_rel, "holdout.manifest_md")
    act_m_sha, _ = sha256_file(m_fp)
    if act_m_sha != m_sha:
        die(
            EXIT_HASH_MISMATCH,
            "HASH_MISMATCH",
            f"{base_rel}/{m_rel}: expected {m_sha}, got {act_m_sha}",
        )
    seen_paths.add(m_rel)

    files = inv.get("files")
    if not isinstance(files, list) or not files:
        die(EXIT_MALFORMED, "BAD_SCHEMA", "holdout 'files' must be a non-empty list")

    holdout_count = 0
    for f_rec in files:
        if not isinstance(f_rec, dict):
            die(EXIT_MALFORMED, "BAD_SCHEMA", "holdout file record is not an object")
        rel = f_rec.get("path")
        exp_sha = check_sha_syntax(f_rec.get("sha256"), f"holdout.{rel}")
        exp_bytes = f_rec.get("bytes")
        if not isinstance(exp_bytes, int) or exp_bytes < 0:
            die(EXIT_MALFORMED, "BAD_BYTES", f"{rel}: invalid bytes '{exp_bytes}'")
        if rel in seen_paths:
            die(EXIT_DUPLICATE, "DUPLICATE_PATH", f"duplicate holdout path '{rel}'")
        seen_paths.add(rel)

        fp = check_safe_rel_path(base_dir, rel, f"holdout.{rel}")
        act_sha, act_bytes = sha256_file(fp)
        if act_sha != exp_sha or act_bytes != exp_bytes:
            die(
                EXIT_HASH_MISMATCH,
                "HASH_MISMATCH",
                f"{base_rel}/{rel}: expected ({exp_sha}, {exp_bytes}B), got ({act_sha}, {act_bytes}B)",
                REL_PATH=f"{base_rel}/{rel}",
                EXPECTED_SHA256=exp_sha,
                OBSERVED_SHA256=act_sha,
                EXPECTED_BYTES=exp_bytes,
                OBSERVED_BYTES=act_bytes,
            )
        holdout_count += 1

    missing = seen_paths - actual_files
    extra = actual_files - seen_paths
    if missing:
        die(EXIT_FILESET, "MISSING_FILE", f"holdout missing files: {sorted(missing)}")
    if extra:
        die(EXIT_FILESET, "EXTRA_FILE", f"holdout unexpected extra files: {sorted(extra)}")

    exp_holdouts = inv.get("holdout_files")
    if exp_holdouts != holdout_count:
        die(
            EXIT_COUNT_MISMATCH,
            "COUNT_MISMATCH",
            f"holdout_files: expected {exp_holdouts}, observed {holdout_count}",
        )
    return {"holdout_files": holdout_count}


def verify_external_anchor(
    roots_path: Path,
    external_roots_file: str | None,
    external_roots_sha256: str | None,
) -> None:
    actual_sha, _ = sha256_file(roots_path)

    # Always verify against the pinned approved historical inventory_roots.sha256 digest
    if actual_sha != APPROVED_INVENTORY_ROOTS_SHA256:
        die(
            EXIT_ROOT_MISMATCH,
            "EXTERNAL_ANCHOR_MISMATCH",
            f"{roots_path}: digest {actual_sha} != pinned approved anchor {APPROVED_INVENTORY_ROOTS_SHA256}",
            REL_PATH=str(roots_path),
            EXPECTED_SHA256=APPROVED_INVENTORY_ROOTS_SHA256,
            OBSERVED_SHA256=actual_sha,
        )

    if external_roots_file:
        ext_p = Path(external_roots_file)
        if not ext_p.is_file():
            die(EXIT_MISSING_ROOT, "MISSING_EXTERNAL_ROOTS", f"missing external roots file {ext_p}")
        if ext_p.is_symlink():
            die(EXIT_UNSAFE_PATH, "SYMLINK_FORBIDDEN", f"external roots file is symlink: {ext_p}")
        ext_sha, _ = sha256_file(ext_p)
        if actual_sha != ext_sha:
            die(
                EXIT_ROOT_MISMATCH,
                "EXTERNAL_ANCHOR_MISMATCH",
                f"{roots_path}: digest {actual_sha} != external anchor file {ext_p} ({ext_sha})",
                REL_PATH=str(roots_path),
                EXPECTED_SHA256=ext_sha,
                OBSERVED_SHA256=actual_sha,
            )

    if external_roots_sha256:
        exp = check_sha_syntax(external_roots_sha256, "external_roots_sha256")
        if actual_sha != exp:
            die(
                EXIT_ROOT_MISMATCH,
                "EXTERNAL_ANCHOR_MISMATCH",
                f"{roots_path}: digest {actual_sha} != external anchor sha256 {exp}",
                REL_PATH=str(roots_path),
                EXPECTED_SHA256=exp,
                OBSERVED_SHA256=actual_sha,
            )


def main() -> int:
    ap = argparse.ArgumentParser(description="LARAS A4 strict corpus & holdout verifier")
    ap.add_argument("--root", default=".", help="repository root directory")
    ap.add_argument(
        "--roots-file",
        default="tests/a4/inventory_roots.sha256",
        help="pinned independent inventory root digest file (relative to --root or absolute)",
    )
    ap.add_argument(
        "--external-roots-file",
        default=os.environ.get("LARAS_EXTERNAL_ROOTS_FILE", ""),
        help="optional external read-only authority copy of inventory_roots.sha256",
    )
    ap.add_argument(
        "--external-roots-sha256",
        default=os.environ.get("LARAS_EXTERNAL_ROOTS_SHA256", ""),
        help="optional externally supplied SHA-256 of inventory_roots.sha256",
    )
    ap.add_argument(
        "--manifest-out",
        default="",
        help="optional path to write separate corpus/case/holdout unit manifest JSON",
    )
    args = ap.parse_args()

    repo_root = Path(args.root).resolve()
    roots_path = Path(args.roots_file)
    if not roots_path.is_absolute():
        roots_path = repo_root / roots_path

    roots = load_root_digests(roots_path)
    verify_external_anchor(
        roots_path,
        args.external_roots_file or None,
        args.external_roots_sha256 or None,
    )
    corpus_inv = verify_inventory_root(repo_root, roots, "tests/a4/corpus_inventory.json")
    holdout_inv = verify_inventory_root(repo_root, roots, "tests/a4/holdout_inventory.json")

    c_counts = verify_corpus(repo_root, corpus_inv)
    h_counts = verify_holdout(repo_root, holdout_inv)

    if args.manifest_out:
        out_p = Path(args.manifest_out)
        out_p.parent.mkdir(parents=True, exist_ok=True)
        corpus_paths = [f["path"] for f in corpus_inv.get("files", [])]
        pos_case_ids: list[str] = []
        neg_case_ids: list[str] = []
        ej_path = repo_root / corpus_inv["base_dir"] / corpus_inv["expected_json"]["path"]
        ej = json.loads(ej_path.read_text(encoding="utf-8"))

        def _collect(obj: object) -> None:
            if isinstance(obj, dict):
                if "id" in obj and ("file" in obj or "path" in obj):
                    fval = str(obj.get("file", obj.get("path", "")))
                    if fval.startswith("positive/"):
                        pos_case_ids.append(obj["id"])
                    elif fval.startswith("negative/"):
                        neg_case_ids.append(obj["id"])
                    return
                for v in obj.values():
                    _collect(v)
            elif isinstance(obj, list):
                for it in obj:
                    _collect(it)

        _collect(ej)
        holdout_ids = [
            {"path": f["path"], "sha256": f["sha256"], "bytes": f["bytes"]}
            for f in holdout_inv.get("files", [])
        ]
        manifest = {
            "schema": "laras.a4.manifest.1",
            "approved_roots_sha256": APPROVED_INVENTORY_ROOTS_SHA256,
            "corpus_file_count": c_counts["total_laras_files"],
            "corpus_positive_files": c_counts["positive_files"],
            "corpus_negative_files": c_counts["negative_files"],
            "corpus_paths": sorted(corpus_paths),
            "positive_case_ids": sorted(pos_case_ids),
            "negative_case_ids": sorted(neg_case_ids),
            "holdout_file_count": h_counts["holdout_files"],
            "holdout_files": holdout_ids,
        }
        out_p.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")

    run_id = os.environ.get("LARAS_RUN_ID", "unset")
    total_cases = c_counts["positive_cases"] + c_counts["negative_cases"]
    print(
        "A4_OK "
        f"corpus_files={c_counts['total_laras_files']} "
        f"(pos={c_counts['positive_files']},neg={c_counts['negative_files']}) "
        f"cases={total_cases} "
        f"(pos={c_counts['positive_cases']},neg={c_counts['negative_cases']}) "
        f"holdout_files={h_counts['holdout_files']}"
    )
    print(
        f"CORPUS_VERIFY_STATUS=PASS CODE=0 REASON=OK RUN_ID={run_id} "
        f"CORPUS_FILES={c_counts['total_laras_files']} "
        f"CASES={total_cases} "
        f"HOLDOUTS={h_counts['holdout_files']}"
    )
    return EXIT_OK


if __name__ == "__main__":
    sys.exit(main())
