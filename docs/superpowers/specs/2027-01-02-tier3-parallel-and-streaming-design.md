# Tier 3 Design Spec: Parallel Backend (#11), Per-Module Lowered-TAC Shard Cache (#12), and Streaming Frontend (#13)

**Status:** Draft — ready for owner review before implementation.  
**Baseline:** `0e8e9ac` (`1.068.758 B`, `204` module edges, `127.881` TAC ops, `1.682.781 B` artifact; cold `-O2` `1.491,6 ms` unthrottled at `e2b796a`, warm `-O2` `22,8–29,1 ms` via `LRSM` stat manifest).  
**Related existing foundations:**
- `compiler/backend/native_image.laras:569` — `partition_fn_ranges(ops, req_jobs, out_starts, out_ends)`
- `compiler/ir/mod_shard.laras:227-320` — `LRT2` v2 lowered-TAC shard encoder/decoder (`MOD_SHARD_VERIFY: PASS (10/10 checks)`)
- `compiler/driver/native_cc.laras:285` — `parallel_lex_source` (`linux.spawn_argv` + `linux.wait_pid` pattern)
- `compiler/backend/fn_cache.laras:390` — `LRSM` stat manifest fast path

## Global Constraints

- `tac.tac_verify` / `verify_with_location` **must remain enabled** on `-O0`–`-O3` in every mode (`--jobs 1`, `--jobs N`, cached, streaming).
- Output must remain **byte-identical** across `--jobs 1`, `--jobs 2`, and `--jobs 4` (`G2 == G3`).
- Preserve Windows x64 (`is_linux == 0`) and freestanding (`is_linux == 2`) single-process paths; multi-process IPC is gated on `is_linux == 1`.
- Never overwrite `/tmp/laras-v3-dir/laras-native` in place (`cp` to `.next` + `chmod +x` + `mv`).
- Do not modify `bootstrap/C/` or `bootstrap/E1/`.
- Reap **every** spawned child PID via `linux.wait_pid(pid) == pid` and unlink all temp files on both success and failure paths.
- Keep `--jobs 1` as default until `--jobs 4` is measured strictly faster than `--jobs 1` on cold `-O2` self-compile.

---

## Spec #11 — Parallel Per-Function `verify` / `opt` / `codegen`

### Goal
Parallelize the `~610 ms` post-lowering backend pipeline (`opt_ns ≈ 304 ms` + `verify_ns ≈ 98 ms` + `codegen_ns ≈ 208 ms`) across `W = min(jobs, 8)` child processes on Linux x64 while preserving byte-identical ELF64 output and deterministic diagnostics.

### Why After Lowering (Not Before)
Once `lower_from_tokens` finishes, every function is a self-contained contiguous slice `[s_i, e_i)` delimited by `op_fn_begin` .. `op_fn_end`. Cross-function dependencies are restricted to:
1. Function call targets (`fid`, resolved via the global relocation table).
2. String literal pool offsets (`text_offs` / `text_lens`, read-only after `dedup_strings`).
3. Global entry point (`entry_fid`).

None of `verify`, local `opt` (`opt_unified_bb_pass`, `opt_simplify_config`, `opt_safe_dce_function`), or x64 function emission mutate another function's bytes.

### Pipeline
1. **Inline fallback threshold:** Stay inline (`jobs = 1`) when `is_linux != 1`, `jobs <= 1`, `ops.len() < 16384`, or `partition_fn_ranges` returns `1`.
2. **Global pre-pass (parent):**
   - Run `dedup_strings` once so `text_offs` / `text_lens` are immutable.
   - Partition `[0..ops.len())` with `partition_fn_ranges(ops, jobs, s, e)`.
   - Write one immutable binary snapshot `/tmp/laras-be-<tag>.tac` (header + `ops/dsts/a1s/a2s/tys` + `text_bytes/offs/lens`) via PACE-backed buffer.
3. **Worker mode (`--be-slice <tac_path> <s_off> <e_off> <opt_level> <out_slice>`):**
   - Load only `[s_off, e_off)` TAC slice + read-only `text_lens`.
   - Run `verify_with_location` (mandatory). On failure, write diagnostic `(err_code, fn_idx, offset)` and exit nonzero.
   - Run `optimize_tac` for the slice (local passes only; `opt_inline_leaf_small` runs in parent only when `opt_level >= 3`).
   - Re-run `verify_with_location` if `opt_changes > 0 or opt_level >= 3`.
   - Emit x64 machine code for every function in `[s_off, e_off)` into `code[]` plus **local relocation records** `(p_position, p_kind, p_tgt, p_label_fn, p_label_id)` and **function offset records** `(fid, local_off)`.
   - Write slice artifact atomically to `<out_slice>`.
