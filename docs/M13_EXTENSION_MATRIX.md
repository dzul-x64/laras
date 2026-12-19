# M13+ / PO-12: Explicit Extension Matrix

No universal support is inferred. Unspecified rows remain **DEFERRED** until their written semantics, machine-model coverage, and proof gates exist.

| Extension Row | Status | Contract / Gate | Missing Decision (if DEFERRED) |
|---|---|---|---|
| `fpF64CanonicalNan` | **Authorized Contract** | IEEE-754 binary64 NaN canonicalized to `0x7FF8000000000000`; infinities preserved | — |
| `simdSse2Lane128` | **Authorized Contract** | Strict 128-bit lane-index bounds check (`laneIdx < laneCount`) | — |
| `atomicAcqRel` | **Authorized Contract** | Loads require `acquire`/`seqCst`; stores require `release`/`seqCst` | — |
| `avx512` | **DEFERRED** | Rejected by `requireAuthorized` | EVEX/mask register model and CPUID dispatch policy unspecified |
| `aarch64Target` | **DEFERRED** | Rejected by `requireAuthorized` | ARMv8 memory model and AAPCS64 ABI proof root unspecified |
| `riscv64Target` | **DEFERRED** | Rejected by `requireAuthorized` | RV64I/M/A formal ISA model and psABI profile unspecified |
| `relaxedWeakMemory` | **DEFERRED** | Rejected by `requireAuthorized` | Weak-memory litmus/out-of-thin-air semantics unspecified |
