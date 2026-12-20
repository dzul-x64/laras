#!/usr/bin/env python3
"""R10 bootstrap closure & LSS-09 hygiene audit (full HOVA-self-host closure OPEN/UNPROVEN)."""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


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

    # 1. Zero external Cargo dependencies in compiler/
    r_tree = subprocess.run(
        ["cargo", "tree", "--offline", "--manifest-path", str(ROOT / "compiler/Cargo.toml"), "-e", "normal", "--depth", "1"],
        capture_output=True, text=True,
    )
    ext_deps = [
        ln for ln in r_tree.stdout.splitlines()
        if ln.strip() and "v0.1.0" not in ln and "(/home/" not in ln and "hova-" not in ln
    ]
    rec("lss09_zero_external_cargo_deps", r_tree.returncode == 0 and len(ext_deps) == 0, f"rc={r_tree.returncode} ext={len(ext_deps)}")

    # 2. All library crates in compiler/crates/* (except cli) have #![no_std] and zero unsafe
    crates_dir = ROOT / "compiler/crates"
    lib_crates = sorted(p for p in crates_dir.iterdir() if p.is_dir() and p.name != "cli")
    missing_nostd = []
    unsafe_hits = []
    for c in lib_crates:
        lib_rs = c / "src/lib.rs"
        if not lib_rs.is_file() or "#![no_std]" not in lib_rs.read_text(encoding="utf-8"):
            missing_nostd.append(c.name)
        for rs in (c / "src").rglob("*.rs"):
            txt = rs.read_text(encoding="utf-8")
            for idx, line in enumerate(txt.splitlines(), 1):
                stripped = line.strip()
                if stripped.startswith("//"):
                    continue
                if "unsafe " in stripped or "unsafe{" in stripped:
                    unsafe_hits.append(f"{c.name}/{rs.name}:{idx}")
    rec("lss09_lib_crates_no_std", len(missing_nostd) == 0, f"crates={len(lib_crates)} missing={missing_nostd}")
    rec("lss09_lib_crates_zero_unsafe", len(unsafe_hits) == 0, f"hits={unsafe_hits}")

    # 3. Bootstrap whitelist loaded & 4 deferred features strictly denied
    wl = json.loads((ROOT / "evidence/r00_r12_v2/r02_bootstrap_whitelist.json").read_text(encoding="utf-8"))
    rec("bootstrap_whitelist_18_items", wl.get("total_items") == 18 and len(wl.get("denied_deferred", [])) == 4, f"items={wl.get('total_items')}")

    print(f"R10_BOOTSTRAP_AUDIT: passed={passed} failed={failed} total={passed + failed} (full_hova_compiler_closure=UNPROVEN)")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
