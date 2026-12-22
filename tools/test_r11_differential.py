#!/usr/bin/env python3
"""R11 three-way differential verification: native ELF vs Rust `laras eval` vs Python oracle."""
from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LARAS = ROOT / "compiler/target/release/laras"
NATIVE_DIR = ROOT / "compiler/laras_native"


def oracle_arith(a: int, b: int, c: int) -> int:
    return (a - b) + c


def oracle_classify(b: int) -> int:
    if 48 <= b <= 57:
        return 1
    if (65 <= b <= 90) or (97 <= b <= 122) or b == 95:
        return 2
    if b in (32, 9, 10, 13):
        return 3
    return 0


def oracle_lex_byte(b: int) -> int:
    if b in (32, 9, 10, 13):
        return 0
    if 48 <= b <= 57:
        return 1
    if 65 <= b <= 90 or 97 <= b <= 122 or b == 95:
        return 2
    if b in (43, 45, 42, 47, 61, 60, 62):
        return 3
    if b in (58, 40, 41, 44):
        return 4
    return 5


def oracle_elf_magic(b0: int, b1: int, b2: int, b3: int) -> int:
    return 1 if (b0, b1, b2, b3) == (127, 69, 76, 70) else 0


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

    suites = [
        ("arith_eval.laras", "eval_weighted", [
            ([10, 4, 2], oracle_arith(10, 4, 2)),
            ([0, 0, 0], oracle_arith(0, 0, 0)),
            ([4, 10, 3], oracle_arith(4, 10, 3)),
            ([1000, 250, 50], oracle_arith(1000, 250, 50)),
            ([-10, -20, -5], oracle_arith(-10, -20, -5)),
        ]),
        ("token_classify.laras", "classify_ascii", [
            ([48], oracle_classify(48)),   # '0'
            ([57], oracle_classify(57)),   # '9'
            ([65], oracle_classify(65)),   # 'A'
            ([122], oracle_classify(122)), # 'z'
            ([95], oracle_classify(95)),   # '_'
            ([32], oracle_classify(32)),   # ' '
            ([10], oracle_classify(10)),   # '\n'
            ([43], oracle_classify(43)),   # '+'
        ]),
        ("elf_magic_check.laras", "is_elf_magic", [
            ([127, 69, 76, 70], oracle_elf_magic(127, 69, 76, 70)),
            ([127, 69, 76, 71], oracle_elf_magic(127, 69, 76, 71)),
            ([0, 0, 0, 0], oracle_elf_magic(0, 0, 0, 0)),
            ([77, 90, 144, 0], oracle_elf_magic(77, 90, 144, 0)),
        ]),
        ("laras_lexer.laras", "classify_lex_byte", [
            ([32], oracle_lex_byte(32)),
            ([48], oracle_lex_byte(48)),
            ([65], oracle_lex_byte(65)),
            ([43], oracle_lex_byte(43)),
            ([58], oracle_lex_byte(58)),
            ([126], oracle_lex_byte(126)),
        ]),
    ]

    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        for fname, fn_name, cases in suites:
            src = NATIVE_DIR / fname
            for idx, (args, py_val) in enumerate(cases):
                arg_str = ",".join(str(x) for x in args)
                exe = d / f"{fname}_{idx}.elf"

                # Oracle 1: Native ELF
                rb = subprocess.run(
                    [str(LARAS), "build", str(src), "-o", str(exe), "--args", arg_str],
                    capture_output=True, text=True, cwd=str(ROOT),
                )
                is_elf = exe.is_file() and exe.read_bytes()[:4] == b"\x7fELF"
                rr = subprocess.run([str(exe)], capture_output=True, text=True) if is_elf else None
                native_out = rr.stdout.strip() if rr and rr.returncode == 0 else "ERR"

                # Oracle 2: Rust semantic evaluator
                re = subprocess.run(
                    [str(LARAS), "eval", str(src), fn_name, *[str(x) for x in args]],
                    capture_output=True, text=True, cwd=str(ROOT),
                )
                eval_out = re.stdout.strip() if re.returncode == 0 else "ERR"

                want_native = str(py_val)
                want_eval = f"VAL {py_val}"
                ok = (rb.returncode == 0 and is_elf and native_out == want_native and eval_out == want_eval)
                rec(f"3way_{fname}_{idx}", ok,
                    f"elf={native_out} eval={eval_out!r} py={py_val}")

    print(f"R11_DIFFERENTIAL: passed={passed} failed={failed} total={passed + failed} (full_rust_to_laras_migration=UNPROVEN)")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
