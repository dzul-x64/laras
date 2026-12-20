#!/usr/bin/env python3
"""R06 VCGen Lean soundness verification + live range/overflow negative controls."""
from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HOVA = ROOT / "compiler/target/release/hova"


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

    env = dict(os.environ)
    elan = Path.home() / ".cache/m00/elan-home"
    if elan.is_dir():
        env["ELAN_HOME"] = str(elan)
        env["PATH"] = f"{elan / 'bin'}:{env.get('PATH', '')}"

    r_build = subprocess.run(["lake", "--dir", str(ROOT / "formal"), "build", "Vcgen"], capture_output=True, text=True, env=env)
    rec("lean_vcgen_build", r_build.returncode == 0, f"rc={r_build.returncode}")

    r_ax = subprocess.run(
        ["lake", "--dir", str(ROOT / "formal"), "env", "lean", "--stdin"],
        input=(
            "import Vcgen.Soundness\n"
            "#print axioms Hova.Vcgen.rangeVc_sound\n"
            "#print axioms Hova.Vcgen.contractVc_sound\n"
            "#print axioms Hova.Vcgen.false_pre_rejected\n"
            "#print axioms Hova.Vcgen.reversed_impl_not_sound\n"
            "#print axioms Hova.Vcgen.dropped_conjunct_not_sound\n"
        ),
        capture_output=True, text=True, env=env,
    )
    bad = any(b in (r_ax.stdout + r_ax.stderr) for b in ("sorryAx", "Lean.ofReduceBool", "native_decide"))
    rec("lean_vcgen_axioms_clean", r_ax.returncode == 0 and not bad, f"rc={r_ax.returncode} bad_axiom={bad}")

    # Live runtime range/overflow check on compiled u8 addition (250 + 10 traps with SIGILL=132 or -4)
    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        src = d / "add8.hova"
        exe = d / "add8.elf"
        src.write_text("pub fn add8(a: u8, b: u8) -> u8:\n    return a + b\n", encoding="utf-8")
        r_b = subprocess.run([str(HOVA), "build", str(src), "-o", str(exe), "--args", "250,10"], capture_output=True, text=True)
        if r_b.returncode == 0 and exe.is_file():
            r_r = subprocess.run([str(exe)], capture_output=True, text=True)
            rec("live_u8_overflow_traps", r_r.returncode in (-4, 132), f"run_rc={r_r.returncode}")
        else:
            rec("live_u8_overflow_traps", False, f"build_rc={r_b.returncode}")

    print(f"R06_VCGEN_PARTIAL: passed={passed} failed={failed} total={passed + failed} (full_ir_vcgen=UNPROVEN)")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
