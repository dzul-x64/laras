#!/usr/bin/env python3
"""Stage 13 native benchmark & footprint harness for Laras.

Measures real wall-clock compile time, runtime execution time, and binary size
using the actual `laras` CLI binary on the current host (no mocks, no WSL).
Usage:
    py tools/bench_laras.py <laras-cli> <sysroot-dir>
"""

from __future__ import annotations

import os
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path


ROOT = Path(__file__).resolve().parent.parent


def time_cmd(cmd: list[str], env: dict[str, str], runs: int = 5) -> tuple[float, float, int]:
    times: list[float] = []
    last_rc = 0
    for _ in range(runs):
        t0 = time.perf_counter()
        r = subprocess.run(cmd, env=env, capture_output=True)
        dt = (time.perf_counter() - t0) * 1000.0
        last_rc = r.returncode
        if last_rc != 0:
            raise RuntimeError(f"cmd failed rc={last_rc}: {cmd} | {r.stderr.decode(errors='replace').strip()}")
        times.append(dt)
    return statistics.median(times), min(times), last_rc


def main() -> int:
    if len(sys.argv) < 3:
        print("usage: bench_laras.py <laras-cli> <sysroot-dir>", file=sys.stderr)
        return 2
    laras = sys.argv[1]
    sysroot = sys.argv[2]
    env = os.environ.copy()
    env["LARAS_SYSROOT"] = sysroot

    print(f"LARAS_CLI={laras} SIZE_BYTES={Path(laras).stat().st_size}")

    # 1. CLI startup latency
    med, mn, _ = time_cmd([laras, "--version"], env, runs=7)
    print(f"CLI_VERSION_MS: median={med:.2f} min={mn:.2f}")

    with tempfile.TemporaryDirectory(prefix="laras_bench_") as td:
        work = Path(td)
        ext = ".exe" if os.name == "nt" else ".elf"
        target = "windows-x64" if os.name == "nt" else "linux-x64"
        out = work / f"business_sim{ext}"

        # 2. Check & build latency for examples/business_sim
        sim_dir = ROOT / "examples" / "business_sim"
        med_chk, mn_chk, _ = time_cmd([laras, "check", str(sim_dir / "main.laras")], env, runs=5)
        print(f"SIM_CHECK_MS: median={med_chk:.2f} min={mn_chk:.2f}")

        t0 = time.perf_counter()
        b = subprocess.run([laras, "build", str(sim_dir), str(out), "--target", target], env=env, capture_output=True)
        build_ms = (time.perf_counter() - t0) * 1000.0
        if b.returncode != 0:
            raise RuntimeError(f"build failed ({b.returncode}): {b.stderr.decode(errors='replace').strip()}")
        print(f"SIM_BUILD_MS: cold={build_ms:.2f} BIN_BYTES={out.stat().st_size}")

        # 3. Runtime execution latency
        med_run, mn_run, _ = time_cmd([str(out)], env, runs=7)
        print(f"SIM_RUN_MS: median={med_run:.2f} min={mn_run:.2f}")

        # 4. fmt --check latency
        med_fmt, mn_fmt, _ = time_cmd([laras, "fmt", "--check", str(sim_dir / "main.laras")], env, runs=5)
        print(f"SIM_FMT_CHECK_MS: median={med_fmt:.2f} min={mn_fmt:.2f}")

    print("BENCH_LARAS: PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
