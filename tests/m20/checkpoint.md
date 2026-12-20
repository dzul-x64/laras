# M20 Checkpoint — Language Coverage, Extension Boundaries (F08) & Deferred Feature Denials

- **Status**: PASS (all 11 IDDE domains traced honestly, F08 labels reconciled, 10/10 deferred/unknown denials passed with zero emitted artifacts)
- **Key Changes**:
  - `docs/M20_IDDE_TRACEABILITY_MATRIX.md`: full 11-domain traceability matrix with explicit exclusions (`SirInstr::Call`, narrowing casts, raw pointer codegen, `div`/`rem`/shifts in MIR baseline).
  - `docs/M13_EXTENSION_MATRIX.md`: reconciled F08 labels so `fpF64CanonicalNan`, `simdSse2Lane128`, `atomicAcqRel` are marked **Authorized Contract (Predicate Only)**.
  - `tools/replay_m20.sh`: table-driven regression covering all 4 deferred rows (`relaxedWeakMemory`, `riscv64Target`, `aarch64Target`, `avx512`), mixed authorized+deferred requests, and unknown identifiers.
- **Verification**:
  - `tools/replay_m20.sh`: `M20 replay OK (idde_matrix=OK deferred_denials=10 baseline_ctrl=OK)`
