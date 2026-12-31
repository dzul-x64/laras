# Deferred Features Design Notes (Non-Normative)

All four identifiers below remain strictly **DEFERRED** throughout M14–M21.
No user-facing enable flag, implicit fallback, host auto-selection, or certified
output may activate them. Policy checks (`requireAuthorized` in Lean and
`require_authorized` in `laras-ext`) deny them at the earliest boundary.

---

## 1. `relaxedWeakMemory` (Priority 1)

**Status**: DEFERRED — design note only. Existing `acquire`/`release`/`seqCst`
policy remains unchanged; `relaxed` loads/stores are rejected.

### Semantic Concepts Required Before Ratification
- **Atomic Event Identity**: Unique event ID `(thread_id, seq_id, loc, order, value, kind)`.
- **Relations**:
  - `rf` (reads-from): maps each read event to a unique write event of the same location/width.
  - `mo` (modification order): strict total order per atomic location over write events.
  - `sw` (synchronizes-with): established when a `release` write (or release sequence) is read by an `acquire` read, or via `seqCst` total order.
  - `hb` (happens-before): transitive closure of program order (`po`) and `sw`.
- **Out-of-Thin-Air (OOTA) Restrictions**:
  - Candidate future restriction: forbid `(po ∪ rf)` cycles or adopt a promising/event-structure semantics so values cannot justify themselves cyclically.
- **Transformation Rule (M19)**:
  - Optimizations must never assume stronger ordering than declared and must never reorder, hoist, or eliminate atomic accesses across memory-order boundaries.

### Design Witnesses (Not Yet Executable)
- **Message Passing (MP)**:
  - Thread 0: `data = 42; flag.store(1, Release)`
  - Thread 1: `if flag.load(Acquire) == 1 { assert(data == 42) }`
  - Under `Release`/`Acquire`, observing `flag == 1` forbids `data == 0`. Under `Relaxed`, `data == 0` would depend on unratified weak-memory semantics.
- **Store Buffering (SB)**:
  - Thread 0: `x.store(1, Relaxed); r0 = y.load(Relaxed)`
  - Thread 1: `y.store(1, Relaxed); r1 = x.load(Relaxed)`
  - Outcome `r0 == 0 && r1 == 0` is forbidden under `seqCst` and allowed under weak memory models (requires explicit ratification).

### Activation Prerequisites
Explicit ratification of allowed executions, formal model and x86-64/target
mapping, checked refinement proofs, and litmus test coverage.

---

## 2. `riscv64Target` (Priority 2)

**Status**: DEFERRED — isolated behind `compiler/crates/encode/src/target.rs` (`TargetProfile`). No second backend implemented.

### Open Specification Questions
- **Extension selection**: RV64I base vs `M` (mul/div), `A` (atomics), `C` (compressed 16-bit instructions).
- **Condition model**: Direct comparison branch instructions (`beq`/`bne`/`blt`/`bge`/`bltu`/`bgeu`) with no architectural flags register (contrast `FlagModel::X86Flags`).
- **Registers & ABI**: psABI (`a0`–`a7` arg regs, `ra`, `sp`, `s0`–`s11`, `x0` hardwired zero), 16-byte stack alignment.
- **Instruction widths & relocations**: Fixed 32-bit (or 16/32 with `C`), `R_RISCV_BRANCH`, `R_RISCV_JAL`, `R_RISCV_PCREL_HI20`/`LO12_I`.

### Activation Prerequisites
Ratified base and extension set, formal ISA coverage, ABI/encoder/relocation
proofs, independent execution, and artifact validation after x86-64 stabilises.

---

## 3. `aarch64Target` (Priority 3)

**Status**: DEFERRED — reuses the same `TargetProfile` boundary. No second backend implemented.

### Architectural Differences Noted
- **SP & zero register**: `SP` (alignment-enforced) and `XZR`/`WZR` share encoding 31 depending on instruction context.
- **Register views**: 32-bit `W` writes zero-extend to 64-bit `X` (similar to x86-64 `EAX`→`RAX`).
- **Condition state**: `NZCV` flags written only by flag-setting variants (`adds`/`subs`/`cmp`), separate from plain `add`/`sub`.
- **ABI & ordering**: AAPCS64 (`x0`–`x7` args, `x29` FP, `x30` LR, 16-byte SP alignment), weak hardware memory model with `ldar`/`stlr`/`dmb`, fixed 32-bit instruction width, `R_AARCH64_CALL26`/`CONDBR19`.

### Activation Prerequisites
Approved AArch64 profile, AAPCS64 contract, qualified ISA/memory model, and
composed validation.

---

## 4. `avx512` (Priority 4)

**Status**: DEFERRED — denied by `requireAuthorized` / `require_authorized`.

### Unresolved Design Points
- Vector width (512-bit `ZMM0`–`ZMM31`), lane types, and opmask registers (`k0`–`k7`).
- `EVEX` prefix encoding, zeroing vs merging masking semantics.
- CPU (`CPUID`) and OS (`XCR0` ZMM state) support checks, dispatch, and fallback policy.

### Activation Prerequisites
Prior SSE2, AVX, and AVX2 qualification, precise AVX-512 feature subset,
verified encoding and lane semantics, dispatch policy, and target evidence.
