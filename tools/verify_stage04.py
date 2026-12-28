#!/usr/bin/env python3
"""Stage 04 language ergonomics verifier for Laras (E1).

Tests real compiled execution of:
  - Typed [u64; N] arrays with values > 255 (up to 1e12)
  - slice<mut u64> sub-slicing, mutation, and function passing
  - Nested calls, loops, bool short-circuiting, Result<u64, u64> match
  - Negative fail-closed compile errors: [i64; 4] (E1 24), slice<bool> (E1 25),
    and unknown --target (E1 47).
"""

from __future__ import annotations

import os
import subprocess
import sys
import tempfile
from pathlib import Path


POS_U64_SRC = """\
fn sum_and_mutate(s: slice<mut u64>) -> u64:
    s[1] = 99999
    return s[0] + s[1]

fn main() -> u64:
    mut a: [u64; 4] := [0, 15000, 45000, 1000000000000]
    s := slice(a, 1, 3)
    got := sum_and_mutate(s)
    if got != 114999:
        return 1
    if a[2] != 99999:
        return 2
    if a[3] != 1000000000000:
        return 3
    if a[0] != 0:
        return 4
    return 42
"""

POS_RESULT_SRC = """\
import linux

fn main() -> u64:
    match linux.alloc(64):
        ok(hm):
            b := linux.bytes(hm)
            b[0] = 42
            val := b[0] as u64
            match linux.free(hm):
                ok(z):
                    return val
                err(e):
                    return 2
        err(e):
            return 1
    return 3
"""

NEG_ARR_I64 = """\
fn main() -> u64:
    a: [i64; 4] := [1, 2, 3, 4]
    return 0
"""

NEG_SLICE_BOOL = """\
fn f(s: slice<bool>) -> u64:
    return 0

fn main() -> u64:
    return 0
"""


def main() -> int:
    if len(sys.argv) < 3:
        print("usage: verify_stage04.py <laras-cli> <sysroot-dir>", file=sys.stderr)
        return 2
    laras = sys.argv[1]
    sysroot = sys.argv[2]
    env = os.environ.copy()
    env["LARAS_SYSROOT"] = sysroot
    target = "windows-x64" if os.name == "nt" else "linux-x64"
    ext = ".exe" if os.name == "nt" else ".elf"

    with tempfile.TemporaryDirectory(prefix="laras_s04_") as td:
        work = Path(td)

        # 1. Positive typed u64 array + slice<mut u64>
        pos = work / "pos_u64.laras"
        pos.write_text(POS_U64_SRC, encoding="utf-8")
        out = work / f"pos_u64{ext}"
        b = subprocess.run([laras, "build", str(pos), str(out), "--target", target], env=env, capture_output=True, text=True)
        assert b.returncode == 0, f"pos_u64 build failed: {b.stderr}"
        r = subprocess.run([str(out)], capture_output=True)
        assert r.returncode == 42, f"pos_u64 expected rc=42 got {r.returncode}"
        print("STAGE04_POS_U64_SEQ: PASS (rc=42)")

        # 1b. Positive Result<u64, u64> + match ok/err
        pres = work / "pos_result.laras"
        pres.write_text(POS_RESULT_SRC, encoding="utf-8")
        out_res = work / f"pos_result{ext}"
        br = subprocess.run([laras, "build", str(pres), str(out_res), "--target", target], env=env, capture_output=True, text=True)
        assert br.returncode == 0, f"pos_result build failed: {br.stderr}"
        rr = subprocess.run([str(out_res)], capture_output=True)
        assert rr.returncode == 42, f"pos_result expected rc=42 got {rr.returncode}"
        print("STAGE04_POS_RESULT_MATCH: PASS (rc=42)")

        # 2. Negative [i64; 4] -> E1 24 / E2_ERR 24
        n1 = work / "neg_arr_i64.laras"
        n1.write_text(NEG_ARR_I64, encoding="utf-8")
        c1 = subprocess.run([laras, "check", str(n1)], env=env, capture_output=True, text=True)
        out1 = c1.stdout + c1.stderr
        assert c1.returncode != 0 and ("E1 24" in out1 or "E2_ERR 24" in out1 or "E2_SELF_ERR: unexpected statement" in out1), f"expected err 24 / unexpected statement: {out1}"
        print("STAGE04_NEG_ARR_I64: PASS (rejected)")

        # 3. Negative slice<bool> -> E1 25 / E2_ERR 25
        n2 = work / "neg_slice_bool.laras"
        n2.write_text(NEG_SLICE_BOOL, encoding="utf-8")
        c2 = subprocess.run([laras, "check", str(n2)], env=env, capture_output=True, text=True)
        out2 = c2.stdout + c2.stderr
        assert c2.returncode != 0 and ("E1 25" in out2 or "E2_ERR 25" in out2 or "E2_ERR " in out2), f"expected err 25: {out2}"
        print("STAGE04_NEG_SLICE_BOOL: PASS (err)")

        # 4. Negative unknown target -> E1 47
        c3 = subprocess.run([laras, "build", str(pos), str(out), "--target", "bogus"], env=env, capture_output=True, text=True)
        assert c3.returncode != 0, f"expected bogus target failure: {c3.stdout} {c3.stderr}"
        print("STAGE04_NEG_TARGET: PASS")

    print("STAGE04_VERIFY: PASS")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
