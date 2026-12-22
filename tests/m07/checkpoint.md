# M07 / PO-09 Checkpoint

**Date:** 2026-12-19  
**Base HEAD:** `8a5a96cedf1925fbfa2cbfce4b637042c8612c7c`  
**Status:** **PASS** (pinned external linker `GNU ld 2.44` + verified ELF64 executable validator & file-level tamper rejection)  
**Assurance label:** experimental (PO-09 stage only; composed into M08 certificate)  
**Next milestone:** **M08 / PO-10** (end-to-end composed proof for the delimited `checked_add_u8` slice)

## Roles Actually Executed
- **Neon Medium** (orchestrator / implementer): `formal/Link/*`, `formal/Link.lean`, `compiler/crates/link/*`, `laras verify-exec`, `tools/replay_m07.sh`, `docs/ledger.md`.
- **Helium Medium** (`Gemini Helium (Medium)` subagent):
  - Independent Reviewer (`eb880ee5-a854-4e20-ab15-8ebfbcaf504a`): **Verdict: PASS**, zero blockers, 3/3 mutation controls caught.

## Verification Evidence
- `./tools/replay_m07.sh` → `M07 replay OK (exec_verified=true tampers_rejected=3)`
  - Lean `formal/`: `Build completed successfully (9 jobs)`, `lean_hygiene=OK`
  - `#print axioms` on 6 `Link.Proofs` theorems: `[propext, Classical.choice, Quot.sound]` only
  - Pinned linker: `GNU ld (GNU Binutils) 2.44` (`-m elf_x86_64 -nostdlib -e checked_add_u8`)
  - Validated executable: `entry=0x401000 bytes=4640 text=18 sha256=c97ad0fc89a1019cc50c0fe4e9e630015d38442db6a7255d8b07e5879cb321f0`
  - File-level tamper controls: `t1_flip -> CodeMismatch`, `t2_rwx -> WritableExecutable(1)`, `t3_entry -> EntryNotExecutable`
- Helium Medium mutation controls in `/tmp/m07-review/` (cleaned up):
  1. Disable `WritableExecutable` check → caught (`left Ok(4194424) != right Err(WritableExecutable(0))`)
  2. Disable `expected_text` equality check → caught (`left Ok(4194424) != right Err(CodeMismatch)`)
  3. Disable `entry_off` check → caught (`left Ok(5242880) != right Err(EntryNotExecutable)`)

## Non-Blocking Residual Risks
1. `wx_always_rejected` covers a singleton `[p]` rather than arbitrary `List Phdr`.
2. Minor model/impl tie-break divergence if multiple executable `PT_LOAD` segments overlap `e_entry` (Lean picks first, Rust picks last).
3. Unused local `have h1` binding in `wx_always_rejected`.

## Next Executable Action
Complete **M08 / PO-10** replay (`tools/replay_m08.sh`), Helium Medium review, and checkpoint.
