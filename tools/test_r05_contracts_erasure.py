#!/usr/bin/env python3
"""R05 contracts & ghost erasure verification (honestly scoped: full surface parser OPEN/UNPROVEN)."""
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

    # 1. Verify current parser explicitly rejects unimplemented contract keywords (no silent ignore!)
    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        p_req = d / "req_false.hova"
        o_req = d / "req_false.elf"
        p_req.write_text("pub fn f(x: u8) -> u8:\n    requires false\n    return x\n", encoding="utf-8")
        r = subprocess.run([str(HOVA), "build", str(p_req), "-o", str(o_req)], capture_output=True, text=True)
        rec("unimplemented_requires_fails_closed_no_artifact", r.returncode != 0 and not o_req.exists(), f"rc={r.returncode} exists={o_req.exists()}")

        p_ghost = d / "ghost.hova"
        o_ghost = d / "ghost.elf"
        p_ghost.write_text("pub fn f(x: u8) -> u8:\n    ghost let g: u8 = x\n    return g\n", encoding="utf-8")
        r2 = subprocess.run([str(HOVA), "build", str(p_ghost), "-o", str(o_ghost)], capture_output=True, text=True)
        rec("unimplemented_ghost_fails_closed_no_artifact", r2.returncode != 0 and not o_ghost.exists(), f"rc={r2.returncode} exists={o_ghost.exists()}")

    # 2. Verify Lean formal non-vacuity check rejects `requires false`
    env = dict(os.environ)
    elan = Path.home() / ".cache/m00/elan-home"
    if elan.is_dir():
        env["ELAN_HOME"] = str(elan)
        env["PATH"] = f"{elan / 'bin'}:{env.get('PATH', '')}"
    r_lean = subprocess.run(
        ["lake", "--dir", str(ROOT / "formal"), "env", "lean", "--stdin"],
        input="import Vcgen.Soundness\n#check Hova.Vcgen.false_pre_rejected\n#print axioms Hova.Vcgen.false_pre_rejected\n",
        capture_output=True, text=True, env=env,
    )
    rec("lean_false_pre_rejected_axiom_clean", r_lean.returncode == 0 and "sorryAx" not in r_lean.stdout, f"rc={r_lean.returncode}")

    print(f"R05_CONTRACTS_PARTIAL: passed={passed} failed={failed} total={passed + failed} (full_surface_contracts=UNPROVEN)")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
