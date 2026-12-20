# M21 Qualification Decision Record

- **Baseline Commit**: `9f3cdd47895a95c256da717c3cd4237388f54018`
- **Release Action**: **NO public push, NO release, NO tag** (per contract).
- **Decision**: **PASS (Conditionally Qualified Static `baseline64` Slice)**
- **Highest Contiguous Accepted Milestone**: **M21** (M00–M21 all PASS; 22/22 aggregate replay scripts green; independent Helium Medium `PASS` on holdout suite).
- **Scope Separation**:
  - **Certified / Conditionally Qualified**: Static `ET_EXEC` `EM_X86_64` (`baseline64`) programs compiled through `hova build`, validated by `validate_alloc` (M16), `corr_check` (M15), `validate_elf64_exec` (M17), and composed under `HostAssumptions` in `Compose.Connected.connected_end_to_end_preservation` (M18).
  - **Experimental / Contract-Only**: `fpF64CanonicalNan`, `simdSse2Lane128`, `atomicAcqRel` (predicate/contract scope only, F08).
  - **DEFERRED (Zero Activation)**: `relaxedWeakMemory`, `riscv64Target`, `aarch64Target`, `avx512`.
- **No Full-Language or Whole-Hardware Certification Claimed.**
- **First Open Obligations (Future Work, Not Activated)**:
  1. Lower `SirInstr::Call`, `div`/`rem`/shifts, and narrowing `CheckedCast` in MIR baseline.
  2. Mechanize parser-to-AST refinement proof to remove parser ingestion from TCB.
  3. Add `export-correspondence` to `hova --help` usage output (minor discrepancy noted by Helium `04108fba`).
  4. Ratify written semantics and proof gates before activating any of the 4 `DEFERRED` rows.
