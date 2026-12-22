# E1 bootstrap compiler (subset)

Status: **PARTIAL** for the full language. S is a compiler written in LARAS
(profile 0.5) that reads LARAS source on stdin and writes a static Linux
x86-64 ELF to stdout. For its own subset it now reaches a local self-hosting
fixed point: with the sysroot directory as argv[1], C1(S) and C2(S) both
succeed and C2 == C3.

## Build and run (seed Rust driver)

```
cargo build --locked --release --manifest-path compiler/Cargo.toml -p laras-cli --bin laras
laras build-project bootstrap/E1/laras.mod --sysroot compiler/sysroot/linux -o <out>/c1
<out>/c1 compiler/sysroot/linux < bootstrap/E1/src/app/main.laras > <out>/c2
<out>/c2 compiler/sysroot/linux < bootstrap/E1/src/app/main.laras > <out>/c3
cmp <out>/c2 <out>/c3
```

The compiler opens `<sysroot>/linux.laras` itself (via `linux.open_path`); no
pre-opened fd 3 is needed. `laras.lock` is per-environment (compiler/ld
hashes) and is not committed.

With more arguments the same binary is a driver:

```
<out>/c2 compiler/sysroot/linux new   myapp
<out>/c2 compiler/sysroot/linux check hello.laras
<out>/c2 compiler/sysroot/linux build hello.laras target/hello
<out>/c2 compiler/sysroot/linux run   hello.laras target/hello
<out>/c2 compiler/sysroot/linux hello.laras target/hello   # legacy: run
```

`new` creates `myapp/laras.mod`, `myapp/src/app/main.laras` (a starter that
prints `Hello, LARAS!`) and the `src/app` directories; `check` compiles without
writing or running anything, `build` writes the executable, `run` writes it and
executes it. The self-hosted driver does not write a `laras.lock`: it takes the
sysroot explicitly and compiles the source it is given.

`tools/package-selfhosted.sh <driver> <prefix>` assembles a product prefix
with `<prefix>/bin/laras` and `<prefix>/share/laras/sysroot/linux`.

The product chain needs no Rust once the seed exists: the seed builds L1,
L1 builds L2 and L2 builds L3 from the same source. `L2 == L3` is the
deterministic check and `L2 <sysroot> hello.laras out` builds and runs a
program. This was executed with `env -i PATH=/usr/bin:/bin` (no cargo or
rustc reachable) and produced three identical binaries.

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
- function labels grow upward from 0 while branch labels grow downward from
  `MAXLBL`, so a lazily registered function cannot collide with a branch
  label; `p_call` keeps the callee module while lowering argument expressions
  that contain nested calls
- one RX segment plus one zero-filled RW page for the process argc/argv
  globals used by the trusted linux module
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

Heap owners carry their own length: `linux.alloc` returns the pair (mapping
address, requested length) and `linux.bytes`, `linux.free` consume that pair.
Nested owners therefore keep their own lengths, `free` unmaps exactly the
original address and length, and non-LIFO release order is safe. A failed
allocation does not disturb existing owners.

## One Linux authority (F08-05)

The compiler reads the trusted library `<sysroot>/linux.laras` from the
sysroot directory passed as argv[1] (`linux.open_path`, AT_FDCWD, read-only)
into the upper half of its source arena and compiles it with the same lexer,
parser, resolver, type checks and emitter as the application source. Module identity follows the source region, so `linux`
definitions and application definitions with the same spelling stay distinct;
`machine.*` calls are accepted only while lowering the trusted module. The
name-dispatched `p_linux` bridge and its `linux_returns_result` helper are
gone: `linux.read`, `linux.write_all`, `linux.arg`, `linux.alloc`,
`linux.bytes`, `linux.free`, `linux.open_read`, `linux.close` and the rest are
ordinary resolved calls whose bodies come from `linux.laras`. The only
backend-specific code is the authorized `machine` primitive set (syscall with
six Linux arguments, argc/argv, byte loads, slices, handles, Result
constructors, heap pairs and wrapping subtraction).

The loader declares `fs_read` and `args` in `laras.mod`, rejects a missing,
unreadable or truncated library before any ELF byte is written, probes one byte
past the exact capacity limit, and closes the file exactly once on every path.
`trace.map`/`fs_create` is not needed by this compiler and is not requested.

## Evidence (C1 built by the seed)

- `authority/boot/cases.tsv`: 12/12 - every positive (echo 002aff/exit 3,
  short 19, trap SIGILL) and all four negatives with NAME/WRITE/TYPE/RESULT.
- `local/` ladder: 11/13 under the strict match rule - index, load, store,
  subslice, three_pairs, late_bool, legal_arg, echo2, eof and heap pass; drop
  is rejected as RESULT. invalid_receiver is rejected as NAME (the intended
  module cause is not yet spelled out) and invalid_arity is rejected with an
  internal bootstrap code instead of a signature diagnosis.
- probes: early.laras, late.laras and owners.laras all exit 47 under C1 and C2.
  The owners syscall trace pairs mmap 8193 -> munmap 8193 and mmap 4097 ->
  munmap 4097, each exactly once with rc 0; a three-owner probe frees out of
  LIFO order; a failed second allocation still releases the first owner.
- F08-05 variants (historical, before the sysroot argument; fd 3 pointed at a scratch copy): legal_arg
  exits 2 with the original library, 37 with `arg` returning
  `machine.err(37)`, and 2 with the `write_all` variant; echo exits 3, 3 and
  4 while writing 002aff in all three. C2 discriminates identically.
- self chain: C1(S) and C2(S) both produce a complete ELF and cmp C2 C3 is
  equal (local fixed point, not an official replay).

