# M13+ / PO-12 Checkpoint

**Date:** 2026-12-19  
**Base HEAD:** `8a5a96cedf1925fbfa2cbfce4b637042c8612c7c`  
**Status:** **PASS** (explicit extension matrix: authorized narrow contracts + honest `DEFERRED` rows)  
**Reviewer:** Helium Medium (`d7b3c19a-b4d9-4e5b-a14e-e803d6d24720`) — **PASS**

## Verification Evidence
- `./tools/replay_m13.sh` → `M13 replay OK (ext_matrix_and_deferrals=OK)`
- Lean `formal/Ext*`: 9 jobs built, `lean_hygiene=OK`, standard/zero axioms (`Ext.avx512_deferred`, `Ext.atomic_load_release_rejected`).
- Rust `compiler/crates/ext`: `#![no_std]` + `alloc`, 0 external deps, 1/1 unit test passed.
- Matrix: `docs/M13_EXTENSION_MATRIX.md` authorizes `fpF64CanonicalNan`, `simdSse2Lane128`, `atomicAcqRel` and explicitly marks `avx512`, `aarch64Target`, `riscv64Target`, `relaxedWeakMemory` as **DEFERRED**.
- Mutation control: allowing `ExtRow::Avx512` in `require_authorized` → **CAUGHT** (`extension_matrix_contracts_and_deferrals`).
