# M17 Checkpoint — Verified Object & Linked Executable (F04, F05)

- **Status**: PASS (F04 closed in both Rust `laras-link` and Lean `Link.ElfExec`/`Link.Proofs`)
- **Key Changes**:
  - `compiler/crates/link/src/lib.rs`:
    - Added `PT_DYNAMIC`, `PT_INTERP` rejection (`DynamicSegmentForbidden`).
    - Added unique executable `PT_LOAD` mapping check (`AmbiguousExecMapping`).
    - Fixed F04: checked `off + expected_text.len() <= matched_seg_file_end` (`TextExceedsExecSegment`), not merely `<= bytes.len()`.
    - Added unit tests for all 8 tamper controls (code byte flip, RWX, bad entry, text crossing segment end, truncated header, bad machine, `PT_DYNAMIC`, ambiguous overlapping exec mapping).
  - `formal/Link/ElfExec.lean` & `formal/Link/Proofs.lean`:
    - Mirrored all checks in `validatePhdrs`, `entryFileOffsetAndEnd`, and `validateArtifact`.
    - Proved `wx_in_list_rejected`, `text_crossing_segment_end_rejected`, `ambiguous_exec_mapping_rejected`, and `dynamic_segment_rejected` (standard Lean axioms only).
  - `docs/M08_ASSUMPTIONS_AND_TCB.md`: reconciled residual linker and loader trust.
- **Verification**:
  - `tools/replay_m17.sh`: `M17 replay OK (elf64_exec_f04_closed=OK tampers_rejected=8)`