4. **Canonical merge (parent):**
   - Wait for **all** `W` PIDs (`linux.wait_pid(pid) == pid`).
   - Inspect results strictly in canonical order `w = 0..W-1`; the **first** failing slice's diagnostic wins (matches single-threaded order).
   - Concatenate `code[0..W-1]`, shifting each slice's `p_position` and `function_offs` by `running_code_base`.
   - Run existing `resolve_relocations(...)` and `pack_elf64(...)`.
   - Unlink `/tmp/laras-be-<tag>.tac` and all `<out_slice>` files on both success and error paths.

### Safety & Correctness Invariants
- Cross-function call targets stay symbolic until the parent runs `resolve_relocations`, guaranteeing identical `call rel32` bytes regardless of worker completion order.
- If `linux.spawn_argv` fails mid-fanout, still reap already-spawned PIDs, unlink all temp files, and fall back to inline single-threaded execution (logged in `--timing` via `pbe=<code>`).
- No shared mutable files between workers; each worker owns a unique `<out_slice>` path.

### Expected Cost & Target
- TAC snapshot write/read + `W` spawns: `~25–40 ms`.
- Ideal 4-core backend compute: `~610 ms / 4 ≈ 155–220 ms` + `~35 ms` IPC = **`~190–255 ms`** (net **`−350 ms` on cold `-O2`**, dropping `~1.492 ms → ~1.140 ms`!).

### Acceptance Gates
1. `cmp` byte-identical output for `--jobs 1`, `--jobs 2`, and `--jobs 4` on `native_cc.laras` (`-O0` and `-O2`).
2. `G2 == G3` byte-identical with `--no-cache`.
3. Invalid-TAC / trap fixture under `--jobs 4` returns the **exact same exit code and diagnostic** as `--jobs 1`.
4. `NO_LEAKED_TEMP_FILES: PASS` on both success and forced worker failure.
5. Flip default `--jobs` **only** if `--jobs 4` beats `--jobs 1` on 3 consecutive cold `-O2` runs.

---

## Spec #12 — Per-Module Incremental Lowering & `LRT2` Shard Cache

### Goal
Stop re-lowering 203 unchanged modules on a 1-file edit (**target: `150–250 ms` incremental build** without whole-image cache hit) and enable parallel per-module lowering on cold builds.

### Root Blocker Today
`lower_from_tokens` (`compiler/ir/laras_to_tac.laras:5011`) currently lowers all 204 concatenated modules in one pass sharing:
- `function_names` + `fn_ht` (global function IDs `1..N`),
- `st_buffer` (global signatures, `type`/`enum` definitions, and constants),
- `text_bytes` / `text_offs` / `text_lens` (global string literal pool).

### Two-Phase Split Architecture
1. **Phase 1 — Global Interface Prescan (parent, fast & read-only):**
   - Scan each module's public declarations (`pub fn` signatures, `type`/`enum` names, constants) to produce a canonical **Interface Snapshot**:
     - `mod_id -> (content_hash, sig_digest)`
     - Global `fn_id` table assigned strictly in canonical `(mod_id, decl_order)` order (deterministic!).
     - Global `dep_digest(M) = mix(content_hash(M), sig_digest(direct imports of M))`.
   - Note: Editing a function *body* changes `content_hash(M)` **without** changing `sig_digest(M)`, so only module `M` is dirty! Changing a `pub fn` signature or `type`/`enum` invalidates `M` and its direct importers.
2. **Phase 2 — Per-Module Body Lowering (parallel workers + `.laras-cache/lrt2-<hash>.bin`):**
   - For each module `M`:
     - Cache key = `mix(compiler_fp, target_id, opt_level, dep_digest(M))`.
     - **Hit:** read verified `LRT2` shard (`mod_shard.decode_tac_shard`, checksum + magic + version + key).
     - **Miss:** spawn/run `--lower-shard` against module `M` + read-only Interface Snapshot, producing a local `LRT2` shard (local `ops/dsts/a1s/a2s/tys`, local `text_bytes`, `fn_begin` using assigned canonical `fid`, and `string_lit` using local `text_base = 0`).
     - Write shard atomically (`.tmp` + `linux.rename_at`).
3. **Phase 3 — Canonical Merge (parent):**
   - Concatenate shards strictly in canonical `mod_id = 0..M-1` order.
   - Relocate each shard's `string_lit` `a1` by running `text_base` (already supported by `mod_shard.decode_tac_shard`!).
   - Assign globally unique label IDs per module (`label_id += label_base`).
   - Run `tac_verify` on the merged TAC (mandatory).

