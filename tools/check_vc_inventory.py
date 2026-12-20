#!/usr/bin/env python3
"""Independent G07 Verification Condition (VC) inventory checker.

Parses `.hova` contract source independently of the Rust compiler/VCGen,
enumerates expected `(fn, path_sig, kind, normalized_formula)` obligations
from the source AST/CFG structure, and verifies exact multiset equality
against `hova vcgen` stdout.

Rejects:
- omitted obligation (e.g. 1 of 5 same-kind postconditions dropped)
- duplicated obligation
- swapped path binding (e.g. entry.ifT <-> entry.ifF)
- formula weakened to `true`
- missing branch
"""
from __future__ import annotations

import argparse
import collections
import re
import sys
from pathlib import Path


def norm_formula(s: str) -> str:
    s = s.strip()
    if "&&" in s:
        parts = [norm_formula(p) for p in s.split("&&")]
        return " && ".join(parts)
    while s.startswith("(") and s.endswith(")"):
        depth = 0
        ok = True
        for i, ch in enumerate(s):
            if ch == "(":
                depth += 1
            elif ch == ")":
                depth -= 1
                if depth == 0 and i != len(s) - 1:
                    ok = False
                    break
        if ok:
            s = s[1:-1].strip()
        else:
            break
    return re.sub(r"\s+", " ", s)


def _indent_of(line: str) -> int:
    return len(line) - len(line.lstrip(" "))


def _collect_block(lines: list[str], start: int, min_indent: int) -> tuple[list[tuple[int, str]], int]:
    block: list[tuple[int, str]] = []
    i = start
    while i < len(lines):
        raw = lines[i]
        stripped = raw.strip()
        if not stripped or stripped.startswith("#"):
            i += 1
            continue
        ind = _indent_of(raw)
        if ind < min_indent:
            break
        block.append((ind, stripped))
        i += 1
    return block, i


def _enum_paths(block: list[tuple[int, str]], path_sig: str, ensures: list[str], fn_name: str, out: list[tuple[str, str, str, str]]) -> bool:
    """Return True if path always returns."""
    i = 0
    while i < len(block):
        ind, st = block[i]
        if st.startswith("if ") and st.endswith(":"):
            sub_i = i + 1
            then_blk: list[tuple[int, str]] = []
            while sub_i < len(block) and block[sub_i][0] > ind:
                then_blk.append(block[sub_i])
                sub_i += 1
            else_blk: list[tuple[int, str]] | None = None
            if sub_i < len(block) and block[sub_i][0] == ind and block[sub_i][1] == "else:":
                else_blk = []
                sub_i += 1
                while sub_i < len(block) and block[sub_i][0] > ind:
                    else_blk.append(block[sub_i])
                    sub_i += 1
            then_ret = _enum_paths(then_blk, f"{path_sig}.ifT", ensures, fn_name, out)
            if else_blk is not None:
                else_ret = _enum_paths(else_blk, f"{path_sig}.ifF", ensures, fn_name, out)
                if then_ret and else_ret:
                    return True
                i = sub_i
                # Continue subsequent statements only along non-returning path(s)
                if then_ret and not else_ret:
                    path_sig = f"{path_sig}.ifF"
                elif else_ret and not then_ret:
                    path_sig = f"{path_sig}.ifT"
                continue
            i = sub_i
            if then_ret:
                path_sig = f"{path_sig}.ifF"
            continue
        if st.startswith("while ") and st.endswith(":"):
            sub_i = i + 1
            while sub_i < len(block) and block[sub_i][0] > ind:
                _, wst = block[sub_i]
                if wst.startswith("invariant "):
                    f = norm_formula(wst[len("invariant "):])
                    out.append((fn_name, f"{path_sig}.loop.init", "LOOP_INV_INIT", f))
                    out.append((fn_name, f"{path_sig}.loop.step", "LOOP_INV_PRESERVE", f))
                elif wst.startswith("decreases "):
                    f = norm_formula(wst[len("decreases "):])
                    out.append((fn_name, f"{path_sig}.loop.term", "TERM_NON_NEG", f"{f} >= 0"))
                    out.append((fn_name, f"{path_sig}.loop.dec", "TERM_DECREASES", f"{f}' < {f}"))
                sub_i += 1
            i = sub_i
            continue
        if st.startswith("return ") or st == "return":
            for post in ensures:
                out.append((fn_name, path_sig, "POSTCONDITION", norm_formula(post)))
            return True
        i += 1
    return False


def derive_expected_vcs(source_text: str) -> list[tuple[str, str, str, str]]:
    lines = source_text.splitlines()
    expected: list[tuple[str, str, str, str]] = []
    i = 0
    while i < len(lines):
        m = re.match(r"^(?:pub\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\(", lines[i].strip())
        if not m:
            i += 1
            continue
        fn_name = m.group(1)
        fn_ind = _indent_of(lines[i])
        body, next_i = _collect_block(lines, i + 1, fn_ind + 1)
        requires: list[str] = []
        ensures: list[str] = []
        for _, st in body:
            if st.startswith("requires "):
                requires.append(norm_formula(st[len("requires "):]))
            elif st.startswith("ensures "):
                ensures.append(norm_formula(st[len("ensures "):]))
        if requires:
            expected.append((fn_name, "entry", "PRE_NON_VACUOUS", " && ".join(requires)))
        _enum_paths(body, "entry", ensures, fn_name, expected)
        i = next_i
    return expected


def parse_vcgen_output(vc_text: str) -> list[tuple[str, str, str, str]]:
    actual: list[tuple[str, str, str, str]] = []
    for line in vc_text.splitlines():
        if not line.startswith("VC|"):
            continue
        parts = line.split("|", 7)
        if len(parts) < 8:
            raise ValueError(f"MALFORMED_VC_LINE: {line!r}")
        _, _vid, fn_name, path_sig, kind, _status, formula, _reason = parts
        actual.append((fn_name, path_sig, kind, norm_formula(formula)))
    return actual


def check_inventory(source_text: str, vc_text: str) -> tuple[bool, list[str]]:
    exp = collections.Counter(derive_expected_vcs(source_text))
    act = collections.Counter(parse_vcgen_output(vc_text))
    errors: list[str] = []
    missing = exp - act
    extra = act - exp
    for item, cnt in sorted(missing.items()):
        errors.append(f"MISSING_VC(x{cnt}): {item}")
    for item, cnt in sorted(extra.items()):
        errors.append(f"EXTRA_OR_MODIFIED_VC(x{cnt}): {item}")
    return len(errors) == 0, errors


def main() -> int:
    ap = argparse.ArgumentParser(description="Independent G07 VC inventory checker")
    ap.add_argument("source", type=Path)
    ap.add_argument("vc_output", type=Path)
    args = ap.parse_args()
    ok, errs = check_inventory(
        args.source.read_text(encoding="utf-8"),
        args.vc_output.read_text(encoding="utf-8"),
    )
    if not ok:
        for e in errs:
            print(e)
        return 1
    print("VC_INVENTORY_OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
