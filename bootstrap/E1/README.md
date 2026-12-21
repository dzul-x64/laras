# E1 bootstrap compiler (subset)

Status: **PARTIAL / BLOCKED**, not self-hosting. S is a compiler written in
HOVA (profile 0.5) that reads HOVA source on stdin and writes a static Linux
x86-64 ELF to stdout.

## Build (seed Rust driver)

```
cargo build --locked --release --manifest-path compiler/Cargo.toml -p hova-cli --bin hova
hova build-project bootstrap/E1/hova.mod --sysroot compiler/sysroot/linux -o <out>/c1
```

`hova.lock` is per-environment (compiler/ld hashes) and is not committed.

## Implemented

- `import`, `const NAME: T = VALUE` (u64, 64-bit payload, resolved in
  expressions), `fn`/`pub fn`, scalar/slice params, `u64`/`bool` returns
- locals, assignment with mutability check, if/else if/else, while,
  break/continue, early return
- `+ - * / %` with unsigned carry/borrow and `mul` traps, comparisons,
  short-circuit and/or, bitwise/shift, unary `-`, `not`, `as`, calls
- decimal/hex/binary/octal literals with a range cutoff and a two-word token
  payload; no wrap or saturation
- one RX-segment ELF writer, entry at `main`, exit via syscall 60
- semantic stderr lines `PROJECT_ERR NAME|WRITE|TYPE|RESULT: ...` for the
  four official negatives; other failures print `PROJECT_ERR E1 err line tok`
  as a bootstrap diagnostic

## Local corpus (boot/cases.tsv, C1 built by the seed)

11/12: all seven scalar positives (including `short` exit 19 and `trap`
SIGILL at the intended `ud2` after unsigned carry) and all four negatives.
`echo` needs arrays, slices, Result/match and Linux call codegen.

## Not self-hosting yet

`C1(S)` stops at the first function using array/slice indexing (`mg`):
array/slice storage and indexing, Result tag/payload with match, multi-word
call arguments, and linux.hova/machine bridge compilation are still missing.
C2 and C3 do not exist, so no convergence is claimed.

## Blocked gates

B2-B5 need two independent roots, an independently trusted T for DDC, a
reviewer and observed ELF execution; none are available here. B1 (full
962-stage replay of the Rust driver) is an independent-reviewer obligation.
