# M05 / PO-06 Checkpoint

**Date:** 2026-12-19  
**Base HEAD:** `8a5a96cedf1925fbfa2cbfce4b637042c8612c7c`  
**Status:** **PASS** (deterministic linear-scan register allocation, 16-byte frame alignment, spills vs `--no-spill`, aliasing, and System V call-boundary check)  
**Assurance label:** experimental (PO-06 stage only; not yet composed into M08 end-to-end certificate)  
**Next milestone:** **M06 / PO-07–08** (verified x86-64 encoder and narrow ELF64 object writer with independent `objdump`/`nasm` cross-checks)

## Roles Actually Executed
- **Neon Medium** (orchestrator / implementer): `formal/Regalloc/*`, `formal/Regalloc.lean`, `formal/RegallocCheck.lean`, `compiler/crates/regalloc/*`, `laras alloc-mir`, `tools/replay_m05.sh`, `docs/ledger.md`.
- **Helium Medium** (`Gemini Helium (Medium)` subagent):
  - Independent Reviewer (`bc6f60e7-15ea-48a0-977c-1a31d81ce077`): **Verdict: PASS**, zero blockers, 3/3 mutation controls caught.

## Verification Evidence
- `./tools/replay_m05.sh` → `M05 replay OK (validated=3 spill_check=OK)`
  - Lean `formal/`: `Build completed successfully (64 jobs)`, `lean_hygiene=OK`
  - `#print axioms` on 14 `Regalloc.Proofs` theorems: only `[propext, Classical.choice, Quot.sound]` (or no axioms)
  - Rust `compiler/`: all tests pass (incl. 4 `laras-regalloc` unit tests); `rust_external_deps=0`
  - 3/3 vertical-slice fixtures matched deterministically between Lean `regalloc_check` and Rust `laras alloc-mir`
  - High-pressure `--pool 2` spills (`spills>=1`) and `--pool 2 --no-spill` rejects with `SPILL_FORBIDDEN` in both Lean and Rust
- Helium Medium mutation controls in `/tmp/m05-review/` (cleaned up):
  1. Disable `cfg.allow_spill` check in `alloc_fn` (`linear.rs`) → caught (`high_pressure_spills_and_rejects_no_spill` FAILED)
  2. Disable `p1 == p2` conflict check in `validate_alloc` (`linear.rs`) → caught (`high8_and_call_boundary_and_conflict_checks` FAILED)
  3. Disable `CALLER_SAVED_REGS.contains(&r)` in `check_call_boundary` (`linear.rs`) → caught (`high8_and_call_boundary_and_conflict_checks` FAILED)

## Non-Blocking Residual Risks
1. `AllocConfig.requireFixedAbi` / `require_fixed_abi` is reserved and not yet enforced in `validateAlloc` / `validate_alloc`.
2. Only `alignFrame16_mod16` and `writeLow32_zero_extends` are universally quantified; remaining M05 theorems are concrete witness proofs.

## Next Executable Action
Proceed to **M06 / PO-07–08**: implement the verified x86-64 encoder and narrow ELF64 relocatable object writer (`formal/Encode/*`, `compiler/crates/encode/`), prove decode-after-encode round-trips, check boundary displacements and feature/REX restrictions, and cross-check against `objdump` and `nasm`.
