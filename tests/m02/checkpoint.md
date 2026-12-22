# M02 / PO-02 Checkpoint

**Date:** 2026-12-19  
**Base HEAD:** `8a5a96cedf1925fbfa2cbfce4b637042c8612c7c`  
**Status:** **PASS** (bounded M02 semantic checking & evaluation slice)  
**Assurance label:** experimental (PO-02 stage only; not yet composed into M08 end-to-end certificate)  
**Next milestone:** **M03 / PO-03** (typed semantic CFG with explicit failure edges, source origins, dominance/join validation, and small-step simulation)

## Roles Actually Executed
- **Neon Medium** (orchestrator / implementer): `formal/Semantic/*`, `formal/SemCheck.lean`, `compiler/crates/semantic/*`, `laras check` / `laras eval`, `tools/replay_m02.sh`, `docs/ledger.md`.
- **Helium Medium** (`Gemini Helium (Medium)` subagent):
  - Independent Oracle Author (`78918204-9c3d-4fc4-abba-83417a35e895`): froze 20 fixtures (8 positive with 47 eval cases, 12 negative) with SHA-256 digests in `tests/m02/helium_fixtures/manifest.md`.
  - Independent Reviewer (`8f2ca575-4ee4-4aa9-9091-606b3038b690`): **Overall Verdict: PASS**, zero blockers, 4/4 mutation controls caught, 4 non-blocking residual risks noted below.

## Verification Evidence
- `./tools/replay_m02.sh` → `M02 replay OK (positive_eval=47 negative=12)`
  - `fixtures_verified=20` (exact SHA-256 match against `manifest.md`)
  - Lean `formal/`: `Build completed successfully (29 jobs)`, `lean_hygiene=OK` (zero `sorry`/`admit`/`axiom`/`partial`/`unsafe`/`native_decide`)
  - `#print axioms` on 11 `Semantic.Proofs` theorems: `[propext, Classical.choice, Quot.sound]` only
  - Rust `compiler/`: `cargo test --locked` → all pass including `exhaustive_u8_checked_and_wrapping_65536_pairs` (`32,896` ok / `32,640` traps in 0.04s); `rust_external_deps=0`
  - Differential Lean vs Rust on 47 positive eval cases: 47/47 exact match
  - Differential Lean vs Rust on 12 negative fixtures: 12/12 rejected with matching `SEM_*` class
- Helium Medium mutation controls in `/tmp/m02-review/compiler`:
  1. Disable short-circuit skip in `eval.rs` → caught by `sc_and(false, 0)` (`TRAP DIV_BY_ZERO` instead of `VAL false`)
  2. Disable shadowing check in `check.rs` → caught by `negative/01_shadowing.laras`
  3. Disable `merge_label_init` in `check.rs` → caught by `negative/05_jump_over_init.laras`
  4. Allow `i64 + u64` in `common_type` (`types.rs`) → caught by `negative/07_i64_u64_mismatch.laras`

## Self-Assessment (Contract Section 6)
- **Strongest plausible counterexample**: Single-pass forward-only label init tracking does not iterate to a fixed point on backward `jump` loops, and `skip_to_label` only descends through top-level function body statements.
- **Untested assumption**: No machine-checked refinement proof links the Rust `laras-semantic` crate to Lean `Semantic.*`; agreement is established via differential testing + exhaustive `u8` enumeration.
- **Alternative explanation for passing result**: Shared design between Lean and Rust checkers could share an edge case; mitigated by Helium's independent fixtures frozen before implementation.
- **Impact on callers**: `laras` CLI adds `check <file>` and `eval <file> <fn> [args]`.
- **Refuting command**: `./tools/replay_m02.sh`.

## Non-Blocking Residual Risks (from Helium Medium Review)
1. Minor unused simp argument warning (`hw.2.1`) at `formal/Semantic/Proofs.lean:21:16`.
2. Forward-only `merge_label_init` and top-level-only `skip_to_label` in `eval`.
3. Differential testing rather than machine-checked Lean-to-Rust refinement proof.
4. `i64 * i64` / `u64 * u64` checked/wrapping math relies on `i128` (`u64::MAX^2` exceeds `i128::MAX`, so `checked_mul` traps `Overflow` properly).

## Next Executable Action
Proceed to **M03 / PO-03**: lower typed AST to typed semantic CFG with explicit failure edges, source origins, dominance/join validation, and small-step simulation.
