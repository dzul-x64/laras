#!/usr/bin/env python3
"""R02 verification: M13 laras-ext tests + deferred feature/target denials + positive control."""
from __future__ import annotations

import hashlib
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LARAS = ROOT / "compiler/target/debug/laras"
FIXTURE = ROOT / "tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.laras"
LOG_PATH = ROOT / "evidence/r00_r12_v2/replay/r02_deferred_and_m13.log"

DEFERRED = ["avx512", "aarch64Target", "riscv64Target", "relaxedWeakMemory"]
TARGET_IDS = ["aarch64Target", "riscv64Target"]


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

    # 1. Preserve historical M13 extension predicates
    r_ext = subprocess.run(
        ["cargo", "test", "--offline", "--manifest-path", str(ROOT / "compiler/Cargo.toml"), "-p", "laras-ext"],
        capture_output=True,
        text=True,
    )
    rec("M13_laras_ext_tests", r_ext.returncode == 0, f"rc={r_ext.returncode}")

    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        valid_out = d / "valid.elf"

        # 2. Positive control: valid baseline64 build
        r_pos = subprocess.run(
            [str(LARAS), "build", str(FIXTURE), "-o", str(valid_out), "--target", "baseline64", "--args", "10,20"],
            capture_output=True,
            text=True,
            cwd=str(ROOT),
        )
        ok_pos = r_pos.returncode == 0 and valid_out.is_file() and valid_out.stat().st_size > 0
        rec("positive_baseline64_build", ok_pos, f"rc={r_pos.returncode} size={valid_out.stat().st_size if valid_out.is_file() else 0}")
        orig_sha = sha256_file(valid_out) if valid_out.is_file() else ""

        # 3. Deferred feature denials (--feature) into fresh path AND pre-existing valid path
        for ident in DEFERRED + ["unknownFutureExt"]:
            fresh_out = d / f"denied_{ident}.elf"
            r = subprocess.run(
                [str(LARAS), "build", str(FIXTURE), "-o", str(fresh_out), "--feature", ident],
                capture_output=True,
                text=True,
                cwd=str(ROOT),
            )
            msg = (r.stdout + r.stderr).strip().replace("\n", " | ")
            rec(
                f"deny_feature_{ident}_fresh",
                r.returncode == 3 and not fresh_out.exists(),
                f"rc={r.returncode} exists={fresh_out.exists()} msg={msg[:120]}",
            )

            # Pre-existing valid artifact must remain untouched
            r2 = subprocess.run(
                [str(LARAS), "build", str(FIXTURE), "-o", str(valid_out), "--feature", ident],
                capture_output=True,
                text=True,
                cwd=str(ROOT),
            )
            untouched = valid_out.is_file() and sha256_file(valid_out) == orig_sha
            rec(
                f"deny_feature_{ident}_preserves_existing",
                r2.returncode == 3 and untouched,
                f"rc={r2.returncode} untouched={untouched}",
            )

        # 4. Target denials (--target)
        for tid in TARGET_IDS:
            fresh_out = d / f"denied_target_{tid}.elf"
            r = subprocess.run(
                [str(LARAS), "build", str(FIXTURE), "-o", str(fresh_out), "--target", tid],
                capture_output=True,
                text=True,
                cwd=str(ROOT),
            )
            msg = (r.stdout + r.stderr).strip().replace("\n", " | ")
            rec(
                f"deny_target_{tid}",
                r.returncode == 3 and not fresh_out.exists(),
                f"rc={r.returncode} exists={fresh_out.exists()} msg={msg[:120]}",
            )

    # 5. Live F04 capability reconciliation (arities 0..=7, standalone ABI separated from CLI)
    r_cap = subprocess.run(
        [sys.executable, "-I", "-B", str(ROOT / "tools/generate_r02_artifacts.py")],
        capture_output=True,
        text=True,
        cwd=str(ROOT),
    )
    rec("F04_live_capability_matrix", r_cap.returncode == 0, f"rc={r_cap.returncode}")

    # 6. Arity 7 must reject with UnsupportedExtraParam and preserve existing output
    with tempfile.TemporaryDirectory() as td7:
        d7 = Path(td7)
        p7 = d7 / "a7.laras"
        o7 = d7 / "a7.elf"
        p7.write_text("pub fn f(p0: u64, p1: u64, p2: u64, p3: u64, p4: u64, p5: u64, p6: u64) -> u64:\n    return p0 + p6\n", encoding="utf-8")
        o7.write_bytes(b"KEEP_EXISTING")
        r7 = subprocess.run([str(LARAS), "build", str(p7), "-o", str(o7), "--target", "baseline64", "--args", "1,2,3,4,5,6,7"], capture_output=True, text=True, cwd=str(ROOT))
        msg7 = (r7.stdout + r7.stderr).strip()
        rec("F04_cli_arity_7_rejected_preserves_existing", r7.returncode != 0 and "UnsupportedExtraParam" in msg7 and o7.read_bytes() == b"KEEP_EXISTING", f"rc={r7.returncode}")

    summary = f"R02_SEMANTICS_DEFERRED: passed={passed} failed={failed} total={passed + failed}"
    lines.append(summary)
    print(summary)
    LOG_PATH.parent.mkdir(parents=True, exist_ok=True)
    LOG_PATH.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
