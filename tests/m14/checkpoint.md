# M14 Checkpoint — Real Source-to-Executable Path (F01)

- **Status**: PASS (real source-to-ELF64 path active; deferred targets denied before output creation)
- **Key Changes**:
  - `compiler/crates/encode/src/target.rs`: isolated `TargetProfile` boundary (`baseline64` active; `aarch64Target`/`riscv64Target` denied).
  - `compiler/crates/encode/src/x64.rs`: extended `encode_one`/`decode_one` with 64-bit/8-bit arithmetic, comparisons, branches, calls, prologue/epilogue, and `[rbp+disp32]` spill instructions.
  - `compiler/crates/cli/src/codegen.rs`: real two-pass instruction selection and layout from actual allocated MIR (`r10`/`r11` scratch, flag-safe `W8` via real hardware `add/sub al, cl`, explicit separate `_start` decimal-printing stub and `ud2` trap stub).
  - `compiler/crates/cli/src/driver.rs`: shared `laras build` driver staging `.o` and ELF64 in private temp dir, linking via GNU `ld`, validating with `validate_elf64_exec` before publishing.
  - `compiler/crates/cli/src/main.rs`: wired `laras build` and labelled `emit-runnable`/`verify-runnable` as `[LEGACY RESEARCH FIXTURE]`.
  - `compiler/crates/regalloc/src/linear.rs` & `formal/Regalloc/Alloc.lean`: fixed loop back-edge live-range extension bug caught by native `sum_range(1, 10)` execution (Lean/Rust parity restored).
  - `compiler/crates/mir/src/lower.rs`: added lossless widening `CheckedCast` lowering (`u8 -> i64`/`u64`, etc.).
  - `docs/DEFERRED_FEATURES_DESIGN.md`: non-normative design notes for all 4 deferred rows.
- **Verification**:
  - `tools/replay_m05.sh`: `M05 replay OK (validated=3 spill_check=OK)`
  - `tools/replay_m14.sh`: `M14 replay OK (real_source_to_elf=OK cases=13 deferred_denials=OK)`
  - Full-width `add_i64(1000, 234) -> 1234` (RC=0), normal `exit_132_val() -> 132` (RC=0) vs checked overflow trap `ud2` (`SIGILL`, RC=132).
  - Loops: `sum_range(1, 10) -> 55`, `sum_range(10, 5) -> 0`, `loop_break_continue(10) -> 25`.
  - Branches: `branch_arms(1, 42) -> 52`, `branch_arms(0, 42) -> 32`.
  - Source mutation (`a + b` vs `a * b`) yields distinct binaries and outputs (`13` vs `42`).
  - Early denials for `riscv64Target`, `aarch64Target`, `avx512` emit zero output files.
