# E1 bootstrap compiler (subset)

Status: **PARTIAL / BLOCKED**, not self-hosting. This directory holds S, a
compiler written in HOVA (profile 0.5) that reads HOVA source on stdin and
writes a static Linux x86-64 ELF to stdout.

## Build (seed Rust driver)

```
cargo build --locked --release --manifest-path compiler/Cargo.toml -p hova-cli --bin hova
hova build-project bootstrap/E1/hova.mod \
    --sysroot compiler/sysroot/linux -o <out>/c1
```

`hova.lock` is environment-specific (compiler and ld hashes) and is not
committed; generate it for the chosen seed binary and sysroot before building.

## Implemented subset

- top-level `import`, `fn`/`pub fn`, scalar and slice params, `-> u64`/`bool`
- locals (`x :=`, `x: T :=`, `mut x :=`), assignment with mutability check,
  local lookup by full name identity
- `if` / `else if` / `else`, `while`, `break`, `continue`, early `return`
- `+ - * / %` with unsigned carry/borrow traps, comparisons, `and`/`or`
  short circuit, `& | ^ << >>`, unary `-`, `not`, `as`, calls (up to 6 words)
- 64-bit integer literals (decimal, hex, binary, octal) with a range cutoff
  and a two-word token payload; no wrap or saturation
- checked arithmetic with `UD2` traps, static ELF64 writer with one RX
  segment, entry at `main`, exit through `syscall 60`
- semantic diagnostics on stderr: `PROJECT_ERR NAME|WRITE|TYPE|RESULT: ...`

## Corpus status (boot/cases.tsv, C1 built by the seed)

- 7 scalar positives pass, including `short` (short circuit, exit 19) and
  `trap` (SIGILL at the intended `ud2` after unsigned carry).
- 4 negatives are rejected with the expected category.
- `echo` is not supported yet (arrays, slices, Result/match, Linux calls).

## Not implemented (blocks self-hosting)

- Arrays, slices and re-slicing, `Result` construction/matching, `match`,
  array/slice codegen, multi-word call arguments, compiling the trusted
  `linux.hova` library and the `machine` bridge.
- S's own source therefore uses constructs S cannot compile; C1 cannot
  produce C2/C3. No convergence is claimed.

## Blocked gates

B2-B5 need two independent roots, an independently trusted T for DDC, a
reviewer and observed ELF execution; none are available in this environment.
B1 (full 962-stage replay of the Rust driver) is likewise an
independent-reviewer obligation.
