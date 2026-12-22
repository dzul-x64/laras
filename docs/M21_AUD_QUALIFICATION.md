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
| F01 | **CLOSED** | Real source-to-ELF64 driver `laras build` (`tools/replay_m14.sh`); legacy `emit-runnable`/`verify-runnable` labelled `[LEGACY RESEARCH FIXTURE]`. |
| F02 | **CLOSED** | `Compose.Corr.checkPipelineCorr` (`tools/replay_m15.sh`) and `Compose.Connected.connected_end_to_end_preservation` (`tools/replay_m18.sh`); `po10_actual_pipeline_compiles` labelled fixture regression. |
| F03 | **CLOSED** | Private-field `ValidatedAlloc`, mandatory `check_fixed_abi` inside `validate_alloc`, explicit `UnsupportedExtraParam` rejecting >6 args (`tools/replay_m16.sh`). |
| F04 | **CLOSED** | Checked `off + expected_text.len() <= matched_seg_file_end`, `DynamicSegmentForbidden`, `AmbiguousExecMapping` (`tools/replay_m17.sh`). |
| F05 | **CLOSED (certificate-scoped)** | Live host correspondence certificates verified by Lean `corr_check` and connected to ELF64 validation under `HostAssumptions`. |
| F06–07 | **CLOSED** | Real `fold_const`/`prop_copy` integrated in `laras build --opt`; literal `opt_*_sound=true` removed from `laras report` (`tools/replay_m19.sh`). |
| F08 | **CLOSED** | `docs/M13_EXTENSION_MATRIX.md` explicitly labels authorized rows as predicate/contract scope only; 10/10 deferred/unknown denials (`tools/replay_m20.sh`). |

## 4. Controls & Evaluator Self-Audit (`tools/replay_m21.sh`)
- Two-run isolated build reproducibility: identical SHA-256 `0aef5652b703ac6ebf3416dfa187cb531610ef8ab8fdd83e6f3c22094c581b5c`.
- Corrupted ELF (`e_machine` flip): rejected (`rc=126`).
- Removed proof artifact (`LARAS_PROOF_DIR` empty): `laras report` flips to `missing_proof`.
- Stale correspondence cert digest: rejected by `corr_check`.
- Empty correspondence cert: rejected by `corr_check`.
- Deferred feature (`avx512`): rejected (`rc=3`, zero emitted artifact).
- Lean hygiene scan across `formal/`: zero `sorry`, `admit`, `axiom`, `partial`, `unsafe`, `native_decide`.

## 5. Independent Review & Aggregate Replay
- **Aggregate Replay (`tools/replay_all.sh`)**: **PASS** — `AGGREGATE REPLAY OK (22/22 scripts PASS)` (`experiments/m00/replay.sh` and `tools/replay_m01.sh` through `tools/replay_m21.sh`).
- **Independent Qualification (Helium Medium `04108fba-31ca-43ad-b3c7-2cd419a412f2`)**: **PASS**
  - Froze 3 new independent holdout `.laras` cases in `tests/m21/helium_holdout/` (`manifest.md` with SHA-256 digests).
  - 6/6 native executions matched exact mathematical expectations (`55`, `42`, `0`, `255`, `SIGILL` overflow, `SIGILL` underflow).
  - 3/3 deferred denials (`avx512`, `riscv64Target`, `relaxedWeakMemory`) returned `rc=3` with zero emitted artifacts.
  - 4/4 M15 `corr_check` tamper probes (`:add:`→`:mul:`, `:carry;`→`:overflow;`) returned `CORR_REJECTED` (`rc=1`).
  - M19 stripped-proof probe (`LARAS_PROOF_DIR=/tmp/nonexistent`) reported `opt_fold=missing_proof opt_copy=missing_proof` with no literal `opt_fold_sound=true`.
  - Lean hygiene scan across `formal/`: `CLEAN: zero matches`.
  - Minor non-blocking discrepancy noted: `laras --help` omits `export-correspondence` (working subcommand used by `tools/replay_m15.sh`), and `laras report` exits `0` when `LARAS_PROOF_DIR` is missing (CI gates must inspect report fields).

## 6. Residual Risks
- `SirInstr::Call` and narrowing `CheckedCast` are rejected explicitly at `mir_lower` (not yet lowered).
- `div`/`rem`/shifts are evaluated in Source/SIR but not yet lowered in MIR baseline.
- `fpF64CanonicalNan`, `simdSse2Lane128`, `atomicAcqRel` remain contract/predicate scope only.
- 4 extension rows remain strictly `DEFERRED`: `relaxedWeakMemory`, `riscv64Target`, `aarch64Target`, `avx512`.


---

## A1–A7 Corrective Audit Addendum (2026-12-20)

