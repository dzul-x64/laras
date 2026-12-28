#!/usr/bin/env python3
"""Consolidated verification runner for Laras std modules and business_sim.

Builds and executes pure Laras checks using the real `laras` CLI binary.
Usage:
    py tools/verify_std.py <laras-cli> <sysroot-dir> [target]
"""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent


def run_build_and_exec(laras: str, sysroot: str, src: Path, target: str, work: Path, name: str) -> None:
    ext = ".exe" if target == "windows-x64" else ".elf"
    out = work / f"{name}{ext}"
    env = os.environ.copy()
    env["LARAS_SYSROOT"] = sysroot
    b = subprocess.run([laras, "build", str(src), str(out), "--target", target], env=env, capture_output=True, text=True)
    if b.returncode != 0:
        raise RuntimeError(f"{name} build failed ({b.returncode}): {b.stderr.strip()}")
    if target == "windows-x64":
        r = subprocess.run([str(out)], capture_output=True)
        if r.returncode != 0:
            raise RuntimeError(f"{name} run failed (exit {r.returncode})")
        print(f"{name}: build=0 run=0")
    else:
        print(f"{name}: build=0 (target={target}, bytes={out.stat().st_size})")


def main() -> int:
    if len(sys.argv) < 3:
        print("usage: verify_std.py <laras-cli> <sysroot-dir> [target]", file=sys.stderr)
        return 2
    laras = sys.argv[1]
    sysroot = sys.argv[2]
    target = sys.argv[3] if len(sys.argv) > 3 else "windows-x64"

    with tempfile.TemporaryDirectory(prefix="laras_verify_std_") as td:
        work = Path(td)
        # 1. Runnable Stage 16 business_sim
        run_build_and_exec(laras, sysroot, ROOT / "examples" / "business_sim", target, work, "business_sim")

        # 2. Syntax/type check all pure std modules by appending a minimal main()
        std_dir = ROOT / "compiler" / "std"
        for mod in sorted(std_dir.glob("*.laras")):
            combined = work / f"check_{mod.stem}.laras"
            combined.write_text(mod.read_text(encoding="utf-8") + "\npub fn main() -> u64:\n    return 0\n", encoding="utf-8")
            env = os.environ.copy()
            env["LARAS_SYSROOT"] = sysroot
            c = subprocess.run([laras, "check", str(combined)], env=env, capture_output=True, text=True)
            if c.returncode != 0:
                raise RuntimeError(f"std/{mod.name} check failed ({c.returncode}): {c.stderr.strip()}")
            print(f"std/{mod.name}: check=0")

        # 3. REPL :vars, :type (no-exec), :save/:load, :history, :complete, and full u64 arg passing
        sess = work / "repl_session.laras"
        repl_in = (
            "mut p := 15000\n"
            "mut price_idr: u64 := 15000\n"
            "fn double(x: u64) -> u64: x * 2\n"
            "double(300)\n"
            ":type 1 / 0\n"
            f":save {sess}\n"
            ":history\n"
            ":complete price\n"
            ":reset\n"
            f":load {sess}\n"
            ":vars\n"
            "p + price_idr\n"
            ":quit\n"
        )
        r = subprocess.run([laras, "repl"], input=repl_in, capture_output=True, text=True)
        if (
            r.returncode != 0
            or "600" not in r.stdout
            or "u64" not in r.stdout
            or "price_idr" not in r.stdout
            or "1: mut p := 15000" not in r.stdout
            or "30000" not in r.stdout
        ):
            raise RuntimeError(f"repl smoke failed (rc={r.returncode}): {r.stdout!r} {r.stderr!r}")
        print("repl_smoke: rc=0 (vars/type/save/load/history/complete)")

    print("ALL_CHECKS: PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
