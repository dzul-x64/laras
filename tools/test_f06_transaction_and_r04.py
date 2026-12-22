#!/usr/bin/env python3
"""Adversarial regression suite for F06 (transactional publication) and R04 (memory/unsafe)."""
from __future__ import annotations

import hashlib
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LARAS = ROOT / "compiler/target/release/laras"
FIXTURE = ROOT / "tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.laras"


def sha256_file(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def main() -> int:
    passed = 0
    failed = 0

    def rec(name: str, ok: bool, detail: str = "") -> None:
        nonlocal passed, failed
        tag = "PASS" if ok else "FAIL"
        print(f"[{tag}] {name}: {detail}")
        if ok:
            passed += 1
        else:
            failed += 1

    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        src = d / "prog.laras"
        src.write_text(FIXTURE.read_text(encoding="utf-8"), encoding="utf-8")
        out_elf = d / "out.elf"
        out_rep = d / "out.report"

        # 1. Valid build with report
        r = subprocess.run(
            [str(LARAS), "build", str(src), "-o", str(out_elf), "--report", str(out_rep), "--args", "10,20"],
            capture_output=True, text=True, cwd=str(ROOT),
        )
        rep_txt = out_rep.read_text(encoding="utf-8") if out_rep.is_file() else ""
        rec(
            "valid_build_with_report",
            r.returncode == 0 and out_elf.is_file() and "publish_mode=two_stage_prepare_then_rename" in rep_txt and "cross_path_atomicity_note=" in rep_txt,
            f"rc={r.returncode}",
        )
        orig_elf_sha = sha256_file(out_elf) if out_elf.is_file() else ""
        orig_rep_sha = sha256_file(out_rep) if out_rep.is_file() else ""

        # 2. output == report (must fail closed BEFORE touching existing ELF)
        r = subprocess.run(
            [str(LARAS), "build", str(src), "-o", str(out_elf), "--report", str(out_elf), "--args", "1,2"],
            capture_output=True, text=True, cwd=str(ROOT),
        )
        rec(
            "reject_output_eq_report",
            r.returncode != 0 and sha256_file(out_elf) == orig_elf_sha,
            f"rc={r.returncode} untouched={sha256_file(out_elf) == orig_elf_sha}",
        )

        # 3. output == source (must fail closed BEFORE touching source)
        orig_src_sha = sha256_file(src)
        r = subprocess.run(
            [str(LARAS), "build", str(src), "-o", str(src), "--args", "1,2"],
            capture_output=True, text=True, cwd=str(ROOT),
        )
        rec(
            "reject_output_eq_source",
            r.returncode != 0 and sha256_file(src) == orig_src_sha,
            f"rc={r.returncode} untouched={sha256_file(src) == orig_src_sha}",
        )

        # 4. Symlinked parent alias (output and report point to same real file via symlinked dir)
        link_dir = d / "dir_link"
        os.symlink(d, link_dir)
        r = subprocess.run(
            [str(LARAS), "build", str(src), "-o", str(out_elf), "--report", str(link_dir / "out.elf"), "--args", "1,2"],
            capture_output=True, text=True, cwd=str(ROOT),
        )
        rec(
            "reject_symlink_parent_alias",
            r.returncode != 0 and sha256_file(out_elf) == orig_elf_sha,
            f"rc={r.returncode} untouched={sha256_file(out_elf) == orig_elf_sha}",
        )

        # 5. Hardlink alias (report is a hardlink to out.elf)
        hl_rep = d / "hardlink.report"
        os.link(out_elf, hl_rep)
        r = subprocess.run(
            [str(LARAS), "build", str(src), "-o", str(out_elf), "--report", str(hl_rep), "--args", "1,2"],
            capture_output=True, text=True, cwd=str(ROOT),
        )
        rec(
            "reject_hardlink_alias",
            r.returncode != 0 and sha256_file(out_elf) == orig_elf_sha,
            f"rc={r.returncode} untouched={sha256_file(out_elf) == orig_elf_sha}",
        )
        hl_rep.unlink(missing_ok=True)

        # 6. Report staging failure after ELF staging (read-only report dir) -> old ELF untouched, no leftover stage
        ro_dir = d / "ro_rep"
        ro_dir.mkdir()
        os.chmod(ro_dir, 0o555)
        try:
            r = subprocess.run(
                [str(LARAS), "build", str(src), "-o", str(out_elf), "--report", str(ro_dir / "fail.report"), "--args", "5,6"],
                capture_output=True, text=True, cwd=str(ROOT),
            )
            leftovers = [p.name for p in d.iterdir() if p.name.startswith(".laras_stage_")]
            rec(
                "report_stage_failure_preserves_elf_and_cleans_stage",
                r.returncode != 0 and sha256_file(out_elf) == orig_elf_sha and len(leftovers) == 0,
                f"rc={r.returncode} untouched={sha256_file(out_elf) == orig_elf_sha} leftovers={leftovers}",
            )
        finally:
            os.chmod(ro_dir, 0o755)

        # 7. --gen-dir atomic generation pointer
        gen_dir = d / "gens"
        r = subprocess.run(
            [str(LARAS), "build", str(src), "-o", str(out_elf), "--report", str(out_rep), "--gen-dir", str(gen_dir), "--args", "10,20"],
            capture_output=True, text=True, cwd=str(ROOT),
        )
        cur = gen_dir / "current"
        rec(
            "gen_dir_atomic_pointer",
            r.returncode == 0 and cur.is_symlink() and (cur / "app.elf").is_file() and (cur / "build.report").is_file(),
            f"rc={r.returncode} cur_is_symlink={cur.is_symlink()}",
        )

        # 8. Restored valid build
        r = subprocess.run(
            [str(LARAS), "build", str(src), "-o", str(out_elf), "--report", str(out_rep), "--args", "10,20"],
            capture_output=True, text=True, cwd=str(ROOT),
        )
        rec(
            "restored_valid_build",
            r.returncode == 0 and sha256_file(out_elf) == orig_elf_sha and sha256_file(out_rep) == orig_rep_sha,
            f"rc={r.returncode}",
        )

    # 9. R04 memory & unsafe_check crate tests
    r_mem = subprocess.run(
        ["cargo", "test", "--offline", "--manifest-path", str(ROOT / "compiler/Cargo.toml"), "-p", "laras-memory", "-p", "laras-unsafe-check"],
        capture_output=True, text=True,
    )
    rec("r04_memory_and_unsafe_check_tests", r_mem.returncode == 0, f"rc={r_mem.returncode}")

    print(f"F06_TX_AND_R04_TEST: passed={passed} failed={failed} total={passed + failed}")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