### Shard v2 Extension Required
Current `LRT2` (`compiler/ir/mod_shard.laras:227-320`) already relocates `fn_begin` and `string_lit`. Before activating Spec #12, add:
- `op_label`, `op_jmp`, `op_br_false` relocation by `label_base` (add `label_count` to the `LRT2` header, bump version `2 → 3` or store in a reserved header slot).
- `sig_digest` field in the shard header for self-validation.

### Failure & Fallback Policy
- Corrupt, truncated, wrong-key, or wrong-compiler-fingerprint shard → silently unlink and rebuild that module.
- Any module lowering error → abort fanout, reap all active PIDs, report first diagnostic in canonical `mod_id` order.
- Whole-image `LRSM` stat-manifest fast path (`~22 ms`) continues to run **before** Phase 1 whenever nothing changed at all.

### Acceptance Gates
1. Cold `--jobs 1 == --jobs 4` byte-identical on `native_cc.laras` (`-O0` and `-O2`).
2. Editing 1 function body in 1 module triggers **exactly 1** shard miss (203 hits) and matches a clean `--no-cache` build byte-for-byte.
3. Editing 1 `pub fn` signature invalidates the owner module + all direct importers and rejects callers with mismatched types/arity.
4. Flipping 1 bit in any cached `LRT2` shard falls back cleanly without failing the build.
5. `LSP_VERIFY` parity preserved.

---

## Spec #13 — Streaming Token-Free Frontend (Optional Long-Term)

### Goal
Eliminate the 4 full-program token arrays (`kinds`, `vals`, `sts`, `lens` — `~215 ms` lexing + `~10–15 MB` peak memory) by feeding tokens directly from a bounded lookahead cursor (`K = 4` tokens) into recursive-descent lowering.

### Constraints & Why This Is Highest Risk
1. **Macro-like source rewrites:** `lower_from_tokens` (`laras_to_tac.laras:5012-5027`) runs `has_lambda` / `expand_lambdas` and `has_generic_or_trait` / `expand_generic_and_traits` when `modules.len() <= 4`. A streaming cursor must either:
   - Keep the existing buffered path for single-file inputs that contain lambdas/generics/traits, **or**
   - Expand lazily per function declaration.
2. **Global prescan:** `prescan_fns` needs to see all function signatures before lowering bodies. Streaming requires a fast **signature-only scanner** (skips `{...}` / indented bodies without allocating token arrays!) followed by the streaming body pass.
3. **LSP & diagnostics:** `LSP_VERIFY` relies on exact `(byte_offset, line, col)` spans from tokens; the bounded ring-buffer cursor must store `(kind, val, start, len)` identically for every lookahead slot.

### Recommended Incremental Design (No Big-Bang Rewrite)
1. **Interface:** Introduce a tiny 4-slot ring buffer `TokStream` (`peek(0..3)`, `advance()`, `save()`/`restore()` not allowed beyond `K = 4`!).
2. **Dual-path migration behind `--stream-fe` (opt-in flag):**
   - Implement `lexer.next_token(source, cur_pos, ind_stack, out_tok)` reusing the inlined ASCII checks from `0e8e9ac`.
   - Start with the **signature prescan pass** (zero token arrays allocated!).
   - Migrate expression/statement parsing only where lookahead `<= 4` (if any construct needs arbitrary backtracking, keep a narrow local slice buffer for that construct only).
3. **Differential parity harness:** For every file in `compiler/` and `examples/`, compare TAC output of `--stream-fe` against the buffered frontend **instruction-for-instruction** (`ops/dsts/a1s/a2s/tys`). Zero mismatches allowed before making it default.

### Expected Cost & Target
- Single-core `lower_ns` savings: **`~150–220 ms`** (removes token array alloc/write/read and halves cache misses in frontend).
- Peak frontend memory: **`~12 MB → < 256 KB`**.

### Risk Assessment & Recommended Order
| Spec | Complexity | Risk | Single-file Edit Benefit | Cold 4-Core Benefit | Recommended Priority |
|---|---|---|---|---|---|
| **#11** Parallel Backend | Medium | Medium | Small (if backend runs) | **`−300 to −380 ms`** | **1st (lowest effort for big cold win)** |
| **#12** `LRT2` Shard Cache | High | High | **`~150–250 ms` total** | **`−300 to −450 ms`** | **2nd (best developer loop win)** |
| **#13** Streaming Frontend | Very High | Very High | Single-core `−150–220 ms` | Complementary to #12 | **3rd (only after #11 & #12)** |
