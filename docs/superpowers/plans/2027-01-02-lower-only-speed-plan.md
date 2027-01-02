# Lower-Only Compile Speed Optimization Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Reduce cold `-O2` `lower_ns` (`~955 ms`, 51% of total compile time on 204 modules / 1.10 MB / 131.5K TAC ops) while preserving 100% byte-identical output and always-on `tac_verify`.

**Architecture:** First split the `lower_ns` black box into three exact measurements (`lex_ns`, `prescan_ns`, `body_ns`) so every change is guided by real numbers instead of guesses. Next apply three low-risk, isolated constant-factor wins in `tokens.laras` (`length`-dispatched `kw_code`) and `laras_to_tac.laras` (hoisted opcodes in `last_def_index`, fast-reject `find_imported_constant_value`, local cursor/hoist in `source_start`/`find_constant`), verifying byte-identical `G2 == G3` after each task and reverting any task that measures neutral or net-negative. Finally, define the safe incremental boundary for splitting `lower_from_tokens` to connect with the existing `LRT3` shard format (`compiler/ir/mod_shard.laras`).

**Tech Stack:** Self-hosted Laras native compiler (`linux-x64`), `tac_x64` backend, `perf stat` / `--timing`, `cmp` byte-identity verification.

**Spec:** [docs/superpowers/specs/2027-01-02-tier3-parallel-and-streaming-design.md](../specs/2027-01-02-tier3-parallel-and-streaming-design.md) and [docs/benchmarks/bootstrap-baseline.md](../../benchmarks/bootstrap-baseline.md) (Section 14).

## Global Constraints

- Work only on branch `main`.
- Keep `tac.tac_verify` / `verify_with_location` **ALWAYS enabled** on `-O0`–`-O3` in all modes.
- Every accepted task must preserve **`G2 == G3` byte-identical** (`--no-cache`) against the pre-task binary (or document why codegen legitimately changed size/bytes while keeping identical semantics & passing all parity checks).
- Preserve Windows x64 (`is_linux == 0`) and freestanding (`is_linux == 2`) paths.
- Never overwrite `/tmp/laras-v3-dir/laras-native` in place (copy to `.next`, `chmod +x`, then `mv`).
- Never mass-inline `tac_state.tk_at` (561 call sites) — already measured net-negative (`+54 KB` binary, slower I-cache).
- Never revert to `last_def_index_cached` state-slot tracking — already measured net-negative (`892 ms → 1,122–1,620 ms`).
- Benchmark rule: compare 3× back-to-back runs (`--no-cache --timing`) plus `perf stat` (`cycles`/`instructions`/`IPC`) before keeping or reverting a task.

## Review Focus

- **Keyword boundary & prefix collisions:** In `kw_code`, identifiers like `format`, `info`, `pub_x`, `match_all`, `u64_val`, `err_code`, `ok_flag` must still return `0` (identifier), never a keyword code.
- **Cross-module `pub const` resolution:** Optimizing `find_imported_constant_value` must still resolve constants declared in any module order in the joined buffer and reject private (non-`pub`) constants.
- **Invalid program diagnostics:** Errors during lexing (`90`), missing `main` (`91`), type mismatch (`40`), unknown name (`83`), and `prescan_fns` errors (`93`) must return the exact same exit code and span.
- **`last_def_index` non-defining ops:** Every non-defining opcode excluded today (`label`, `jmp`, `br_false`, `param`, `ret`, `fn_end`, `print_*`, `byte_set`, `word_set`, `list_set`, `list_add`, `list_free`, `sb_*`) must remain excluded after hoisting.
- **Empty / single-module / Windows paths:** All changes inside `tokens.laras` and `laras_to_tac.laras` must stay platform-independent (no `linux.*` calls) and handle `offset == 0` and empty inputs cleanly.

---

### Task 1: Measure `lex_ns`, `prescan_ns`, and `body_ns` Inside `lower_ns`

**Files:**
- Modify: `compiler/ir/laras_to_tac.laras:5001-5050`
- Modify: `compiler/backend/native_image.laras:450-480` (optional print-only helper or extra timing slot only when `--timing` is set)

**Interfaces:**
- Consumes: `native_image.clock_ns()` (or caller-provided `List<u64>` timing buffer when `out_entry` is untouched)
- Produces: Exact printed breakdown `LOWER_SPLIT lex_ns=... prescan_ns=... body_ns=... total_lower_ns=...` from a single disposable measurement run (no change to default CLI output format).

