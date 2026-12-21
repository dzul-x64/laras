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
- one RX segment plus one zero-filled RW page for the heap-owner registry
- semantic stderr `PROJECT_ERR NAME|WRITE|TYPE|RESULT: ...`

## Function identity and types (F08-04)

Function signatures are registered in a signature pre-pass before any body is
lowered. A function is identified by its stable symbol slot, not by its machine
label; branch labels and function labels use the same counter but a branch no
longer consumes a signature slot. Call sites read the return type and the
physical parameter words from that table, and reject an undefined callee or a
mismatched arity. Forward calls see the declared signature. Conditions of
`if`, `while`, `and` and `or` must have type bool.

## Heap owners (F08-06)

`linux.alloc` records the pair (mapping address, requested length) in a
registry in the RW page; `linux.bytes` and `linux.free` look the owner up by its
handle. Nested owners therefore keep their own lengths, `free` unmaps exactly
the original address and length, and non-LIFO release order is safe. A failed
allocation does not disturb existing owners.

## Evidence (C1 built by the seed)

- `authority/boot/cases.tsv`: 12/12 - every positive (echo 002aff/exit 3,
  short 19, trap SIGILL) and all four negatives with NAME/WRITE/TYPE/RESULT.
- `local/` ladder: 13/13 by the probe rules - index, load, store, subslice,
  three_pairs, late_bool, legal_arg, echo2, eof and heap pass; drop is
  rejected as RESULT. invalid_receiver is rejected as NAME (the intended
  module cause is not yet spelled out) and invalid_arity is rejected with an
  internal bootstrap code instead of a signature diagnosis.
- probes: early.hova, late.hova and owners.hova all exit 47 under C1 and C2.
  The owners syscall trace pairs mmap 8193 -> munmap 8193 and mmap 4097 ->
  munmap 4097, each exactly once with rc 0; a three-owner probe frees out of
  LIFO order; a failed second allocation still releases the first owner.

## Not self-hosting yet

C1(S) and C2(S) now both produce a complete ELF; C2 and C3 are byte-identical
for S. Remaining closure: the trusted `linux` module is still lowered by a
name-dispatched machine bridge instead of compiling
`compiler/sysroot/linux/linux.hova` through the same HOVA path (F08-05), plus
precise receiver/signature resolution and sret/multi-word aggregate returns.

## Blocked gates

B2-B5 need two independent roots, an independently trusted T for DDC, a
reviewer and observed ELF execution; none are available here. B1 (full
962-stage replay of the Rust driver) is an independent-reviewer obligation.
