"""Portable pointer-cast test for the C snapshot generators (v0.15/F05).

The generated C is compiled on hosts where `long` is 32 bits (Windows x64
LLP64) as well as 64 bits (Linux LP64). Pointer-to-u64 casts through
`unsigned long` therefore truncate on Windows (observed: 123 clang
int-to-pointer-cast warnings when compiling snapshot.c with LLVM-MinGW).
Templates must cast through uintptr_t, the prelude must assert the widths
it relies on, and snapshot metadata must not claim a 64-bit `long`.

Since F01 the primary emitter is the Laras E1 emit-c mode (bootstrap/E1):
its emitted prelude text is packed, so this pattern test can only check
ownership markers in the E1 source. The behavioral proof is running the
compiler's own emit-c output through a C compiler (see ledger/bootstrap
acceptance); this test guards against regressions of the named shapes.

Run: py tools/test_cgen_portable_casts.py   (exit 0 = pass)
"""
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
CGEN = ROOT / "compiler/crates/cgen/src/lib.rs"
CLI = ROOT / "compiler/crates/cli/src/v05.rs"
E1 = ROOT / "bootstrap/E1/src/app/main.laras"


def main():
    failures = []
    cgen = CGEN.read_text(encoding="utf-8")
    cli = CLI.read_text(encoding="utf-8")

    if "(unsigned long)" in cgen:
        failures.append("cgen templates still cast pointers through `unsigned long`")
    if cgen.count("(uintptr_t)") < 5:
        failures.append("cgen templates must cast pointers through uintptr_t "
                        "(AddrOfLocal, AddrOfGlobal, entry argv, l_load, l_store)")
    if "_Static_assert(sizeof(u64) == 8" not in cgen:
        failures.append("C prelude must static-assert sizeof(u64) == 8")
    if "_Static_assert(sizeof(uintptr_t) == 8" not in cgen:
        failures.append("C prelude must static-assert sizeof(uintptr_t) == 8")
    if "long_bits" in cli:
        failures.append("emit-c metadata template still claims long_bits "
                        "(long is 32-bit on Windows LLP64)")

    # F01 ownership: the Laras E1 emitter must carry the portable-cast
    # machinery (packed prelude chunks; the literal text never appears
    # in the E1 source, so check the packed constants and helpers).
    e1 = E1.read_text(encoding="utf-8")
    if "M_EMITC" not in e1 or "cuweak_cast" not in e1:
        failures.append("E1 source lost its emit-c machinery (M_EMITC/cuweak_cast)")
    if "32774742669358376" not in e1:
        failures.append("E1 emitter lost the (uintptr_t) prelude chunk")
    if "7809632576447143788" not in e1:
        failures.append("E1 emitter lost the l_syscall prelude chunk")
    if "(unsigned long)" in e1:
        failures.append("E1 source contains a literal (unsigned long) cast")

    if failures:
        print("FAIL cgen portable casts:")
        for f in failures:
            print(f"  - {f}")
        return 1
    print("PASS cgen portable casts: uintptr_t templates, width asserts, no long_bits claim")
    return 0


if __name__ == "__main__":
    sys.exit(main())