- [ ] **Step 1: Add temporary breakdown timing around `lexer.tokenize_lines`, `prescan_fns`, and the body loop in `lower_tokens` / `lower_from_tokens`**
  - Keep existing `TIMING` line unchanged so existing parsers never break.
  - Print `LOWER_SPLIT ...` only on the disposable measurement build (or behind `--timing` using `println`).
- [ ] **Step 2: Build G1 (`-O2 --no-cache`) and run 3× back-to-back self-compile timings**
  - Command: `timeout 30 /tmp/laras-g1.bin compiler/driver/native_cc.laras linux-x64 /tmp/laras-m.bin -O2 --no-cache --timing`
  - Record median `lex_ns`, `prescan_ns`, `body_ns`, and percentage of `lower_ns`.
- [ ] **Step 3: Revert temporary `println` before Task 2 (or keep clean if gated cleanly)**
  - Expected: clear ranking showing which of `lex_ns`, `prescan_ns`, `body_ns` deserves the bulk of optimization effort.

---

### Task 2: Length-Dispatched Keyword Lookup in `tokens.kw_code`

**Files:**
- Modify: `compiler/frontend/tokens.laras:59-165`
- Test: `compiler/laras_native/stream_lexer_verify.laras`

**Interfaces:**
- Consumes: `word_eq(source: string, start: u64, length: u64, pattern: string) -> u64`
- Produces: `pub fn kw_code(source: string, start: u64, length: u64) -> u64` with identical return codes for every keyword and `0` for all identifiers.

**Why:** Currently `kw_code` runs ~30 sequential `word_eq` calls for **every identifier token** across all 204 modules / 1.10 MB (both buffered `tokenize_range` and streaming `next_token`). Branching on `length` first (`if length < 2 or length > 8: return 0`, then `if length == 2: ...`, `elif length == 3: ...`, ...) eliminates ~85% of calls immediately.

- [ ] **Step 1: Add keyword-prefix & boundary cases to `compiler/laras_native/stream_lexer_verify.laras`**
  - Cover all keyword lengths (`2..8`) plus near-misses (`fn_x`, `pub_a`, `u64_v`, `match_1`, `format`, `err_msg`, `ok_val`, `return_v`).
- [ ] **Step 2: Run baseline `stream_lexer_verify.laras`**
  - Command: `timeout 20 /tmp/laras-v3-dir/laras-native compiler/laras_native/stream_lexer_verify.laras linux-x64 /tmp/slv.bin -O2 --no-cache && /tmp/slv.bin`
  - Expected: `STREAM_LEXER_VERIFY: PASS`
- [ ] **Step 3: Rewrite `kw_code` in `compiler/frontend/tokens.laras` to dispatch strictly by `length` (with exact same keyword -> code mapping, preserving `if`/`elif` order)**
- [ ] **Step 4: Rebuild `G1 -> G2 -> G3` (`--no-cache`), verify `G2 == G3`, re-run `stream_lexer_verify.laras`, and measure 3× `lower_ns` + `perf stat` (`cycles`/`instructions`)**
  - Expected: measurable drop in `lex_ns` / `instructions` and identical `STREAM_LEXER_VERIFY` output.
- [ ] **Step 5: Commit (or revert if neutral/negative)**
  ```bash
  git add compiler/frontend/tokens.laras compiler/laras_native/stream_lexer_verify.laras
  git commit -m "perf(tokens): dispatch kw_code by identifier length"
  ```

---

### Task 3: Hoist Non-Defining Opcode Constants in `laras_to_tac.last_def_index`

**Files:**
- Modify: `compiler/ir/laras_to_tac.laras:137-152`

**Interfaces:**
- Consumes: `tac.op_*()` getters
- Produces: `pub fn last_def_index(ops: List<u64>, dsts: List<u64>, vreg: u64) -> u64` with identical semantics.

**Why:** On every `dsts.get(index) == vreg` hit, `last_def_index` currently evaluates up to 18 `tac.op_*()` function calls inline inside the loop. Hoisting those values to locals before the loop (or checking the single contiguous range where applicable) eliminates repeated call overhead with zero extra state or memory.

