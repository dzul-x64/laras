#!/usr/bin/env python3
"""Generate and verify Zed and VSIX extension manifests from laras-editor.json.

Usage:
    python3 tools/editor_spec/generate.py           # write generated files
    python3 tools/editor_spec/generate.py --check   # validate spec and verify zero drift
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parents[2]
SPEC_PATH = Path(__file__).resolve().parent / "laras-editor.json"
ZED_ROOT = REPO_ROOT / "extensions" / "zed-laras"
VSIX_ROOT = REPO_ROOT / "extensions" / "vscode-laras"

SEMVER_RE = re.compile(r"^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$")
KEBAB_RE = re.compile(r"^[a-z0-9]+(-[a-z0-9]+)*$")


def toml_str(value: str) -> str:
    return json.dumps(value, ensure_ascii=False)


def toml_str_list(items: list[str]) -> str:
    return "[" + ", ".join(toml_str(i) for i in items) + "]"


def validate_spec(spec: dict[str, Any]) -> list[str]:
    errors: list[str] = []

    for section in ("meta", "zed", "vsix", "language", "lsp", "tokens", "tasks"):
        if section not in spec or not isinstance(spec[section], (dict, list)):
            errors.append(f"missing or invalid top-level section: {section}")
    if errors:
        return errors

    meta = spec["meta"]
    ext_id = meta.get("id", "")
    if not KEBAB_RE.match(ext_id):
        errors.append(f"meta.id must be kebab-case: {ext_id!r}")
    if "zed" in ext_id or "extension" in ext_id:
        errors.append(f"Zed forbids 'zed' or 'extension' in extension id: {ext_id!r}")
    if not SEMVER_RE.match(meta.get("version", "")):
        errors.append(f"meta.version must be semver: {meta.get('version')!r}")
    for key in ("name", "displayName", "vsixName", "publisher", "description", "repository"):
        if not meta.get(key):
            errors.append(f"meta.{key} must be non-empty")

    zed = spec["zed"]
    if zed.get("schemaVersion") != 1:
        errors.append(f"zed.schemaVersion must be 1, got {zed.get('schemaVersion')!r}")

    lang = spec["language"]
    exts = lang.get("extensions", [])
    if not exts or not all(isinstance(e, str) and e.startswith(".") and len(e) > 1 for e in exts):
        errors.append(f"language.extensions must be dot-prefixed strings: {exts!r}")
    brackets = lang.get("brackets", [])
    if not brackets:
        errors.append("language.brackets must be non-empty")
    for idx, br in enumerate(brackets):
        if not br.get("open") or not br.get("close"):
            errors.append(f"language.brackets[{idx}] requires 'open' and 'close'")

    indent = lang.get("indentation", {})
    for pat_key in ("increaseIndentPattern", "decreaseIndentPattern"):
        pat = indent.get(pat_key)
        if pat:
            try:
                re.compile(pat)
            except re.error as exc:
                errors.append(f"invalid regex in language.indentation.{pat_key}: {exc}")

    tokens = spec["tokens"]
    kw = tokens.get("keywords", {})
    for grp in ("control", "declaration", "other"):
        if not kw.get(grp):
            errors.append(f"tokens.keywords.{grp} must be non-empty")
    for key in ("types", "builtins", "operators"):
        if not tokens.get(key):
            errors.append(f"tokens.{key} must be non-empty")

    interp = tokens.get("interpolation", {})
    for pat_key in ("open", "close"):
        pat = interp.get(pat_key, "")
        if not pat:
            errors.append(f"tokens.interpolation.{pat_key} must be non-empty")
        else:
            try:
                re.compile(pat)
            except re.error as exc:
                errors.append(f"invalid regex in tokens.interpolation.{pat_key}: {exc}")

    for idx, task in enumerate(spec["tasks"]):
        if not task.get("label") or not task.get("command"):
            errors.append(f"tasks[{idx}] requires 'label' and 'command'")

    return errors


def render_zed_extension_toml(spec: dict[str, Any]) -> str:
    meta = spec["meta"]
    zed = spec["zed"]
    lang = spec["language"]
    lsp = spec["lsp"]
    lines = [
        f"id = {toml_str(meta['id'])}",
        f"name = {toml_str(meta['name'])}",
        f"version = {toml_str(meta['version'])}",
        f"schema_version = {zed['schemaVersion']}",
        f"authors = {toml_str_list(meta['authors'])}",
        f"description = {toml_str(meta['description'])}",
        f"repository = {toml_str(meta['repository'])}",
        f"languages = {toml_str_list([zed['languagesDir']])}",
        "",
        "[lib]",
        'kind = "Rust"',
        f"version = {toml_str(zed['rustApiVersion'])}",
        "",
        f"[grammars.{lang['id']}]",
        f"repository = {toml_str(meta['repository'])}",
        f"rev = {toml_str(zed['grammarRev'])}",
        f"path = {toml_str(zed['grammarPath'])}",
        "",
        f"[language_servers.{lsp['id']}]",
        f"name = {toml_str(lsp['displayName'])}",
        f"languages = {toml_str_list([lang['name']])}",
        "",
    ]
    return "\n".join(lines)


def render_zed_config_toml(spec: dict[str, Any]) -> str:
    lang = spec["language"]
    suffixes = [e.lstrip(".") for e in lang["extensions"]]
    line_comment = lang["lineComment"] + " "
    lines = [
        f"name = {toml_str(lang['name'])}",
        f"grammar = {toml_str(lang['id'])}",
        f"path_suffixes = {toml_str_list(suffixes)}",
        f"line_comments = {toml_str_list([line_comment])}",
        f"tab_size = {lang['tabSize']}",
        f"hard_tabs = {'true' if lang['hardTabs'] else 'false'}",
        f"autoclose_before = {toml_str(lang['autocloseBefore'])}",
        "brackets = [",
    ]
    for br in lang["brackets"]:
        parts = [
            f"start = {toml_str(br['open'])}",
            f"end = {toml_str(br['close'])}",
            "close = true",
            f"newline = {'true' if br.get('newline', False) else 'false'}",
        ]
        if "notIn" in br:
            parts.append(f"not_in = {toml_str_list(br['notIn'])}")
        lines.append("    { " + ", ".join(parts) + " },")
    lines.append("]")
    lines.append("")
    return "\n".join(lines)


def render_zed_tasks_json(spec: dict[str, Any]) -> str:
    out: list[dict[str, Any]] = []
    for task in spec["tasks"]:
        args = [
            a.replace("$FILE", "$ZED_FILE").replace("$STEM", "$ZED_STEM")
            for a in task.get("args", [])
        ]
        entry: dict[str, Any] = {
            "label": task["label"],
            "command": task["command"],
            "args": args,
        }
        if task.get("tags"):
            entry["tags"] = task["tags"]
        out.append(entry)
    return json.dumps(out, indent=2, ensure_ascii=False) + "\n"


def render_vsix_package_json(spec: dict[str, Any]) -> str:
    meta = spec["meta"]
    vsix = spec["vsix"]
    lang = spec["language"]
    lsp = spec["lsp"]
    ns = lsp["configNamespace"]

    properties = {
        f"{ns}.{k}": v
        for k, v in lsp["settings"].items()
    }

    pkg = {
        "name": meta["vsixName"],
        "displayName": meta["displayName"],
        "description": meta["description"],
        "version": meta["version"],
        "publisher": meta["publisher"],
        "repository": {
            "type": "git",
            "url": meta["repository"],
        },
        "engines": {
            "vscode": meta["vscodeEngine"],
        },
        "categories": meta["categories"],
        "activationEvents": [
            f"onLanguage:{lang['id']}",
        ],
        "main": vsix["main"],
        "contributes": {
            "languages": [
                {
                    "id": lang["id"],
                    "aliases": lang["aliases"],
                    "extensions": lang["extensions"],
                    "configuration": vsix["languageConfigPath"],
                }
            ],
            "grammars": [
                {
                    "language": lang["id"],
                    "scopeName": vsix["scopeName"],
                    "path": vsix["grammarPath"],
                }
            ],
            "configuration": {
                "title": meta["displayName"],
                "properties": properties,
            },
        },
        "scripts": vsix["scripts"],
        "dependencies": vsix["dependencies"],
        "devDependencies": vsix["devDependencies"],
    }
    return json.dumps(pkg, indent=2, ensure_ascii=False) + "\n"


def render_vsix_language_configuration(spec: dict[str, Any]) -> str:
    lang = spec["language"]
    brackets_plain = [
        [br["open"], br["close"]]
        for br in lang["brackets"]
        if "notIn" not in br or br["open"] == "<"
    ]
    auto_closing: list[dict[str, Any]] = []
    surrounding: list[list[str]] = []
    for br in lang["brackets"]:
        item: dict[str, Any] = {"open": br["open"], "close": br["close"]}
        if "notIn" in br:
            item["notIn"] = br["notIn"]
        auto_closing.append(item)
        surrounding.append([br["open"], br["close"]])

    cfg = {
        "comments": {
            "lineComment": lang["lineComment"],
        },
        "brackets": brackets_plain,
        "autoClosingPairs": auto_closing,
        "surroundingPairs": surrounding,
        "indentationRules": lang["indentation"],
    }
    return json.dumps(cfg, indent=2, ensure_ascii=False) + "\n"


def render_vsix_tmlanguage(spec: dict[str, Any]) -> str:
    lang = spec["language"]
    vsix = spec["vsix"]
    tokens = spec["tokens"]
    lid = lang["id"]
    interp = tokens["interpolation"]
    op_pattern = "|".join(re.escape(op) for op in tokens["operators"])

    interp_rule = {
        "name": f"meta.embedded.line.{lid}",
        "begin": f"({interp['open']})",
        "end": f"({interp['close']})",
        "beginCaptures": {
            "1": {"name": f"punctuation.section.embedded.begin.{lid}"}
        },
        "endCaptures": {
            "1": {"name": f"punctuation.section.embedded.end.{lid}"}
        },
        "patterns": [{"include": "$self"}],
    }

    grammar = {
        "$schema": "https://raw.githubusercontent.com/martinring/tmlanguage/master/tmlanguage.json",
        "name": lang["name"],
        "scopeName": vsix["scopeName"],
        "patterns": [
            {"include": "#comments"},
            {"include": "#strings"},
            {"include": "#numbers"},
            {"include": "#keywords"},
            {"include": "#types"},
            {"include": "#builtins"},
            {"include": "#operators"},
        ],
        "repository": {
            "comments": {
                "patterns": [
                    {
                        "name": f"comment.line.number-sign.{lid}",
                        "match": f"{re.escape(lang['lineComment'])}.*$",
                    }
                ]
            },
            "strings": {
                "patterns": [
                    {
                        "name": f"string.quoted.triple.{lid}",
                        "begin": '"""',
                        "end": '"""',
                        "patterns": [
                            interp_rule,
                            {
                                "name": f"constant.character.escape.{lid}",
                                "match": "\\\\.",
                            },
                        ],
                    },
                    {
                        "name": f"string.quoted.double.{lid}",
                        "begin": '"',
                        "end": '"',
                        "patterns": [
                            interp_rule,
                            {
                                "name": f"constant.character.escape.{lid}",
                                "match": "\\\\.",
                            },
                        ],
                    },
                    {
                        "name": f"string.quoted.single.{lid}",
                        "begin": "'",
                        "end": "'",
                        "patterns": [
                            {
                                "name": f"constant.character.escape.{lid}",
                                "match": "\\\\.",
                            },
                        ],
                    },
                ]
            },
            "numbers": {
                "patterns": [
                    {
                        "name": f"constant.numeric.hex.{lid}",
                        "match": "\\b0[xX][0-9a-fA-F_]+\\b",
                    },
                    {
                        "name": f"constant.numeric.binary.{lid}",
                        "match": "\\b0[bB][01_]+\\b",
                    },
                    {
                        "name": f"constant.numeric.octal.{lid}",
                        "match": "\\b0[oO][0-7_]+\\b",
                    },
                    {
                        "name": f"constant.numeric.decimal.{lid}",
                        "match": "\\b[0-9][0-9_]*\\b",
                    },
                ]
            },
            "keywords": {
                "patterns": [
                    {
                        "name": f"keyword.control.{lid}",
                        "match": "\\b(" + "|".join(tokens["keywords"]["control"]) + ")\\b",
                    },
                    {
                        "name": f"keyword.declaration.{lid}",
                        "match": "\\b(" + "|".join(tokens["keywords"]["declaration"]) + ")\\b",
                    },
                    {
                        "name": f"keyword.other.{lid}",
                        "match": "\\b(" + "|".join(tokens["keywords"]["other"]) + ")\\b",
                    },
                ]
            },
            "types": {
                "patterns": [
                    {
                        "name": f"storage.type.{lid}",
                        "match": "\\b(" + "|".join(tokens["types"]) + ")\\b",
                    }
                ]
            },
            "builtins": {
                "patterns": [
                    {
                        "name": f"support.function.builtin.{lid}",
                        "match": "\\b(" + "|".join(tokens["builtins"]) + ")\\b",
                    }
                ]
            },
            "operators": {
                "patterns": [
                    {
                        "name": f"keyword.operator.{lid}",
                        "match": op_pattern,
                    }
                ]
            },
        },
    }
    return json.dumps(grammar, indent=2, ensure_ascii=False) + "\n"


