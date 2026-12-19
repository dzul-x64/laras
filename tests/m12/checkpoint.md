# M12 / PO-04 Checkpoint

**Date:** 2026-12-19  
**Base HEAD:** `8a5a96cedf1925fbfa2cbfce4b637042c8612c7c`  
**Status:** **PASS** (trap- and exact-preserving constant folding with universal Lean soundness proof)  
**Reviewer:** Helium Medium (`d7b3c19a-b4d9-4e5b-a14e-e803d6d24720`) — **PASS**

## Verification Evidence
- `./tools/replay_m12.sh` → `M12 replay OK (trap_preserving_opt=OK)`
- Lean `formal/Opt*`: 9 jobs built, `lean_hygiene=OK`, standard axioms (`Opt.foldConst_sound`, `Opt.exact_never_folded`).
- Rust `compiler/crates/opt`: `#![no_std]` + `alloc`, 0 external deps, 1/1 unit test passed.
- Mutation control: changing `if rx + ry < 256` to `if true` in `opt/src/lib.rs` → **CAUGHT** (`trap_and_exact_preserving_const_fold`: expected `TrapOverflow`, got `Ok(44)`).

## Non-Blocking Residual Risks
- Covers `u8` checked/wrapping add folding; full multi-pass report CLI not yet added.
