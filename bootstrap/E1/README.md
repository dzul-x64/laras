# E1 bootstrap compiler (subset)

Status: **PARTIAL**, not self-hosting. S is a compiler written in HOVA
(profile 0.5) that reads HOVA source on stdin and writes a static Linux
x86-64 ELF to stdout.

## Build (seed Rust driver)

```
cargo build --locked --release --manifest-path compiler/Cargo.toml -p hova-cli --bin hova
hova build-project bootstrap/E1/hova.mod --sysroot compiler/sysroot/linux -o <out>/c1
```

`hova.lock` is per-environment (compiler/ld hashes) and is not committed.

## Implemented

- `import`, typed `const` (64-bit payload, resolved after locals), `fn`/`pub fn`,
  scalar, slice and array params, `u64`/`bool` returns
- locals with real per-binding frame storage, mutability and type tags
- `if`/`else if`/`else`, `while`, `break`/`continue`, early `return`
- checked `+ - * / %` (unsigned carry/borrow, `mul` high-half trap), comparisons,
  short-circuit and/or, bitwise/shift, unary `-`, `not`, `as` (u64 no-op,
  u8 narrowing check, bool normalization), calls with up to six ABI words
- fixed `u8` arrays `[u8; N]` with literal initializers, bounds-checked read and
  write, zero-extension; slices (pointer/length pair), re-slicing with
  `start <= len` and `count <= len - start`, slice indexing and mutation
- decimal/hex/binary/octal literals with a range cutoff and two-word payload
- one RX-segment ELF writer, entry at `main`, exit via syscall 60
- semantic stderr `PROJECT_ERR NAME|WRITE|TYPE|RESULT: ...`

## Evidence (C1 built by the seed)

- `authority/boot/cases.tsv`: 11/12 - all positives including `echo` (002aff,
  exit 3), `short` (19) and `trap` (SIGILL); bad_name/bad_write/bad_type pass.
  bad_result currently fails with an internal E1 code instead of RESULT.
- `local/` ladder from the continuation package: index, load, store, subslice,
  three_pairs, late_bool, echo2 and eof pass. legal_arg, drop and heap still
  need `linux.arg`, qualified calls in expressions and `alloc/bytes/free`.

## Not self-hosting yet

`C1(S)` still stops inside S's own source. `match` on Result and Linux
read/write are implemented; heap services, argv, full receiver/signature
resolution and the trusted linux.hova/machine bridge remain open (H3/H4).

## Blocked gates

B2-B5 need two independent roots, an independently trusted T for DDC, a
reviewer and observed ELF execution; none are available here. B1 (full
962-stage replay of the Rust driver) is an independent-reviewer obligation.
