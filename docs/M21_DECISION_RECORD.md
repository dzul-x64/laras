# M21 Decision Record (Final — A1–A7 Corrective Cycle, Jalur A)

- **Decision Date**: 2026-12-20
- **Baseline Revision**: `6a10eaae4282fc61f95429f66fcfb5910e1eab7a`
- **Candidate Snapshot SHA-256**: `e51bda6e7f42661ffe7837b14765ee9396de02152fd82de3f065d534d787eac7`
- **Overall Verdict**: **Scoped PASS** *(authorized static Linux x86-64 `baseline64` profile; machine-checked loaded-bytes end-to-end semantic preservation scoped to the Jalur A `AdmittedProg` subset)*

## Decision Rationale
1. **All Corrective Findings Closed (`A1–A7: 7/7 CLOSED`)**:
   - **A4, A3, A2, A5, A6, A7**: `CLOSED` and independently verified across clean Root A (Neon) and clean Root B (Helium Medium `03f4d623`).
   - **A1 (Jalur A)**: `CLOSED` for the admitted loaded-bytes subset and independently re-audited by Helium Medium `816f7201` (`Scoped PASS`): circular `obsRefines` premise removed (archived under `HistoricalM18Counterexample`), `execLoadedElf` executes bytes decoded directly via `Encode.decodeOne` from the slice validated by `Link.entryFileOffsetAndEnd` / `Link.validateArtifact 2 62`, `connected_semantic_preservation_checkedAddU8` holds universally over all `65,536` `(u8, u8)` pairs, 4 distinct witnesses across 3 distinct byte artifacts pass (`normal 120+5=125`, `trap 255+1`, `branchSkip 42` vs trap, `boundedLoopSum 10=55`), 6 negative controls pass, and 15/15 `#print axioms` checks depend only on standard Lean axioms (`[propext, Classical.choice, Quot.sound]`) or zero axioms.
2. **Deferred Features Preserved**: `relaxedWeakMemory`, `riscv64Target`, `aarch64Target`, and `avx512` remain strictly **DENIED** (`rc=3`, zero artifacts). No M22 work has begun.
3. **Explicit Residual TCB**: Parser-to-AST refinement, GNU `ld`, Linux kernel ELF loader (`elfLoaderFaithful`), physical x86-64 CPU (`cpuX64Faithful`), static no-dynamic assumption (`staticNoDynamic`), and arbitrary native programs outside `AdmittedProg` remain explicitly disclosed in [M08_ASSUMPTIONS_AND_TCB.md](M08_ASSUMPTIONS_AND_TCB.md).
4. **Non-Blocking Linter Notes**: 13 `unusedSimpArgs` linter warnings remain in `formal/Compose/Connected.lean` (0 warnings in `Encode` and `Opt`; 0 errors; 0 hygiene violations).
