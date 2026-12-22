#!/usr/bin/env python3
"""R10 bootstrap minimum closure & LSS-09 dependency/no_std/unsafe audit."""
from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LARAS = ROOT / "compiler/target/release/laras"
NATIVE_DIR = ROOT / "compiler/laras_native"
CRATES_DIR = ROOT / "compiler/crates"


def main() -> int:
    passed = 0
    failed = 0

    def rec(name: str, ok: bool, detail: str = "") -> None:
        nonlocal passed, failed
        print(f"[{'PASS' if ok else 'FAIL'}] {name}: {detail}")
        if ok:
            passed += 1
        else:
            failed += 1

    # 1. LSS-09: zero external Cargo dependencies in compiler/crates/*
    ext_deps: list[str] = []
    no_std_missing: list[str] = []
    unsafe_hits: list[str] = []
    lib_count = 0
    for cdir in sorted(CRATES_DIR.iterdir()):
        if not cdir.is_dir():
            continue
        cargo_toml = cdir / "Cargo.toml"
        if cargo_toml.is_file():
            in_deps = False
            for ln in cargo_toml.read_text(encoding="utf-8").splitlines():
                s = ln.strip()
                if s.startswith("["):
                    in_deps = s == "[dependencies]"
                    continue
                if in_deps and s and not s.startswith("#") and "path =" not in s:
                    ext_deps.append(f"{cdir.name}:{s}")
        if cdir.name == "cli":
            continue
        lib_rs = cdir / "src/lib.rs"
        if lib_rs.is_file():
            lib_count += 1
            if "#![no_std]" not in lib_rs.read_text(encoding="utf-8"):
                no_std_missing.append(cdir.name)
        for rs in (cdir / "src").rglob("*.rs"):
            for i, ln in enumerate(rs.read_text(encoding="utf-8").splitlines(), 1):
                code = ln.split("//", 1)[0]
                if "unsafe " in code or "unsafe{" in code or "unsafe\t" in code:
                    unsafe_hits.append(f"{cdir.name}/{rs.name}:{i}")

    rec("lss09_zero_external_deps", not ext_deps, f"ext_deps={ext_deps}")
    rec("lss09_all_lib_crates_no_std", lib_count == 12 and not no_std_missing,
        f"libs={lib_count} missing={no_std_missing}")
    rec("lss09_zero_unsafe_in_lib_crates", not unsafe_hits, f"hits={unsafe_hits}")

    # 2. Record exact Rust seed provenance
    r_rustc = subprocess.run(["rustc", "--version"], capture_output=True, text=True)
    rec("rust_seed_provenance", r_rustc.returncode == 0 and r_rustc.stdout.strip() != "",
        r_rustc.stdout.strip())

    # 3. Compile & execute every LARAS-native bootstrap utility module
    samples = [
        ("arith_eval.laras", "10,4,2", "8"),
        ("token_classify.laras", "65", "2"),
        ("elf_magic_check.laras", "127,69,76,70", "1"),
        ("laras_lexer.laras", "65", "2"),
    ]
    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        for fname, args, want in samples:
            src = NATIVE_DIR / fname
            exe = d / f"{fname}.elf"
            rb = subprocess.run(
                [str(LARAS), "build", str(src), "-o", str(exe), "--args", args],
                capture_output=True, text=True, cwd=str(ROOT),
            )
            rr = subprocess.run([str(exe)], capture_output=True, text=True) if exe.is_file() else None
            ok = rb.returncode == 0 and rr is not None and rr.returncode == 0 and rr.stdout.strip() == want
            rec(f"bootstrap_native_{fname}", ok,
                f"build_rc={rb.returncode} got={rr.stdout.strip() if rr else 'NONE'} want={want}")

        # 4. Unapproved/deferred feature denied with rc=3 and zero artifact
        bad_exe = d / "bad_feat.elf"
        r_def = subprocess.run(
            [str(LARAS), "build", str(NATIVE_DIR / "arith_eval.laras"), "-o", str(bad_exe), "--feature", "avx512"],
            capture_output=True, text=True, cwd=str(ROOT),
        )
        rec("deferred_feature_denied_rc3", r_def.returncode == 3 and not bad_exe.exists(),
            f"rc={r_def.returncode} artifact={bad_exe.exists()}")

    print(f"R10_BOOTSTRAP_CLOSURE: passed={passed} failed={failed} total={passed + failed} (full_self_host_compiler_in_laras=UNPROVEN)")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
