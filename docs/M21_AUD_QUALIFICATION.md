# M21 SES AUD Qualification Report

## 1. Metadata & Scope
- **Baseline Commit**: `9f3cdd47895a95c256da717c3cd4237388f54018`
- **Target**: `x86_64-unknown-linux-gnu` (`baseline64` static `ET_EXEC` only)
- **Toolchain**: Lean `4.37.1`, Lake `5.0.0`, Rust `1.100.1`, Cargo `1.100.1`, GNU `ld`/`objdump` `2.44`, NASM `2.16.03`
- **Applied Standards**: LSS-09 (zero external Cargo deps, `#![no_std]`+`alloc` in library crates, zero `unsafe` in library crates), SES AUD evidence structure, explicit TCB & scope honesty.
- **Excluded / Out of Scope**: Public release/push/tag, Ring 0 runtime verification, dynamic linking (`PT_DYNAMIC`/`PT_INTERP`), full-language certification, and the 4 deferred features (`relaxedWeakMemory`, `riscv64Target`, `aarch64Target`, `avx512`).

## 2. Assumptions & Trust Base
See [M08_ASSUMPTIONS_AND_TCB.md](file:///home/da578/Documents/Projects/Rust/programming-language/docs/M08_ASSUMPTIONS_AND_TCB.md):
- Linux kernel ELF loader faithfully maps validated `PT_LOAD` segments.
- x86-64 CPU executes emitted instructions per architectural specification.
- Lean `4.37.1` kernel/runtime and Rust `1.100.1` toolchain.
- Rust source parser ingestion (no full parser-to-AST refinement proof yet).

## 3. Baseline Findings F01–F08 Closure

| ID | Status | Closure Evidence |
|---|---|---|
| F01 | **CLOSED** | Real source-to-ELF64 driver `hova build` (`tools/replay_m14.sh`); legacy `emit-runnable`/`verify-runnable` labelled `[LEGACY RESEARCH FIXTURE]`. |
| F02 | **CLOSED** | `Compose.Corr.checkPipelineCorr` (`tools/replay_m15.sh`) and `Compose.Connected.connected_end_to_end_preservation` (`tools/replay_m18.sh`); `po10_actual_pipeline_compiles` labelled fixture regression. |
| F03 | **CLOSED** | Private-field `ValidatedAlloc`, mandatory `check_fixed_abi` inside `validate_alloc`, explicit `UnsupportedExtraParam` rejecting >6 args (`tools/replay_m16.sh`). |
| F04 | **CLOSED** | Checked `off + expected_text.len() <= matched_seg_file_end`, `DynamicSegmentForbidden`, `AmbiguousExecMapping` (`tools/replay_m17.sh`). |
| F05 | **CLOSED (certificate-scoped)** | Live host correspondence certificates verified by Lean `corr_check` and connected to ELF64 validation under `HostAssumptions`. |
| F06–07 | **CLOSED** | Real `fold_const`/`prop_copy` integrated in `hova build --opt`; literal `opt_*_sound=true` removed from `hova report` (`tools/replay_m19.sh`). |
| F08 | **CLOSED** | `docs/M13_EXTENSION_MATRIX.md` explicitly labels authorized rows as predicate/contract scope only; 10/10 deferred/unknown denials (`tools/replay_m20.sh`). |

## 4. Controls & Evaluator Self-Audit (`tools/replay_m21.sh`)
- Two-run isolated build reproducibility: identical SHA-256 `0aef5652b703ac6ebf3416dfa187cb531610ef8ab8fdd83e6f3c22094c581b5c`.
- Corrupted ELF (`e_machine` flip): rejected (`rc=126`).
- Removed proof artifact (`HOVA_PROOF_DIR` empty): `hova report` flips to `missing_proof`.
- Stale correspondence cert digest: rejected by `corr_check`.
- Empty correspondence cert: rejected by `corr_check`.
- Deferred feature (`avx512`): rejected (`rc=3`, zero emitted artifact).
- Lean hygiene scan across `formal/`: zero `sorry`, `admit`, `axiom`, `partial`, `unsafe`, `native_decide`.

## 5. Independent Review & Aggregate Replay
- **Aggregate Replay (`tools/replay_all.sh`)**: **PASS** — `AGGREGATE REPLAY OK (22/22 scripts PASS)` (`experiments/m00/replay.sh` and `tools/replay_m01.sh` through `tools/replay_m21.sh`).
- **Independent Qualification (Helium Medium `04108fba-31ca-43ad-b3c7-2cd419a412f2`)**: **PASS**
  - Froze 3 new independent holdout `.hova` cases in `tests/m21/helium_holdout/` (`manifest.md` with SHA-256 digests).
  - 6/6 native executions matched exact mathematical expectations (`55`, `42`, `0`, `255`, `SIGILL` overflow, `SIGILL` underflow).
  - 3/3 deferred denials (`avx512`, `riscv64Target`, `relaxedWeakMemory`) returned `rc=3` with zero emitted artifacts.
  - 4/4 M15 `corr_check` tamper probes (`:add:`→`:mul:`, `:carry;`→`:overflow;`) returned `CORR_REJECTED` (`rc=1`).
  - M19 stripped-proof probe (`HOVA_PROOF_DIR=/tmp/nonexistent`) reported `opt_fold=missing_proof opt_copy=missing_proof` with no literal `opt_fold_sound=true`.
  - Lean hygiene scan across `formal/`: `CLEAN: zero matches`.
  - Minor non-blocking discrepancy noted: `hova --help` omits `export-correspondence` (working subcommand used by `tools/replay_m15.sh`), and `hova report` exits `0` when `HOVA_PROOF_DIR` is missing (CI gates must inspect report fields).

## 6. Residual Risks
- `SirInstr::Call` and narrowing `CheckedCast` are rejected explicitly at `mir_lower` (not yet lowered).
- `div`/`rem`/shifts are evaluated in Source/SIR but not yet lowered in MIR baseline.
- `fpF64CanonicalNan`, `simdSse2Lane128`, `atomicAcqRel` remain contract/predicate scope only.
- 4 extension rows remain strictly `DEFERRED`: `relaxedWeakMemory`, `riscv64Target`, `aarch64Target`, `avx512`.
