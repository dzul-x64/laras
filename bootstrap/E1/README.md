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

- top-level `fn`/`pub fn`, scalar params (`u64`, `bool`), `-> u64` returns
- locals (`x :=`, `x: T :=`, `mut x :=`), assignment, shadow-free lookup
- `if` / `else if` / `else`, `while`, `break`, `continue`, early `return`
- `+ - * / %`, comparisons, `and`/`or` short circuit, `& | ^ << >>`,
  unary `-`, `not`, `as`, calls with up to 6 words of arguments
- checked arithmetic with `UD2` traps, static ELF64 writer with one RX
  segment, entry at `main`, exit through `syscall 60`

S is built by the seed as C1 and compiles straight-line programs and simple
branches correctly (verified: `return 42`, `return 1 + 2`, `if/else`).

## Not implemented (blocks self-hosting)

- `Result` construction/matching, `slice`, arrays and indexing on slices,
  `match`, `import linux` beyond S's own entry prelude, casts to `u8`
  tables, string/identifier tables beyond the fixed state array.
- S's own source therefore uses constructs S cannot compile; C1 cannot
  produce C2/C3.
- u64 literals above the signed-overflow threshold (e.g.
  `18446744073709551615`) trap in the checked-multiply accumulator of the
  lexer under the current seed.

## Known seed observations (outside F07-01 scope)

- A `bool`-returning call is lowered as a U64 value in the v0.5 pipeline
  (`compiler/crates/cli/src/v05.rs`), so boolean helpers are written to
  return `0/1` here.
- The seed rejects some patterns combining `%`, an early `if` return and a
  slice parameter; reduced probes are recorded with the F07-01 evidence.

## Blocked gates

B2-B5 need two independent roots, an independently trusted T for DDC, a
reviewer and observed ELF execution; none are available in this
environment. B1 (full 962-stage replay of the Rust driver) is likewise an
independent-reviewer obligation. No convergence or DDC claim is made.
