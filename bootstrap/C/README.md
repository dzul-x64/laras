# C bootstrap snapshot

`snapshot.c` is the canonical C snapshot of the E1 compiler plus the Linux
sysroot, generated from the compiler's own validated MIR by `laras emit-c`.
It is bootstrap material, not part of the daily compiler tree, and **must never
be edited by hand**. `snapshot.c.meta.json` records the source revision, the
SHA-256 of every generator input, their combined input digest, and the C/ABI
assumptions. `pair_pin.txt` and `pair_verify.c` validate the pair strictly
before any seed compilation; do not edit these by hand.

## Offline bootstrap

> **Transition caveat (v0.14):** the shipped `snapshot.c` is still the
> v0.13 Rust-generated pair whose seed has `SRC_CAP=131072` baked in,
> and the current `main.laras` exceeds that. Until a Laras-generated
> snapshot is published (Linux run, see Regeneration below), step 2
> needs the bridge compiler first: build the bridge revision's
> `main.laras` with the shipped seed, then use the bridge binary as
> the builder. `bootstrap.sh` detects the oversize source and names
> this instead of failing inside the seed.

```sh
bootstrap/C/bootstrap.sh [workdir]
```

The script needs only a C compiler, coreutils and Linux x86-64. It never calls
Rust, Cargo, Git or a previous Laras binary. It:

1. compiles `snapshot.c` to a C seed,
2. runs the seed to build the native compiler from
   `bootstrap/E1/src/app/main.laras` with `compiler/sysroot/linux`,
3. has the native compiler rebuild itself and requires the successor to be
   byte-identical,
4. runs the product flow (`new`, `check`, `build`, `run`) from the rebuilt
   compiler and requires the starter to print `Hello, LARAS!`.

Measured on this machine (GCC 14.2.1 and Clang 21.1.8):

| Stage | SHA-256 |
|---|---|
| v0.12 L1 (Rust seed builds E1) | `dfd29399a57483074f9c27a8f337d3b0593c6b36de328fd8095722382870ab79` |
| v0.12 L2 = L3 | `68b939a822c264f25f8e19b01044d4ecf6bcd190460a4e03f81d02126d513eb7` |
| C-bootstrap native1 = native2 | `68b939a822c264f25f8e19b01044d4ecf6bcd190460a4e03f81d02126d513eb7` |

The C-bootstrapped native compiler is byte-identical to the v0.12 fixed point.
The same native1 was reproduced from the C seed built with GCC `-O0`, GCC `-O2`
and Clang `-O3`, so the result does not depend on optimization level or
undefined behaviour.

## Regeneration

### With the Laras emit-c (v0.14, no Rust)

The E1 compiler generates its own C snapshot and canonical metadata:

```sh
laras <sysroot> emit-c bootstrap/E1/src/app/main.laras <out.c> [revision]
```

writes `<out.c>` and `<out.c>.meta.json` with canonical schema
`laras-snapshot-meta/2` (pinned revision, profile, target, logical sysroot
and adaptor, actual input roles/bytes/SHA-256, combined `input_digest`, and
actual output basename/bytes/SHA-256; host provenance is excluded). Identical
outputs are not rewritten (0 destination bytes). On change, both C and
metadata are staged, verified and closed before either destination is touched;
one pair activation exchanges/noreplaces both members and restores the
previous valid pair on any activation failure. An interrupted activation can
only leave a mixed pair on disk, which every consumer rejects: `pair_verify.c`
is compiled by the host C11 compiler as a strict pre-seed check (unique JSON
keys/types/schema, expected pinned revision checked before opening the C
output, actual input bytes/digest, and the exact C bytes to be compiled).
Neither the shipped v0.13 header nor a cache is trusted as authority.
`pair_pin.txt` holds the pinned release identity for the active snapshot pair.

