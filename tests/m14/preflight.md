# M14–M21 Preflight & Baseline Reconciliation

- **Baseline HEAD**: `9f3cdd47895a95c256da717c3cd4237388f54018`
- **Working Tree**: clean except untracked contract file `LARAS_M14-M21_Neon_Medium_Helium_Medium.md`.
- **Target**: `x86_64-unknown-linux-gnu`
- **Toolchain Versions**:
  - Lean: `4.37.1` (`commit 6be762c4573d467cf3159beda61a8e74cc269a36`)
  - Lake: `5.0.0-src+6be762c`
  - Rust: `1.100.1` (`20ddd0171 2026-11-25`)
  - Cargo: `1.100.1` (`3acc79c0c 2026-11-05`)
  - GNU `ld` / `objdump`: `2.44`
  - NASM: `2.16.03`
- **Dependency Hygiene (LSS-09)**: `cargo tree --locked --offline` confirms zero external Cargo dependencies in `compiler/` (only internal workspace `laras-*` crates).
- **Lean Hygiene**: `grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' formal/ --exclude-dir=.lake` returned clean (`LEAN_HYGIENE_OK`).

## Baseline Replay Results (at HEAD `9f3cdd47895a95c256da717c3cd4237388f54018`)

| Script | RC | Output / Finding |
|---|---|---|
| `experiments/m00/replay.sh` | 0 | `M00 replay OK` |
| `tools/replay_m01.sh` | 1 | Stale `cargo tree` allowlist: rejected internal workspace crate `laras-abi` |
| `tools/replay_m02.sh` | 1 | Stale `cargo tree` allowlist: rejected internal workspace crate `laras-abi` |
| `tools/replay_m03.sh` | 1 | Stale `cargo tree` allowlist: rejected internal workspace crate `laras-abi` |
| `tools/replay_m04.sh` | 1 | Stale `cargo tree` allowlist: rejected internal workspace crate `laras-abi` |
| `tools/replay_m05.sh` | 0 | `M05 replay OK (validated=3 spill_check=OK)` |
| `tools/replay_m06.sh` | 0 | `M06 replay OK (obj_verified=true nasm_match=true)` |
| `tools/replay_m07.sh` | 0 | `M07 replay OK (exec_verified=true tampers_rejected=3)` |
| `tools/replay_m08.sh` | 0 | `M08 replay OK (po10_composed=true slice_normal_and_trap=OK host_exec=OK)` |
| `tools/replay_m09.sh` | 0 | `M09 replay OK (abi_drift_foreign_cache=OK)` |
| `tools/replay_m10.sh` | 0 | `M10 replay OK (memory_provenance_bounds_alias=OK)` |
| `tools/replay_m11.sh` | 0 | `M11 replay OK (unsafe_privilege_static_only=OK)` |
| `tools/replay_m12.sh` | 0 | `M12 replay OK (trap_preserving_opt=OK report_and_policies=OK)` |
| `tools/replay_m13.sh` | 0 | `M13 replay OK (ext_matrix_and_deferrals=OK)` |

> Note: M01–M04 failures were caused by outdated internal-crate allowlists in `replay_m01..m04.sh` after Paket B added `laras-{abi,memory,unsafe-check,opt,ext}` to the workspace (zero external dependencies exist).

## Baseline Findings Audit (F01–F08)

| ID | Status at HEAD `9f3cdd47` | Evidence |
|---|---|---|
| F01 | **OPEN** | `compiler/crates/cli/src/main.rs:189,230`: `emit-runnable` and `verify-runnable` emit a fixed instruction template without compiling source. |
| F02 | **OPEN** | `formal/Compose/EndToEnd.lean`: conjoins fixture facts; `po10_actual_pipeline_compiles` checks separately supplied `checkedAddU8Sir` and `checkedAddU8Mir`. |
| F03 | **OPEN** | `compiler/crates/regalloc/src/linear.rs`: `check_fixed_abi` is standalone and uses `.zip()` (silent truncation for >6 args); `validate_alloc` does not invoke it and returns `Result<(), _>`. |
| F04 | **OPEN** | `compiler/crates/link/src/lib.rs:139`: checks `end > bytes.len()` instead of `end > matched_seg_file_end`. |
| F05 | **OPEN** | No machine-checked host correspondence connects Rust AST/SIR/MIR/Alloc output to Lean models or linked ELF bytes. |
| F06–07 | **OPEN** | `compiler/crates/opt` is standalone (`Expr`); `compiler/crates/cli/src/main.rs:344` prints literal `opt_fold_sound=true opt_copy_sound=true`. |
| F08 | **OPEN** | `compiler/crates/ext` and `docs/M13_EXTENSION_MATRIX.md` provide contract/policy predicates only, not full ISA execution. |

## Deferred Feature Identifiers (Must Remain Denied)

1. `relaxedWeakMemory`
2. `riscv64Target`
3. `aarch64Target`
4. `avx512`
