# All-Batches Micro-Task Optimization Plan

> **For agentic workers:** Executing inline via `superpowers:executing-plans` on `main`. Each micro-task must pass `G2 == G3` byte-identical (`--no-cache`) and `--timing` before moving on.

**Goal:** Cut cold `-O2` self-compile from `1,491.6 ms` (`e2b796a`) down aggressively across Batch A (low-risk `opt_ns`/`lower_ns`), Batch B (`codegen_ns`/`pack_ns`), Batch C (`lexer`/`verify`/`source_start`), and Batch D (multi-core backend / lowered-TAC shard pipeline), while keeping warm `-O2` at `~22 ms` and `G2 == G3` byte-identical.

**Baseline (`e2b796a`):** `1,067,277 B`, `204` modules, `127,659` TAC ops, cold `-O2` `1,491.6 ms` (`lower=780.2 ms`, `opt=303.9 ms`, `verify=98.4 ms`, `codegen=207.7 ms`, `pack=37.6 ms`, `read=30.5 ms`, `write=16.9 ms`), warm `-O2` `22.8 ms` (`read=0.16 ms`), `G2 == G3` `1,670,522 B`.

## Global Constraints
- `main` only; no pushes unless requested (wait until end or explicit request).
- Keep `tac_verify` / `verify_with_location` **ALWAYS enabled** on `-O0`–`-O3`.
- Preserve Windows x64 (`is_linux == 0`) and freestanding (`is_linux == 2`) paths.
- Never overwrite `/tmp/laras-v3-dir/laras-native` in place (`cp` to `.next` + `chmod +x` + `mv`).
- Revert immediately any change that measures net-negative on `total_ns` / `cycles`.

## Batch A — Lowest Risk (`opt_ns` & `lower_ns`)
- [ ] **A1 (#1):** Convert `opt_safe_dce_function` in `compiler/ir/tac.laras` to **in-place write pointer** (`wr`/`rd`) — eliminates 5 `out_*` lists and 638K-word copy-back!
- [ ] **A2 (#2):** Hoist `op_*()` constants in `opt_unified_bb_pass` (`compiler/ir/tac.laras`) and reuse `reset_list` scratch where safe.
- [ ] **A3 (#3):** Hoist `op_*()` and `olen` in `opt_simplify_config` (`compiler/ir/tac.laras`) and skip functions with zero `jmp`/`br_false`/`label`.
- [ ] **A4 (#6):** Check if list pre-allocation helper exists in `alloc.list`; if not, record gap and skip cleanly.

## Batch B — `codegen_ns` & `pack_ns` (`compiler/backend/tac_x64.laras`)
- [ ] **B1 (#4):** Add fast 2/3/4-byte inline emit helpers or fuse hot consecutive `b_u8` sequences in `compiler/backend/tac_x64.laras`.
- [ ] **B2 (#5):** Reuse per-function scratch lists (`p_position`/`p_kind`/`p_tgt` / local maps) in `compiler/backend/tac_x64.laras` instead of allocating/freeing per 704 functions.
- [ ] **B3 (#9):** Batch/stream `pack_elf64` / `publish` copy check in `compiler/driver/native_cc.laras`.

## Batch C — `lexer`, `verify_ns`, `source_start`
- [ ] **C1 (#7):** Optimize hot ASCII whitespace/identifier/number loops in `compiler/frontend/lexer.laras:tokenize_lines`.
- [ ] **C2 (#8):** Fast-path straight-line functions (0 `jmp`/`br_false`) inside `verify_with_location` in `compiler/ir/tac.laras` while keeping every safety check active.
- [ ] **C3 (#10):** Cache last `(mod_start, mod_end, base)` hint in `compiler/ir/laras_to_tac.laras:source_start` to avoid repeated scans over 204 modules.

## Batch D — Multi-Core & Architectural
- [ ] **D1 (#11):** Wire `--verify-opt-slice` / `partition_fn_ranges` worker prototype & benchmark honestly vs `--jobs 1`.
- [ ] **D2 (#12):** Wire `LRT2` shard cache validation/dispatch foundation & record remaining requirements for full cross-module lowering split.
- [ ] **D3 (#13):** Assess streaming token-free lowering feasibility against LSP/E2/generic-expansion constraints and document decision honestly.
- [ ] **Final:** Run full verification matrix (`G2 == G3`, warm stat parity, `lto_verify`, `mod_shard_verify`, `laras verify std`, `laras doctor`), update `docs/benchmarks/bootstrap-baseline.md` Section 14.
