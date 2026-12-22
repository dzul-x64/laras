#!/usr/bin/env python3
"""R07 / A5 verification: pinned proof root, fail-closed rc=4, independent opt metrics."""
from __future__ import annotations

import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LARAS = ROOT / "compiler/target/debug/laras"
GOOD_FIX = ROOT / "tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.laras"
LOG_PATH = ROOT / "evidence/r00_r12_v2/replay/r07_proof_authority.log"


def sha256_file(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def parse_kv(text: str) -> dict[str, str]:
    out: dict[str, str] = {}
    for line in text.splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            out[k.strip()] = v.strip()
    return out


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

        # 1. Disabled control: --opt none succeeds even with missing proof dir
        out_dis = d / "dis.elf"
        r_dis = subprocess.run(
            [str(LARAS), "build", str(GOOD_FIX), "-o", str(out_dis), "--opt", "none", "--args", "1,2"],
            capture_output=True, text=True, cwd=str(ROOT),
            env=dict(os.environ, LARAS_PROOF_DIR=str(d / "missing_dir")),
        )
        rec("disabled_opt_none_missing_proofs", r_dis.returncode == 0 and out_dis.is_file(), f"rc={r_dis.returncode}")

        # 2. Valid control: --opt all with live pinned proofs + transformed copy/fold fixture
        fold_fix = d / "fold.laras"
        fold_fix.write_text("pub fn f(a: u64, b: u64) -> u64:\n    x: u64 := a\n    y: u64 := x\n    return y + b\n", encoding="utf-8")
        out_val = d / "val.elf"
        rep_val = d / "val_rep.txt"
        r_val = subprocess.run(
            [str(LARAS), "build", str(fold_fix), "-o", str(out_val), "--fn", "f", "--args", "10,25", "--opt", "all", "--report", str(rep_val)],
            capture_output=True, text=True, cwd=str(ROOT),
        )
        kv = parse_kv(rep_val.read_text(encoding="utf-8")) if rep_val.is_file() else {}
        rec(
            "valid_opt_all_pinned_proofs",
            r_val.returncode == 0
            and kv.get("opt_proof_status") == "theorem_available"
            and kv.get("opt_requested") == "true"
            and kv.get("opt_executed") == "true"
            and kv.get("opt_validated") == "true"
            and kv.get("opt_emitted") == "true",
            f"rc={r_val.returncode} status={kv.get('opt_proof_status')} copy={kv.get('opt_copy_count')} fold={kv.get('opt_fold_count')}",
        )

        # 3. Valid no-op control: checked_add_u8 (must not fold flag-producing checked op)
        out_noop = d / "noop.elf"
        rep_noop = d / "noop_rep.txt"
        r_noop = subprocess.run(
            [str(LARAS), "build", str(GOOD_FIX), "-o", str(out_noop), "--args", "10,20", "--opt", "all", "--report", str(rep_noop)],
            capture_output=True, text=True, cwd=str(ROOT),
        )
        kvn = parse_kv(rep_noop.read_text(encoding="utf-8")) if rep_noop.is_file() else {}
        rec(
            "valid_opt_all_noop_control",
            r_noop.returncode == 0 and kvn.get("opt_noop") == "true" and kvn.get("opt_transformed") == "false",
            f"rc={r_noop.returncode} noop={kvn.get('opt_noop')} transformed={kvn.get('opt_transformed')}",
        )

        # Helper to build adverse proof dir layout: <base>/lib/lean/Opt/*.olean + <base>/bin/opt_check
        def make_proof_tree(name: str) -> tuple[Path, Path]:
            base = d / name
            opt_dir = base / "lib/lean/Opt"
            bin_dir = base / "bin"
            opt_dir.mkdir(parents=True, exist_ok=True)
            bin_dir.mkdir(parents=True, exist_ok=True)
            return opt_dir, bin_dir

        def check_adverse(label: str, env_override: dict[str, str]) -> None:
            env = dict(os.environ)
            env.update(env_override)
            out_bad = d / f"bad_{label}.elf"
            rb = subprocess.run(
                [str(LARAS), "build", str(fold_fix), "-o", str(out_bad), "--fn", "f", "--args", "10,25", "--opt", "all"],
                capture_output=True, text=True, cwd=str(ROOT), env=env,
            )
            rr = subprocess.run(
                [str(LARAS), "report", str(GOOD_FIX)],
                capture_output=True, text=True, cwd=str(ROOT), env=env,
            )
            ok = rb.returncode == 4 and not out_bad.exists() and rr.returncode == 4
            rec(label, ok, f"build_rc={rb.returncode} artifact_exists={out_bad.exists()} report_rc={rr.returncode}")

        # Adverse 1: missing proof dir
        check_adverse("adverse_missing_dir", {"LARAS_PROOF_DIR": str(d / "nope")})

        # Adverse 2: empty 0-byte .olean files
        opt2, bin2 = make_proof_tree("empty_oleans")
        (opt2 / "Proofs.olean").write_bytes(b"")
        (opt2 / "MirOpt.olean").write_bytes(b"")
        shutil.copy2(ROOT / "formal/.lake/build/bin/opt_check", bin2 / "opt_check")
        check_adverse("adverse_empty_oleans", {"LARAS_PROOF_DIR": str(d / "empty_oleans/lib/lean")})

        # Adverse 3: 1-byte fake .olean files
        opt3, bin3 = make_proof_tree("onebyte_oleans")
        (opt3 / "Proofs.olean").write_bytes(b"x")
        (opt3 / "MirOpt.olean").write_bytes(b"y")
        shutil.copy2(ROOT / "formal/.lake/build/bin/opt_check", bin3 / "opt_check")
        check_adverse("adverse_1byte_fake_oleans", {"LARAS_PROOF_DIR": str(d / "onebyte_oleans/lib/lean")})

        # Adverse 4: swapped .olean files
        opt4, bin4 = make_proof_tree("swapped_oleans")
        shutil.copy2(ROOT / "formal/.lake/build/lib/lean/Opt/MirOpt.olean", opt4 / "Proofs.olean")
        shutil.copy2(ROOT / "formal/.lake/build/lib/lean/Opt/Proofs.olean", opt4 / "MirOpt.olean")
        shutil.copy2(ROOT / "formal/.lake/build/bin/opt_check", bin4 / "opt_check")
        check_adverse("adverse_swapped_oleans", {"LARAS_PROOF_DIR": str(d / "swapped_oleans/lib/lean")})

        # Adverse 5: jointly substituted LARAS_PROOF_DIR + LARAS_PROOF_ROOT with matching fake hashes
        opt5, bin5 = make_proof_tree("joint_sub")
        p5 = opt5 / "Proofs.olean"
        m5 = opt5 / "MirOpt.olean"
        c5 = bin5 / "opt_check"
        p5.write_bytes(b"fake_proofs")
        m5.write_bytes(b"fake_miropt")
        c5.write_bytes(b"fake_checker")
        fake_root = d / "fake_proof_root.sha256"
        fake_root.write_text(
            f"{sha256_file(p5)}  formal/.lake/build/lib/lean/Opt/Proofs.olean\n"
            f"{sha256_file(m5)}  formal/.lake/build/lib/lean/Opt/MirOpt.olean\n"
            f"{sha256_file(c5)}  formal/.lake/build/bin/opt_check\n",
            encoding="utf-8",
        )
        check_adverse(
            "adverse_joint_dir_and_root_substitution",
            {"LARAS_PROOF_DIR": str(d / "joint_sub/lib/lean"), "LARAS_PROOF_ROOT": str(fake_root)},
        )

        # Restored valid control
        out_res = d / "res.elf"
        r_res = subprocess.run(
            [str(LARAS), "build", str(fold_fix), "-o", str(out_res), "--fn", "f", "--args", "10,25", "--opt", "all"],
            capture_output=True, text=True, cwd=str(ROOT),
        )
        rec("restored_valid_opt_all", r_res.returncode == 0 and out_res.is_file(), f"rc={r_res.returncode}")

    summary = f"R07_PROOF_AUTHORITY: passed={passed} failed={failed} total={passed + failed}"
    lines.append(summary)
    print(summary)
    LOG_PATH.parent.mkdir(parents=True, exist_ok=True)
    LOG_PATH.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
