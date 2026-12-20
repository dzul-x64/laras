# M16 Checkpoint — Mandatory ABI, Storage & Machine-State Integrity (F03)

- **Status**: PASS (F03 closed: mandatory `check_fixed_abi` inside `validate_alloc`, private-field `ValidatedAlloc`, no silent `.zip()` truncation)
- **Key Changes**:
  - `compiler/crates/regalloc/src/linear.rs`:
    - Added `ValidatedAlloc` with private `inner: AllocResult` (unchecked construction impossible outside `validate_alloc`).
    - Added `RegallocError::UnsupportedExtraParam(usize, VReg)`.
    - Changed `validate_alloc(cfg, f, res) -> Result<ValidatedAlloc, RegallocError>` to invoke `check_fixed_abi(cfg, f, &res.assignments)?` unconditionally.
    - Replaced `.zip(SYSV_PARAM_REGS)` in `check_fixed_abi` with indexed iteration rejecting >6 parameters explicitly.
  - `compiler/crates/cli/src/codegen.rs`, `driver.rs`, `main.rs`, `compiler/crates/regalloc/src/lib.rs`: updated all callers to pass `MirFn` to `validate_alloc` and `&ValidatedAlloc` into codegen.
  - `formal/Regalloc/Alloc.lean` & `Proofs.lean`: mirrored `validateAlloc cfg f res`, `unsupportedExtraParam`, proved `bad_abi_param_rejected_by_validateAlloc` and `extra_param_rejected`.
- **Verification**:
  - `tools/replay_m16.sh`: `M16 replay OK (mandatory_abi_and_storage=OK extra_param_rejected=OK)`
  - Live `seven_arg` rejected: `UnsupportedExtraParam(6, 6)` (zero output artifact).
  - Live `zero_arg` -> `42`, `six_arg(1..6)` -> `21`.
  - Live `high_pressure --no-spill` rejected: `SpillForbidden(22)`.
  - Known gap noted: `SirInstr::Call` is not yet lowered in the M04 MIR baseline (`live_across_call` fails explicitly at `mir_lower`); tracked for M20 traceability.