- [ ] **Step 1: Verify exact opcode numeric values in `compiler/ir/tac.laras` so no opcode is missed or misclassified**
- [ ] **Step 2: Hoist non-defining opcode locals before the `while index > 0:` loop in `last_def_index`**
- [ ] **Step 3: Rebuild `G1 -> G2 -> G3` (`--no-cache`), verify `G2 == G3`, verify invalid-program parity (`LARAS_40`, `LARAS_83`), and measure 3× `lower_ns` + `perf stat`**
  - Expected: lower `instructions` / `lower_ns`, identical compiled binary semantics.
- [ ] **Step 4: Commit (or revert if neutral/negative)**
  ```bash
  git add compiler/ir/laras_to_tac.laras
  git commit -m "perf(lower): hoist non-defining opcode checks in last_def_index"
  ```

---

### Task 4: Fast-Reject `find_imported_constant_value` and Hoist `klen`

**Files:**
- Modify: `compiler/ir/laras_to_tac.laras:1110-1140`

**Interfaces:**
- Consumes: `kinds`, `vals`, `sts`, `lens`, `modules`, `source`
- Produces: identical return value and `out_value` for `find_imported_constant_value`.

**Why:** `find_imported_constant_value` currently scans the entire `kinds` array calling `kinds.len()` on every iteration and `tac_state.tk_at(kinds, index)` up to 7 times per token position. Hoisting `klen := kinds.len()` and fast-rejecting with `if kinds.get(index).or(99) != 1: index = index + 1; continue` skips 99%+ of positions in a single indexed load.

- [ ] **Step 1: Check all callers of `find_imported_constant_value` via `git grep -n find_imported_constant_value compiler/`**
- [ ] **Step 2: Hoist `klen := kinds.len()`, `target_first := str.at(source, target_offset)`, and fast-reject `kinds.get(index).or(99) != 1` before inspecting `index + 1..6`**
- [ ] **Step 3: Rebuild `G1 -> G2 -> G3` (`--no-cache`), verify `G2 == G3`, and measure 3× `lower_ns` + `perf stat`**
  - Expected: reduced `instructions` / `body_ns`, cross-module `pub const` resolution unchanged.
- [ ] **Step 4: Commit (or revert if neutral/negative)**
  ```bash
  git add compiler/ir/laras_to_tac.laras
  git commit -m "perf(lower): fast-reject scan in find_imported_constant_value"
  ```

---

### Task 5: Audit & Optimize Top `body_ns` Hotspots Identified by Task 1

**Files:**
- Modify: `compiler/ir/laras_to_tac.laras` (targeted only to the #1 function shown by Task 1's `LOWER_SPLIT` numbers)

**Decision Gate (do not guess before Task 1 runs):**
- If `prescan_ns` > 25% of `lower_ns`: optimize `prescan_fns` (`source_start` hoisting, `kinds.get(i).or(99)` fast-rejects, eliminating duplicate `hash_span` calls).
- If `body_ns` > 60% of `lower_ns`: inspect the top callers of `register_type`, `binding_index`, and `source_start`, and keep only changes proven faster by 3× `perf stat`.
- If `lex_ns` > 25% of `lower_ns` even after Task 2: investigate `consts.scan_string` / `consts.parse_uint` / `tokens.op2_code`.

- [ ] **Step 1: Re-run `LOWER_SPLIT` after Tasks 2–4**
- [ ] **Step 2: Apply ONE surgical change to the top remaining phase, verify `G2 == G3`, measure 3× `lower_ns` + `perf stat`**
- [ ] **Step 3: Keep & commit if strictly faster; revert immediately if neutral or slower**

---

### Task 6: Design Checkpoint for True Per-Module Lowering (`LRT3` Integration)

**Files:**
- Update: `docs/benchmarks/bootstrap-baseline.md` (Section 15)
- Optional design follow-up (requires owner sign-off before editing `lower_from_tokens` architecture)

- [ ] **Step 1: Run final verification suite on Linux x64**
  - `G2 == G3` byte-identical (`--no-cache`)
  - `WARM_STAT_PARITY_O2`
  - `MOD_SHARD_VERIFY` (15/15)
  - `STREAM_LEXER_VERIFY` (5/5) + `--stream-fe` parity
- [ ] **Step 2: Record exact before/after `lex_ns`, `prescan_ns`, `body_ns`, `lower_ns`, `cycles`, `instructions`, and `IPC` in `docs/benchmarks/bootstrap-baseline.md`**
- [ ] **Step 3: Present clear recommendation on whether splitting `lower_from_tokens` (Phase 1 global signatures → Phase 2 per-module `LRT3` cached lowering) is justified by the remaining `body_ns`**
