# M13+ / PO-12 (Reconciled M20 / F08): Explicit Extension Matrix

No universal ISA execution support is inferred. Authorized rows below reflect
**contract/predicate scope only** unless native codegen and execution proofs are
explicitly cited. Unspecified rows remain **DEFERRED** with zero activation.

| Extension Row | Status | Demonstrated Scope (M20 / F08) | Contract / Gate | Missing Decision (if DEFERRED) |
|---|---|---|---|---|
| `fpF64CanonicalNan` | **Authorized Contract (Predicate Only)** | Pure bit-canonicalization contract; no full x87/SSE2 FP instruction codegen | IEEE-754 binary64 NaN canonicalized to `0x7FF8000000000000`; infinities preserved | Full FP ISA lowering & rounding-mode proofs not yet built |
| `simdSse2Lane128` | **Authorized Contract (Predicate Only)** | Pure lane-bounds predicate; no full SSE2 vector instruction codegen | Strict 128-bit lane-index bounds check (`laneIdx < laneCount`) | Full XMM encoding & lane semantics proofs not yet built |
| `atomicAcqRel` | **Authorized Contract (Predicate Only)** | Pure memory-order policy predicate; no full atomic machine execution | Loads require `acquire`/`seqCst`; stores require `release`/`seqCst` | Full atomic codegen & memory-model refinement proofs not yet built |
| `avx512` | **DEFERRED** | Denied at policy & driver boundaries (zero activation) | Rejected by `requireAuthorized` / `laras build` | EVEX/mask register model and CPUID dispatch policy unspecified |
| `aarch64Target` | **DEFERRED** | Denied at policy & driver boundaries (zero activation) | Rejected by `requireAuthorized` / `resolve_target` | ARMv8 memory model and AAPCS64 ABI proof root unspecified |
| `riscv64Target` | **DEFERRED** | Denied at policy & driver boundaries (zero activation) | Rejected by `requireAuthorized` / `resolve_target` | RV64I/M/A formal ISA model and psABI profile unspecified |
| `relaxedWeakMemory` | **DEFERRED** | Denied at policy & driver boundaries (zero activation) | Rejected by `requireAuthorized` / `laras build` | Weak-memory litmus/out-of-thin-air semantics unspecified (`docs/DEFERRED_FEATURES_DESIGN.md`) |
