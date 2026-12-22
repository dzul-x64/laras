# M03 / PO-03 Checkpoint

**Date:** 2026-12-19  
**Base HEAD:** `8a5a96cedf1925fbfa2cbfce4b637042c8612c7c`  
**Status:** **PASS** (typed semantic CFG IR with explicit failure edges & 4-way equivalence)  
**Assurance label:** experimental (PO-03 stage only; not yet composed into M08 end-to-end certificate)  
**Next milestone:** **M04 / PO-05** (machine IR with virtual operands, register views, flags, implicit operands, feature gating, and ISA lowering proofs)

## Roles Actually Executed
- **Neon Medium** (orchestrator / implementer): `formal/Sir/*`, `formal/SirCheck.lean`, `compiler/crates/sir/*`, `laras emit-sir` / `laras eval-sir`, `tools/replay_m03.sh`, `docs/ledger.md`.
- **Helium Medium** (`Gemini Helium (Medium)` subagent):
  - Independent Reviewer (`fdf58c9c-d618-4c2e-b760-3e8171efb7ab`): **Overall Verdict: PASS**, zero blockers, 3/3 mutation controls caught, 5 non-blocking residual risks noted below.

## Verification Evidence
- `./tools/replay_m03.sh` → `M03 replay OK (validated=8 four_way_eval=47)`
  - Lean `formal/`: `Build completed successfully (42 jobs)`, `lean_hygiene=OK`
  - `#print axioms` on 8 `Sir.Proofs` theorems: `[propext, Classical.choice, Quot.sound]` only
  - Rust `compiler/`: all tests pass (incl. `exhaustive_u8_sir_vs_source_65536_pairs` & `negative_cfg_validator_cases`); `rust_external_deps=0`
  - 8/8 positive fixtures validated by both Lean `sir_check validate` and Rust `laras emit-sir` (byte-deterministic across 2 runs)
  - 47/47 positive cases agreed **4-way**: Lean Source == Rust Source == Lean SIR == Rust SIR == expected `VAL`/`TRAP`
- Helium Medium mutation controls in `/tmp/m03-review/`:
  1. Reverse binary operand order (`rhs` before `lhs`) in `lower.rs` → caught by `left_to_right_trap(0, 255)` (`TRAP OVERFLOW` vs `TRAP DIV_BY_ZERO`)
  2. Swap `ok_next` and `trap_bb` on `CheckedBin` in `lower.rs` → caught by `UNINIT_USE bb2 %2` & `exhaustive_u8_sir_vs_source_65536_pairs`
  3. Disable predecessor-join uninit check in `validate.rs` → caught by `negative_cfg_validator_cases`

## Self-Assessment (Contract Section 6)
- **Strongest plausible counterexample**: `formal/Sir/Proofs.lean` proves `checkedAdd_u8_sir_simulation` and `wrappingAdd_u8_sir_simulation` over canonical hand-written `SirFn`s rather than proving universal `lowerModule` semantic preservation over arbitrary `TypedModule`s.
- **Untested assumption**: `validateSirFn` uses bounded fixpoint fuel (`blocks.len() * 4 + 8`) and checks full `bool` typing on `logNot`/`branch` without re-checking every operand/return type equality.
- **Alternative explanation for passing result**: Shared lowering structure between Lean and Rust SIR; mitigated by independent M02 frozen oracle manifest & 4-way differential evaluation.
- **Impact on callers**: `laras` CLI adds `emit-sir <file>` and `eval-sir <file> <fn> [args]`.
- **Refuting command**: `./tools/replay_m03.sh`.

## Non-Blocking Residual Risks (from Helium Medium Review)
1. `uninit_join` witness tests `SirTerm::Ret`, not an instruction-level uninit read inside `SirInstr`.
2. Rust `eval.rs` returns `SirOutcome::Trap(r)` directly without stepping into `trap_bb`.
3. Canonical simulation theorems rather than general `lowerModule` refinement proof.
4. Fixed dataflow iteration fuel without convergence proof.
5. Partial SIR type re-checking across `copy`/`pureBin`/`wrapBin`/`checkedBin`/`ret`/`call`.

## Next Executable Action
Proceed to **M04 / PO-05**: define target Machine IR with virtual operands, register views, flags (`CF`/`OF`/`ZF`/`SF`), implicit operands, feature gating, and lowering proofs against the qualified x86-64 subset.
