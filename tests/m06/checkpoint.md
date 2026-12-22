# M06 / PO-07–08 Checkpoint

**Date:** 2026-12-19  
**Base HEAD:** `8a5a96cedf1925fbfa2cbfce4b637042c8612c7c`  
**Status:** **PASS** (verified x86-64 encoder/decoder, strict displacement bounds, distinct `ud2`/`int3`, narrow ELF64 object writer, and `objdump`/`nasm` cross-checks)  
**Assurance label:** experimental (PO-07–08 stage only; not yet composed into M08 end-to-end certificate)  
**Next milestone:** **M07 / PO-09** (pinned external linker `ld` + verified ELF64 executable artifact validator and tamper rejection)

## Roles Actually Executed
- **Neon Medium** (orchestrator / implementer): `formal/Encode/*`, `formal/Encode.lean`, `compiler/crates/encode/*`, `laras emit-obj`, `tools/replay_m06.sh`, `docs/ledger.md`.
- **Helium Medium** (`Gemini Helium (Medium)` subagent):
  - Independent Reviewer (`739f5bbb-d8c6-4823-899d-49e320151fa0`): **Verdict: PASS**, zero blockers, 3/3 mutation controls caught.

## Verification Evidence
- `./tools/replay_m06.sh` → `M06 replay OK (obj_verified=true nasm_match=true)`
  - Lean `formal/`: `Build completed successfully (9 jobs)`, zero warnings, `lean_hygiene=OK`
  - `#print axioms` on 19 `Encode.Proofs` theorems: only `[propext, Classical.choice, Quot.sound]` (or no axioms)
  - Rust `compiler/`: all tests pass (incl. 16 `add8` + 256 `add64` exhaustive pairs, boundary `rel8`/`rel32`, `ud2` vs `int3`, ELF64 validation); `rust_external_deps=0`
  - `objdump -d -M intel` cleanly disassembles emitted 512-byte ELF64 `.o` (`checked_add_u8`, 18-byte `.text`)
  - `cmp` confirms byte-for-byte exact match between emitted `.text` and `nasm -f bin`
- Helium Medium mutation controls in `/tmp/m06-review/` (cleaned up):
  1. Break `rel8` upper bound (`127` → `200`) in `x64.rs` → caught (`boundary_displacements_and_trap_vs_int3` FAILED)
  2. Swap `Ud2` bytes (`[0x0F, 0x0B]` → `[0xCC]`) in `x64.rs` → caught (both `boundary_displacements_and_trap_vs_int3` and `elf64_rel_emit_validate_and_reject_corrupt_machine` FAILED)
  3. Corrupt `EM_X86_64` to `3` in `elf.rs` → caught (`elf64_rel_emit_validate_and_reject_corrupt_machine` FAILED with `BadMachine(3)`)

## Non-Blocking Residual Risks
1. `add64RR` and `mov64Imm32` are proved by concrete witnesses in Lean (exhaustively tested for all 256 `add64RR` pairs in Rust).
2. Lower-bound `-2147483649` rejection theorems for `rel32`/`imm32` are omitted (`isInt32` is shared).
3. `checkElf64RelHeader` in `formal/Encode/X64.lean` is not yet referenced by a theorem.

## Next Executable Action
Proceed to **M07 / PO-09**: pin external linker (`ld`), validate linked ELF64 executables (`formal/Link/*`, `compiler/crates/link/`) for entry point, `PT_LOAD` ranges/permissions (W^X), reachable `.text` bytes matching validated code, and reject tampering (flipped byte / injected code / bad permissions).
