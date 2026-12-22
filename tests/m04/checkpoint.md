# M04 / PO-05 Checkpoint

**Date:** 2026-12-19  
**Base HEAD:** `8a5a96cedf1925fbfa2cbfce4b637042c8612c7c`  
**Status:** **PASS** (x86-64 Machine IR with explicit flags, feature gating, REX high-byte legality, and 5-way differential equivalence)  
**Assurance label:** experimental (PO-05 stage only; not yet composed into M08 end-to-end certificate)  
**Next milestone:** **M05 / PO-06** (deterministic linear-scan register allocation, fixed registers, spilling, aliasing, and frame layout)

## Roles Actually Executed
- **Neon Medium** (orchestrator / implementer): `formal/Mir/*`, `formal/Mir.lean`, `formal/MirCheck.lean`, `compiler/crates/mir/*`, `laras emit-mir` / `laras eval-mir`, `tools/replay_m04.sh`, `docs/ledger.md`.
- **Helium Medium** (`Gemini Helium (Medium)` subagent):
  - Independent Reviewer (`5dfba13e-500d-4971-8ac5-9a6079b7803b`): **Overall Verdict: PASS**, zero blockers, 3/3 mutation controls caught.

## Verification Evidence
- `./tools/replay_m04.sh` → `M04 replay OK (validated=3 five_way_eval=13)`
  - Lean `formal/`: `Build completed successfully (58 jobs)`, `lean_hygiene=OK`
  - `#print axioms` on 13 `Mir.Proofs` theorems: `[propext, Classical.choice, Quot.sound]` only
  - Rust `compiler/`: all tests pass (incl. `exhaustive_u8_mir_vs_source_65536_pairs` & `negative_mir_validator_and_view_rules`); `rust_external_deps=0`
  - 3/3 supported vertical-slice fixtures validated by both Lean `mir_check` and Rust `laras emit-mir` (deterministic)
  - 13/13 cases agreed **5-way**: Lean Source == Rust Source == Lean SIR == Rust SIR == Lean MIR == Rust MIR == expected `VAL`/`TRAP`
- Helium Medium mutation controls in `/tmp/m04-review/` (cleaned up):
  1. Swap `CondCode::Carry` → `CondCode::Overflow` on unsigned checked add in `lower.rs` → caught (`exhaustive_u8_mir_vs_source_65536_pairs` panicked at `a + b >= 256`)
  2. Disable `profile.contains(&feat)` / AVX2 check in `validate.rs` → caught (`negative_mir_validator_and_view_rules` got `Ok(())` instead of `Err(UnsupportedFeature(0, Avx2))`)
  3. Disable stale-flag checks in `validate.rs` → caught (`negative_mir_validator_and_view_rules` got `Ok(())` instead of `Err(StaleFlag(0))`)

## Non-Blocking Residual Risks
1. `checkedAddU8Mir` in `formal/Mir/Proofs.lean` is a hand-constructed canonical MIR definition matching `lowerSirTerm` output for `.add`; linking `lowerSirFnToMir` directly to `checkedAddU8Mir` is deferred to M08 composition.
2. Vertical slice covers 3 integer/control fixtures (`01_checked_and_wrapping.laras`, `06_control_flow_and_loops.laras`, `07_labels_and_valid_jump.laras`).

## Next Executable Action
Proceed to **M05 / PO-06**: deterministic linear-scan register allocation, fixed register constraints, frame layout, live ranges, validated spills, aliasing (`EAX` zero-extension, high-byte restrictions), exhausted registers, and no-spill rejection.