The full self-regeneration chain — old seed builds the bridge
revision, the bridge builds G0 from the frozen sources, G0 writes
C1/M1, a fresh C compiler builds the seed from C1 alone, the seed
builds G1, and G1 regenerates C2/M2 with C1=C2 and M1=M2 — needs a
Linux x86-64 host for the G0 step (the old seed and bridge are Linux
ELF programs, and the source now exceeds the old seed's `SRC_CAP`).
Label capacity: the current source needs the raised `MAXLBL=3072`
layout. The bridge revision (`f83389b`, `MAXLBL=2048`) builds the
layout-bumped source (identical construct count); that compiler
then builds the current source. Do not build the current source
directly with the bridge — it fails with `E1 09` (label capacity).
On Windows, `bootstrap/C/bootstrap.ps1` prepares the seed with an
input fingerprint but the chain remains BLOCKED until a portable
snapshot is published. The shipped `snapshot.c` below is still the
v0.13 Rust-generated pair; publishing a Laras-generated pair
requires that Linux run. The emitted prelude is host-conditional
(Linux syscall or Win32 adaptor selected at C compile time), so one
snapshot serves both hosts once published.

### Historical transition recipe (Rust emit-c)

From the repository root, with the Rust toolchain available:

```sh
cargo build --locked --release --manifest-path compiler/Cargo.toml -p laras-cli --bin laras
rev=$(git rev-parse HEAD)
compiler/target/release/laras emit-c bootstrap/E1/laras.mod \
    --sysroot compiler/sysroot/linux \
    -o bootstrap/C/snapshot.c \
    --meta bootstrap/C/snapshot.c.meta.json \
    --revision "$rev"
sha256sum bootstrap/C/snapshot.c
```

Regeneration is deterministic: the same inputs and the same `--revision` label
produce the same bytes. To verify a snapshot against a tree, regenerate into a
temporary file and `cmp` it with `bootstrap/C/snapshot.c`; the input digest in
the metadata covers every manifest, source and sysroot file. The hash detects
content drift against the trusted reference; it does not by itself prove the
program correct.

## C, ABI and type assumptions

- C11 with GNU extensions (`-std=gnu11`), GCC or Clang on Linux x86-64.
- System V AMD64 calling convention; little-endian.
- `uint64_t` is exactly 64 bits, `int` 32 bits, pointers 64 bits.
- `unsigned __int128` is available (overflow checks).
- Inline `syscall` assembly implements the Linux x86-64 syscall ABI.
- The C runtime provides `main`; all other I/O goes through raw syscalls.
- Laras call arguments use the natural C convention inside the snapshot; the
  snapshot never interoperates with Laras x64 objects at the ABI level.

## Checked arithmetic templates

Every checked MIR operation maps to one C helper in `snapshot.c`. The helpers
compute flags exactly like the MIR reference semantics in
`compiler/crates/mir/src/isa.rs`, using unsigned or `__int128` arithmetic only:

| MIR operation | C template | Guard before any C operation that could be undefined |
|---|---|---|
| `Add` / `Sub` / `Neg` | `l_add`, `l_sub`, `l_neg` | none needed: unsigned wraparound is defined; CF/OF derived from bit patterns |
| `Imul` | `l_mul` | none needed: product in `unsigned __int128` / `__int128` |
| `Div` / `Rem` | `l_divmod` | divisor != 0, and not (`lhs == sign-extended MIN(w)` and `rhs == -1`) before division; signed division is done on magnitudes |
| `Shl` / `Shr` | `l_shift` | `count < width` before any C shift; arithmetic right shift is assembled explicitly |
| `Cast` | `l_cast` | destination range checked before narrowing; result always stored in `u64` |
| `LoadMem` / `StoreMem` | `l_load` / `l_store` | `memcpy` on byte counts 1/2/4/8: no alignment, aliasing or out-of-bounds-width assumption |
| `Cmp` / `Test` | `l_cmp` / `l_test` | unsigned subtraction and bit tests only |
| `Syscall` | `l_syscall` | fixed Linux x86-64 ABI |

The width `w` is always 8, 16, 32 or 64, so masks and shift amounts are within
range. A checked operation whose guard fails sets the carry/overflow flag and
leaves the destination unchanged; the following MIR `Jcc` routes to the trap
block, exactly like the x64 backend's explicit trap branches. Traps terminate
with `__builtin_trap()` (`ud2`), matching the x64 trap stub.

## Scope and limits

- The snapshot covers the constructs used by the E1 compiler and the Linux
  sysroot only. It is not a general C backend.
- Independent trust in the C seed is a separate claim: this path proves that
  the compiler can be rebuilt from C in this environment, not that the seed is
  free of defects. The byte-identity with the v0.12 fixed point is the
  measured cross-check.
- Other targets and OS ports are outside v0.13.
