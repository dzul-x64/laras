#!/usr/bin/env python3
"""Build the unified `laras` product binary from Laras source using the sealed E1 compiler.

Zero Rust/Cargo required. Uses:
  1. Sealed E1 compiler (`seed.exe` on Windows, `native2` on Linux) `emit-c`
  2. Explicit C linkage against `laras_host.c` (pure OS syscalls 401..415)
  3. Compiles with host C11 compiler (`clang` on Windows, `gcc` on Linux)
"""
import argparse
import os
import subprocess
import sys

def wire_host_linkage(c_path: str) -> None:
    with open(c_path, "r", encoding="utf-8") as f:
        src = f.read()
    # Declare external l_host_op symbol and route sealed-E1 virtual ops 401..419 to it.
    decl = "extern uint64_t l_host_op(uint64_t n, uint64_t a1, uint64_t a2, uint64_t a3);\n"
    marker = "static inline uint64_t l_syscall("
    if marker not in src:
        raise RuntimeError("Could not locate l_syscall in generated C")
    win_anchor = "if(n==400){return l_run_cmd_w((const char*)(uintptr_t)a1);}"
    lin_anchor = "if(n==400){uint64_t pid="
    src = src.replace(
        win_anchor,
        win_anchor + "if(n>=401&&n<=419){return l_host_op(n,a1,a2,a3);}",
    )
    src = src.replace(
        lin_anchor,
        "if(n>=401&&n<=419){return l_host_op(n,a1,a2,a3);}" + lin_anchor,
    )
    src = src.replace(marker, decl + marker)
    with open(c_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(src)

def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--e1", required=True, help="Path to sealed E1 compiler executable")
    ap.add_argument("--sysroot", required=True, help="Path to compiler/sysroot/linux")
    ap.add_argument("--src", required=True, help="Path to laras.laras")
    ap.add_argument("--out", required=True, help="Output executable path")
    ap.add_argument("--cc", required=True, help="Host C compiler (clang or gcc)")
    ap.add_argument("--work", required=True, help="Working directory for intermediate C")
    args = ap.parse_args()

    os.makedirs(args.work, exist_ok=True)
    host_c = os.path.join(os.path.dirname(os.path.abspath(__file__)), "laras_host.c")
    gen_c = os.path.join(args.work, "laras_cli_gen.c")

    r = subprocess.run([args.e1, args.sysroot, "emit-c", args.src, gen_c], capture_output=True, text=True)
    if r.returncode != 0:
        sys.stderr.write(f"emit-c failed rc={r.returncode}:\n{r.stderr}\n{r.stdout}\n")
        return r.returncode

    wire_host_linkage(gen_c)

    cmd = [args.cc, "-std=gnu11", "-O2", "-o", args.out, gen_c, host_c]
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
