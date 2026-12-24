"""Canonical LF checkout test (v0.14 fixed chain, PORT.md step 2).

Snapshot input digests are computed over file bytes, so the working tree of
canonical text inputs must not depend on host line-ending settings
(core.autocrlf). This test fails when .gitattributes does not pin eol=lf for
canonical sources, when binary archives are not marked binary, when the
frozen corpus attributes are overridden, or when a canonical working-tree
file contains CRLF bytes.

Run: py tools/test_canonical_lf.py   (exit 0 = pass)
"""
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
GIT = r"C:\Program Files\Git\bin\git.exe"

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