- **Detailed Ledger**: See [A1_A7_LEDGER.md](A1_A7_LEDGER.md).
- **Candidate Snapshot SHA-256**: `c3a724ee8da728e840e03d095470052444f81db9fbd23d9297619569c6756e78` (based on HEAD `6a10eaae4282fc61f95429f66fcfb5910e1eab7a`).
- **One-Command Corrective Replay**: `bash tools/replay_a1_a7.sh` (`AGGREGATE REPLAY OK (22/22 scripts PASS)` + A1–A6 gates PASS).
- **Independent Reviewer**: `Gemini Helium (Medium)` — subagents `6465de41` (A4 inventory) and `03f4d623` (Root B clean build, holdout suite, A1/A2/A7 audit).
- **Overall Verdict**: **HOLD** (A2–A7 `CLOSED`; A1 circularity removed & `checked_add_u8` 65,536-pair slice proved non-circularly, full arbitrary-program loaded-bytes x86-64 simulation `UNPROVEN`).

### SES AUD-01..AUD-08 Reconciliation
- **AUD-01 (Scope/Revision/Inputs)**: Frozen in `tests/a1_a7/preflight.md`; absent external inputs (`LARAS_AUD_6a10eaa.md`, external SES AUD checkout) explicitly recorded.
- **AUD-02 (Claim→Consumer→Deps)**: Mapped in `docs/A1_A7_LEDGER.md` and `docs/M20_IDDE_TRACEABILITY_MATRIX.md`.
- **AUD-03 (Independent Oracles & Commands)**: Python arbitrary-precision A3 oracle (`tools/test_a3_width_signedness.py`), Helium A4 inventory (`tests/a4/*`), `corr_check` v2, `opt_check`.
- **AUD-04 (Valid & Negative Controls)**: A4 11/11, A2 6/6 guarded negs + 2/2 Helium mutations, A5 `missing_proof`/empty/dir `rc=4` + `opt_check` 2/2 refused folds, A6 12/12 synthetic controls, A1 4/4 negs, M20 10/10 deferred denials, M21 5/5 self-audit.
- **AUD-05 (Identity & Propagation)**: Masked `|| true` removed from `replay_m21.sh` & `replay_m19.sh`; `replay_all.sh` pre-gates on `verify_corpus_inventory.py`.
- **AUD-06 (Baseline→Fix→Regression)**: Baseline witnesses retained in `tests/a1_a7/a4_baseline.log` and `tests/a1_a7/a3_baseline.log`.
- **AUD-07 (Fail-Closed Decision)**: Overall **HOLD** due to honest A1 scope gap (arbitrary-program loaded-bytes simulation); no deferred features activated.
- **AUD-08 (Reproducibility & Independence)**: Root A vs Root B clean builds matched 3/3 ELF SHA-256s identically:
  - `01_arith_u8_checked.laras` (`120,5`): `89ee7647a34314d68cbd22435ab9b6d1ec64f523eb38b48300b9ebf31d324ac6`
  - `01_arith_u8_checked.laras` (`255,1`): `1e6516a565e3acd5b473bbfb1dc67c433374380e0244b08c9eb0165d3a87591d`
  - `06_loop_sum_and_empty.laras` (`1,10`): `651544a72525ca92afe3abf1231fd45aaa37ab9de06795618582de2032cde36a`

### Separate Executed Counts (Not Conflated)
- **Replay scripts (M00–M21)**: `22/22 PASS` (Root A)
- **Corpus inventory (A4)**: `20` files (`13` positive, `7` negative), `52` cases (`45` positive, `7` negative)
- **M21 Holdout (Root B)**: `3/3` files, `6/6` native executions PASS
- **A3 Exhaustive MIR Evaluator (Rust)**: `393,216` pairs (`65,536` × `{add,sub,mul}` × `{u8,i8}`)
- **A3 Native ELF Matrix**: `104/104 PASS` (`26` cases × `4` opt modes: `none|fold|copy|all`)
- **A4 Gate Self-Test**: `11/11 PASS`
- **A6 Synthetic Link Controls**: `12/12 PASS` (never executed malformed binaries)
- **A2 Live `CERT_VERSION|2` + Negs**: `4/4` live + `6/6` guarded negs (Root A) + `2/2` Helium negs (Root B)
- **Non-blocking note**: `Opt/MirOpt.lean:128,130` emits 2 `unusedSimpArgs` linter warnings; zero errors, zero hygiene violations.


## A1 Jalur A Update (2026-12-20)
- **Verdict Updated**: **HOLD → Scoped PASS** (`A1–A7: 7/7 CLOSED`, independent Helium Medium `816f7201` audit).
- **A1 Loaded-Bytes Proof**: `formal/Compose/Connected.lean` now proves `connected_semantic_preservation_checkedAddU8` universally across all 65,536 `(u8, u8)` pairs via `execLoadedElf` (`Link.entryFileOffsetAndEnd` + `Encode.decodeOne`), plus 4 distinct witnesses across 3 distinct byte artifacts (`normal 120+5=125`, `trap 255+1`, `branchSkip 42` vs trap, `boundedLoopSum 10=55`) and 6 negative controls.
- **Clean Root B A1 Re-Audit (`816f7201`)**: `lake build Encode Opt Compose` passed (83 jobs, 2m26s), `replay_m18.sh` passed (`15/15` `#print axioms` standard/zero, `lean_hygiene=OK`), 13 non-blocking `unusedSimpArgs` warnings in `Compose/Connected.lean` (0 in `Encode` / `Opt`).
- **Final Snapshot SHA-256**: `e51bda6e7f42661ffe7837b14765ee9396de02152fd82de3f065d534d787eac7` (650 files).
