"""Canonical LF checkout test (v0.14 fixed chain, PORT.md step 2).

Snapshot input digests are computed over file bytes, so the working tree of
canonical text inputs must not depend on host line-ending settings
(core.autocrlf). This test fails when .gitattributes does not pin eol=lf for
canonical sources, when binary archives are not marked binary, when the
frozen corpus attributes are overridden, or when a canonical working-tree
file contains CRLF bytes.

Run: py tools/test_canonical_lf.py   (exit 0 = pass)
"""
import os
import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def resolve_git():
    """Executable resolution without developer-machine paths (F05):
    LARAS_GIT override (validated), then PATH, then the standard
    Program Files install location (validated). None -> caller fails
    with a diagnosis (a missing required tool is not a skip)."""
    candidates = []
    override = os.environ.get("LARAS_GIT")
    if override:
        # An explicit override that does not validate is a hard error,
        # not a silent fall-through to some other git.
        return override if pathlib.Path(override).is_file() else None
    on_path = shutil.which("git")
    if on_path:
        candidates.append(on_path)
    program_files = os.environ.get("ProgramFiles", r"C:\Program Files")
    candidates.append(str(pathlib.Path(program_files) / "Git" / "bin" / "git.exe"))
    for cand in candidates:
        if cand and pathlib.Path(cand).is_file():
            return cand
    return None


GIT = resolve_git()

CANONICAL = [
    "bootstrap/E1/src/app/main.laras",
    "bootstrap/E1/laras.mod",
    "bootstrap/C/README.md",
    "bootstrap/C/snapshot.c",
    "bootstrap/C/bootstrap.sh",
    "compiler/sysroot/linux/linux.laras",
    "compiler/crates/cgen/src/lib.rs",
    "tools/replay_all.sh",
]


def check_attr(path, attr):
    out = subprocess.run(
        [GIT, "check-attr", attr, "--", path],
        cwd=ROOT, capture_output=True, text=True, check=True,
    ).stdout.strip()
    # format: "<path>: <attr>: <value>"
    return out.rsplit(": ", 1)[-1]


def main():
    failures = []

    if GIT is None:
        print("FAIL canonical LF:")
        print("  - git executable not found (set LARAS_GIT, or install Git); "
              "attribute checks cannot run in this checkout")
        return 1

    if not (ROOT / ".gitattributes").is_file():
        failures.append(".gitattributes missing at repo root")

    for path in CANONICAL:
        value = check_attr(path, "eol")
        if value != "lf":
            failures.append(f"{path}: eol={value!r}, expected 'lf'")

    zip_path = "R00-R12_repair/audit/HOVA_AUD_0608332.zip"
    if check_attr(zip_path, "text") != "unset":
        failures.append(f"{zip_path}: text must be unset (binary)")

    frozen = ".github/laras-v01/frozen/HOVA_v0.1.md"
    if check_attr(frozen, "text") != "unset":
        failures.append(f"{frozen}: frozen corpus must stay -text")

    # CRLF dx formatter fixtures keep verbatim bytes via -text exceptions
    # (include_str! inputs); guard those exceptions explicitly.
    dx_inputs = sorted(ROOT.glob("compiler/crates/cli/tests/**/input.laras"))
    if not dx_inputs:
        failures.append("no dx formatter input.laras fixtures found")
    else:
        rel = dx_inputs[0].relative_to(ROOT).as_posix()
        if check_attr(rel, "text") != "unset":
            failures.append(f"{rel}: dx CRLF fixture must stay -text")
    dx_golds = sorted(ROOT.glob("compiler/crates/cli/tests/**/gold.laras"))
    if not dx_golds:
        failures.append("no dx formatter gold.laras fixtures found")
    else:
        rel = dx_golds[0].relative_to(ROOT).as_posix()
        if check_attr(rel, "eol") != "lf":
            failures.append(f"{rel}: dx gold must stay eol=lf")

    for path in CANONICAL:
        data = (ROOT / path).read_bytes()
        if b"\r\n" in data:
            failures.append(f"{path}: CRLF bytes in working tree")

    if failures:
        print("FAIL canonical LF:")
        for f in failures:
            print(f"  - {f}")
        return 1
    print("PASS canonical LF: eol=lf pinned, binary/frozen untouched, no CRLF in canonical inputs")
    return 0


if __name__ == "__main__":
    sys.exit(main())
