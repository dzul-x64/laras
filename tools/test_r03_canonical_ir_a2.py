#!/usr/bin/env python3
"""R03 / A2 verification: live CERT_VERSION|3 5-field operandTag checks and cross-pairing rejection."""
from __future__ import annotations

import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LARAS = ROOT / "compiler/target/release/laras"
CORR_CHECK = ROOT / "formal/.lake/build/bin/corr_check"
LOG_PATH = ROOT / "evidence/r00_r12_v2/replay/r03_a2_mutations.log"


def export_cert(src_path: Path, cert_path: Path) -> subprocess.CompletedProcess:
    return subprocess.run(
        [str(LARAS), "export-correspondence", str(src_path), str(cert_path)],
        capture_output=True, text=True, cwd=str(ROOT),
    )


def check_cert(cert_path: Path) -> subprocess.CompletedProcess:
    return subprocess.run(
        [str(CORR_CHECK), str(cert_path)],
        capture_output=True, text=True, cwd=str(ROOT),
    )


def swap_ast_stage(cert_a: str, cert_b: str) -> str:
    """Replace AST| line(s) in cert_a with AST| line(s) from cert_b, keeping cert_a's digest."""
    dig_a = next(l.split("|", 1)[1] for l in cert_a.splitlines() if l.startswith("DIGEST|"))
    ast_b = [
        "|".join(["AST", dig_a] + l.split("|")[2:])
        for l in cert_b.splitlines() if l.startswith("AST|")
    ]
    out = []
    for l in cert_a.splitlines():
        if l.startswith("AST|"):
            continue
        out.append(l)
        if l.startswith("DIGEST|"):
            out.extend(ast_b)
    return "\n".join(out) + "\n"


def main() -> int:
    lines: list[str] = []
    passed = 0
    failed = 0

    def rec(name: str, ok: bool, detail: str) -> None:
        nonlocal passed, failed
        tag = "PASS" if ok else "FAIL"
        line = f"[{tag}] {name}: {detail}"
        lines.append(line)
        print(line)
        if ok:
            passed += 1
        else:
            failed += 1

    cases = [
        ("sub_order", "pub fn f() -> u64:\n    return 9 - 4\n", "pub fn f() -> u64:\n    return 4 - 9\n"),
        ("add_const", "pub fn f(x: u64) -> u64:\n    return x + 1\n", "pub fn f(x: u64) -> u64:\n    return x + 100\n"),
        ("checked_u8_order", "pub fn f() -> u8:\n    return (250 + 10) - 10\n", "pub fn f() -> u8:\n    return (250 - 10) + 10\n"),
        ("same_sig_add_vs_sub", "pub fn f(a: u64, b: u64) -> u64:\n    return a + b\n", "pub fn f(a: u64, b: u64) -> u64:\n    return a - b\n"),
        ("signed_ab_vs_ba_swap", "pub fn f(a: i64, b: i64) -> i64:\n    return a - b\n", "pub fn f(a: i64, b: i64) -> i64:\n    return b - a\n"),
    ]

    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        for name, src_a, src_b in cases:
            pa = d / f"{name}_a.laras"
            pb = d / f"{name}_b.laras"
            ca = d / f"{name}_a.cert"
            cb = d / f"{name}_b.cert"
            pa.write_text(src_a, encoding="utf-8")
            pb.write_text(src_b, encoding="utf-8")

            ea = export_cert(pa, ca)
            eb = export_cert(pb, cb)
            if ea.returncode != 0 or eb.returncode != 0:
                rec(f"{name}_export", False, f"ea={ea.returncode}({ea.stderr.strip()}) eb={eb.returncode}({eb.stderr.strip()})")
                continue

            ra = check_cert(ca)
            rb = check_cert(cb)
            rec(f"{name}_valid_pair", ra.returncode == 0 and rb.returncode == 0, f"ra={ra.returncode} rb={rb.returncode}")

            # Verify 5-field operandTag is actually emitted
            ta = ca.read_text(encoding="utf-8")
            has_5fields = any(
                len(op.split(":")) == 5 and bool(op.split(":")[4])
                for l in ta.splitlines() if l.startswith(("AST|", "SIR|", "MIR|"))
                for op in l.split("|")[7].split(";") if op
            )
            rec(f"{name}_emits_5field_operandTag", has_5fields, "5-field ops verified")

            # Swap AST from B into A (keeping A's digest) -> MUST REJECT
            swapped = d / f"{name}_swap.cert"
            swapped.write_text(swap_ast_stage(ta, cb.read_text(encoding="utf-8")), encoding="utf-8")
            rs = check_cert(swapped)
            rec(f"{name}_swap_rejected", rs.returncode != 0, f"rc={rs.returncode} msg={(rs.stdout + rs.stderr).strip()[:100]}")

        # Negative: strip 5th operandTag field (4-field op line) -> MUST REJECT
        ca0 = d / "sub_order_a.cert"
        if ca0.is_file():
            stripped_lines = []
            for l in ca0.read_text(encoding="utf-8").splitlines():
                if l.startswith(("AST|", "SIR|", "MIR|")):
                    parts = l.split("|")
                    ops4 = ";".join(":".join(op.split(":")[:4]) for op in parts[7].split(";") if op)
                    parts[7] = ops4
                    stripped_lines.append("|".join(parts))
                else:
                    stripped_lines.append(l)
            c4 = d / "missing_otag_4field.cert"
            c4.write_text("\n".join(stripped_lines) + "\n", encoding="utf-8")
            r4 = check_cert(c4)
            rec("reject_4field_missing_operandTag", r4.returncode != 0, f"rc={r4.returncode} msg={(r4.stdout + r4.stderr).strip()[:100]}")

    summary = f"R03_A2_MUTATIONS: passed={passed} failed={failed} total={passed + failed}"
    lines.append(summary)
    print(summary)
    LOG_PATH.parent.mkdir(parents=True, exist_ok=True)
    LOG_PATH.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
