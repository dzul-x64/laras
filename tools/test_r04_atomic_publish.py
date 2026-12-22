#!/usr/bin/env python3
"""R04 verification: atomic staged publication and failure-preserves-old-output."""
from __future__ import annotations

import hashlib
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LARAS = ROOT / "compiler/target/debug/laras"
GOOD_FIX = ROOT / "tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.laras"
BAD_TYPE_FIX = ROOT / "tests/m14_m21/helium_corpus/negative/01_wrong_type_add.laras"
LOG_PATH = ROOT / "evidence/r00_r12/replay/r04_atomic_publish.log"


def sha256_file(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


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

    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        out = d / "out.elf"
        rep = d / "report.txt"
        bad_syn = d / "bad_syntax.laras"
        bad_syn.write_text("fn broken( { return 1 }\n", encoding="utf-8")

        # 1. Valid build establishes initial artifact
        r0 = subprocess.run(
            [str(LARAS), "build", str(GOOD_FIX), "-o", str(out), "--args", "10,20", "--report", str(rep)],
            capture_output=True, text=True, cwd=str(ROOT),
        )
        ok0 = r0.returncode == 0 and out.is_file() and rep.is_file()
        rec("initial_valid_build", ok0, f"rc={r0.returncode}")
        orig_sha = sha256_file(out) if out.is_file() else ""
        orig_rep_sha = sha256_file(rep) if rep.is_file() else ""

        def check_preserved(label: str, cmd: list[str], extra_env: dict[str, str] | None = None) -> None:
            e = dict(os.environ)
            if extra_env:
                e.update(extra_env)
            r = subprocess.run(cmd, capture_output=True, text=True, cwd=str(ROOT), env=e)
            stages = list(d.glob(".laras_stage_*"))
            ok = (
                r.returncode != 0
                and out.is_file()
                and sha256_file(out) == orig_sha
                and rep.is_file()
                and sha256_file(rep) == orig_rep_sha
                and len(stages) == 0
            )
            rec(label, ok, f"rc={r.returncode} preserved={sha256_file(out)==orig_sha if out.is_file() else False} leftover_stage={len(stages)}")

        check_preserved("fail_syntax_preserves_old", [str(LARAS), "build", str(bad_syn), "-o", str(out), "--report", str(rep)])
        check_preserved("fail_semantic_preserves_old", [str(LARAS), "build", str(BAD_TYPE_FIX), "-o", str(out), "--report", str(rep)])
        check_preserved("fail_deferred_preserves_old", [str(LARAS), "build", str(GOOD_FIX), "-o", str(out), "--feature", "avx512", "--report", str(rep)])
        check_preserved(
            "fail_invalid_opt_proof_preserves_old",
            [str(LARAS), "build", str(GOOD_FIX), "-o", str(out), "--opt", "all", "--report", str(rep)],
            extra_env={"LARAS_PROOF_DIR": str(d / "no_proofs")},
        )

        # Restored valid build updates cleanly with no leftover stage files
        r_ok = subprocess.run(
            [str(LARAS), "build", str(GOOD_FIX), "-o", str(out), "--args", "11,22", "--report", str(rep)],
            capture_output=True, text=True, cwd=str(ROOT),
        )
        stages = list(d.glob(".laras_stage_*"))
        new_sha = sha256_file(out) if out.is_file() else ""
        rec("restored_valid_build_updates", r_ok.returncode == 0 and new_sha != orig_sha and len(stages) == 0, f"rc={r_ok.returncode} changed={new_sha!=orig_sha} leftover_stage={len(stages)}")

    summary = f"R04_ATOMIC_PUBLISH: passed={passed} failed={failed} total={passed + failed}"
    lines.append(summary)
    print(summary)
    LOG_PATH.parent.mkdir(parents=True, exist_ok=True)
    LOG_PATH.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
