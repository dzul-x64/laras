#!/usr/bin/env python3
"""Build the unified `laras` product binary (or `laras-lsp`) from Laras source using self-hosted E2 (`G2`).

Zero Rust/Cargo and zero sealed E1 required. Uses:
  1. Self-hosted E2 compiler (`e2` / `e2.exe`) `emit-c`
  2. Explicit C linkage against `laras_host.c` (pure OS syscalls 401..419)
  3. Compiles with host C11 compiler (`clang` or `gcc`)
"""
import argparse
import os
import subprocess
import sys

def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--e2", required=True, help="Path to self-hosted E2 (G2) compiler executable")
    ap.add_argument("--src", required=True, help="Path to laras.laras (or laras_lsp/main.laras)")
    ap.add_argument("--out", required=True, help="Output executable path")
    ap.add_argument("--cc", required=True, help="Host C compiler (clang or gcc)")
    ap.add_argument("--work", required=True, help="Working directory for intermediate C")
    args = ap.parse_args()

    os.makedirs(args.work, exist_ok=True)
    host_c = os.path.join(os.path.dirname(os.path.abspath(__file__)), "laras_host.c")
    gen_c = os.path.join(args.work, "laras_cli_gen.c")

    r = subprocess.run([args.e2, "emit-c", args.src, gen_c], capture_output=True, text=True)
    if r.returncode != 0:
        sys.stderr.write(f"emit-c failed rc={r.returncode}:\n{r.stderr}\n{r.stdout}\n")
        return r.returncode

    cmd = [args.cc, "-std=gnu11", "-O2", "-w", "-o", args.out, gen_c, host_c]
    if os.name == "nt":
        cmd.insert(3, "-Wl,--no-insert-timestamp")
    r2 = subprocess.run(cmd, capture_output=True, text=True)
    if r2.returncode != 0:
        sys.stderr.write(f"C compile failed rc={r2.returncode}:\n{r2.stderr}\n{r2.stdout}\n")
        return r2.returncode
    print(f"BUILT: {args.out} ({os.path.getsize(args.out)} bytes)")
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