def build_outputs(spec: dict[str, Any]) -> dict[Path, str]:
    zdir = ZED_ROOT / spec["zed"]["languagesDir"]
    return {
        ZED_ROOT / "extension.toml": render_zed_extension_toml(spec),
        zdir / "config.toml": render_zed_config_toml(spec),
        zdir / "tasks.json": render_zed_tasks_json(spec),
        VSIX_ROOT / "package.json": render_vsix_package_json(spec),
        VSIX_ROOT / "language-configuration.json": render_vsix_language_configuration(spec),
        VSIX_ROOT / "syntaxes" / f"{spec['language']['id']}.tmLanguage.json": render_vsix_tmlanguage(spec),
    }


def check_zed_highlights_parity(spec: dict[str, Any]) -> list[str]:
    """Verify Zed highlights.scm stays in sync on builtin types without touching grammar queries."""
    highlights_path = ZED_ROOT / spec["zed"]["languagesDir"] / "highlights.scm"
    if not highlights_path.exists():
        return [f"missing Zed highlights file: {highlights_path}"]
    text = highlights_path.read_text(encoding="utf-8")
    m = re.search(r'@type\.builtin\s+"\^\(([^)]+)\)\$"', text)
    if not m:
        return ["could not locate @type.builtin regex in highlights.scm"]
    zed_types = set(m.group(1).split("|"))
    spec_types = set(spec["tokens"]["types"])
    warnings: list[str] = []
    if zed_types != spec_types:
        only_spec = sorted(spec_types - zed_types)
        only_zed = sorted(zed_types - spec_types)
        warnings.append(
            f"type.builtin mismatch between spec and highlights.scm "
            f"(only_spec={only_spec}, only_zed={only_zed})"
        )
    return warnings


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate or check Zed & VSIX extension files.")
    parser.add_argument(
        "--check",
        action="store_true",
        help="Validate spec and fail if generated files differ from disk.",
    )
    args = parser.parse_args()

    spec = json.loads(SPEC_PATH.read_text(encoding="utf-8"))
    errors = validate_spec(spec)
    if errors:
        for err in errors:
            print(f"SPEC_ERROR: {err}", file=sys.stderr)
        return 1

    outputs = build_outputs(spec)
    drift: list[Path] = []

    for path, content in outputs.items():
        if path.suffix == ".json":
            json.loads(content)
        if args.check:
            current = path.read_text(encoding="utf-8") if path.exists() else None
            if current != content:
                drift.append(path)
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding="utf-8")
            print(f"WROTE: {path.relative_to(REPO_ROOT)}")

    parity_errors = check_zed_highlights_parity(spec)
    for err in parity_errors:
        print(f"PARITY_ERROR: {err}", file=sys.stderr)

    if args.check:
        for path in drift:
            print(f"DRIFT: {path.relative_to(REPO_ROOT)}", file=sys.stderr)
        if drift or parity_errors:
            return 1
        print(f"EDITOR_SPEC_CHECK: OK ({len(outputs)} files in sync, parity clean)")
        return 0

    if parity_errors:
        return 1
    print(f"EDITOR_SPEC_GENERATE: OK ({len(outputs)} files written)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