## Driver mode (v0.11)

`main` has two modes. With `argc < 4` it compiles stdin to stdout (the fixed
point procedure above). With `argc >= 4` it is a driver:
`argv[1]` is the sysroot, `argv[2]` the source file and `argv[3]` the output
executable. It reads the source, compiles it, writes the executable and runs
it through `linux.run` (fork, execve with an empty environment, wait4),
returning the child's exit code (128 + signal when it was killed).

Every privileged operation stays inside the trusted module: the app uses
`linux.open_path`, `linux.create_exec`, `linux.run`, `linux.arg` and
`linux.len`; `machine.*` is never reachable from app code.

**Buffer obligations** (driver reads and writes):

- Read loops keep `done <= SRC_CAP` as their invariant and slice
  `src[done .. done + (SRC_CAP - done)]`; Linux `read` returns at most the
  requested count, so the length stays `<= capacity - offset`.
- Path regions start at `P_PATHB = 88000`, `P_SRCPB = 88256` and
  `P_OUTPB = 88512` in the 90112-byte word arena; paths are capped at 200
  bytes, so the largest write is `88000 + 200 + 12 < 90112`.
- `linux.run` checks `path_off <= len`, `path_len <= len - path_off`, then
  `scratch_len = len - scratch_off >= path_len + 32` before every access,
  and copies bytes one at a time.
- `put` writes each output byte through a bounds-checked index and only then
  advances `M_OPOS`, so `M_OPOS` never exceeds the output capacity.

**Ownership.** Every heap owner is freed on every exit path, and every opened
file is closed exactly once - including the path where writing the executable
fails. The child process inherits nothing linear: `run` waits for it and
decodes only its wait status.

## Remaining closure

Receiver and signature diagnostics are still coarse (`invalid_receiver` is
rejected as NAME and `invalid_arity` with an internal bootstrap code), module
visibility is not modeled, and aggregate returns beyond slice, HeapOwner and
Result payloads are not implemented. Every function of the trusted module is
lowered, not only the reachable closure.

## Blocked gates

B2-B5 need two independent roots, an independently trusted T for DDC, a
reviewer and observed ELF execution; none are available here. B1 (full
962-stage replay of the Rust driver) is an independent-reviewer obligation.

## Checked addition rule (v0.9.x)

**Claim.** For `p_add` over two `u64` operands and successful emission: if
the mathematical sum `s = a + b` is below `2^64`, the emitted code leaves
`s` in `rax`; if `s >= 2^64`, the code traps before the truncated result can
be consumed.

**Domain and assumptions.** `a` and `b` are `u64`; the left operand is in
`rax` and the right operand in `rcx` when `e_add` runs; x86-64 `ADD` sets CF
on the carry out of bit 63; `JNC` is a rel8 branch; `UD2` raises SIGILL with
the default terminate action, and E1 installs no SIGILL handler.

**Path.** `p_add` (src/app/main.laras) -> `e_add` -> `ep`/`put` and
`e_trap_jnc`.

- `e_add` emits `C80148` for 3 bytes. `put` writes the low byte first, so
  the bytes are `48 01 C8`: REX.W, `ADD r/m64, r64`, ModRM `11 001 000`
  (`reg=rcx`, `rm=rax`), i.e. `add rax, rcx`. CF is the unsigned carry.
- `e_trap_jnc` emits `73 02` (`jnc +2`, skipping the next two bytes) then
  `0F 0B` (`ud2`).
- `put` reaches `out[q]` through a bounds-checked slice access and
  `M_OPOS` advances only for the bytes written, so a full output buffer
  traps instead of silently dropping an instruction.

**Invariant.** After `add`, `rax = s mod 2^64` and `CF = 1` iff
`s >= 2^64`. For `s < 2^64` the branch skips `ud2` and `rax = s`. For
`s >= 2^64` `ud2` executes and the truncated `rax` is never observed. The
guard is inline in the instruction stream, so ignoring the return value of
`e_add` cannot remove it.

**Status.** Manual derivation against the emitted bytes; no machine check is
available, so machine-checked status is `Unknown`. The exact gap:
`compiler/crates/semantic/src/vcgen.rs` checks contracts over the Rust
compiler's `TypedModule` and does not model the E1 byte emitter, the x86-64
ISA or Linux signal delivery. The ISA semantics of `ADD`/`JNC`/`UD2`, the
`put` bounds check emitted by E1 itself, and the seed compiler remain in the
trusted computing base. The product observation (C2 == C3 and a running
starter) is evidence of build stability, not of this rule.

**Checked operations used by the product (v0.12).** E1 performs no
optimisation that could remove a guard, so every checked operation keeps its
guard on every emission path. The emitted sequences and the invariant each
one maintains:

| Op | Bytes | Guard | Invariant |
|---|---|---|---|
| `+` | `add rax, rcx` | `jnc +2; ud2` | CF = 1 iff the sum exceeded 64 bits |
| `-` | `sub rcx, rax` | `jnc +2; ud2` | CF = 1 iff `left < right`; result copied after the guard |
| `*` | `mul rcx` | `test rdx, rdx; je +2; ud2` | the high half is non-zero iff the product exceeded 64 bits |
| `/`, `%` | `xchg rax, rcx; test rcx, rcx; jne +2; ud2; xor rdx, rdx; div rcx` | divisor test | the divisor is non-zero before `div`; the quotient/remainder are exact |

Machine-checked status for all four is `Unknown` for the same reason as the
addition rule: `vcgen.rs` does not model the E1 emitter or the x86-64 ISA.
