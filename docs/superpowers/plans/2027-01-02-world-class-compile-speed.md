# World-Class Compile Speed Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use `superpowers:subagent-driven-development` (recommended) or `superpowers:executing-plans` to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Drive Laras normalized self-compile throughput from `19.652 LOC/s` (`-O0`, `1.215 ms`) / `11.927 LOC/s` (`-O2`, `2.002 ms`) toward world-class systems-compiler targets (`≥ 100.000 LOC/s` / `≤ 240 ms` self-compile, `≤ 100 µs/fn` interim, `< 2,0 s` full bootstrap `--verify`) while keeping `tac_verify` always enabled and `G2 == G3` byte-identical.

**Architecture:** Attack remaining algorithmic and memory bottlenecks in strict measured order: (1) O(1) per-function `last_def_index` in `laras_to_tac.laras`, (2) pass-level profiling and fusion/gen-stamping of `optimize_tac` (`opt_ns` = `557 ms`) and `verify_with_location` (`verify_ns` = `150 ms`), (3) O(1) symbol/constant/module lookups (`find_constant`, `sym_h`, deduped `source_start`), (4) `codegen_ns` / `pack_ns` buffer pre-sizing, and (5) bootstrap pipeline & architectural options requiring owner approval.

**Tech Stack:** Pure Laras (`compiler/ir/laras_to_tac.laras`, `compiler/ir/tac.laras`, `compiler/backend/tac_x64.laras`, `compiler/backend/native_image.laras`, `tools/bootstrap/laras_bootstrap.laras`), Linux x86-64 native backend, `sudo perf stat`, `--timing` harness.

**Spec:** Baseline metrics in [docs/benchmarks/bootstrap-baseline.md](../../benchmarks/bootstrap-baseline.md) (`main` @ `8342489`).

## Global Constraints

- Work only on `main`; preserve existing user edits and inherited obligations (`M1–M5`, `S00–S20`).
- Keep `tac.tac_verify` / `verify_with_location` **ALWAYS enabled** on `-O0`–`-O3` (once inside `lower_tokens` on `-O0`; re-verified in `prepare_program` when `opt_level > 0`).
- Do NOT modify `bootstrap/C/pair_pin.txt`, `bootstrap/C/pair_verify.c`, `bootstrap/C/snapshot.c`, or `bootstrap/E1/`.
- Preserve Windows x64 (`is_linux == 0`) and freestanding (`is_linux == 2`) paths.
- Every task must prove: `G2 == G3` byte-identical fixed point, `lto_verify` (`-O0` and `-O2`), `laras verify std`, `laras doctor` (`LSP_VERIFY: PASS (13/13)`), and deterministic `perf stat` (`cycles`, `instructions`, `branches`, `branch-misses`).
- Rebuild installed `/tmp/laras-v3-dir/laras-native` via temp file + `mv` (never overwrite in place).

## Verified Reference Targets (Normalized, 2027-01-02)

Current Laras 18-module closure (`8342489`): **`23.877 LOC`**, **`1.001.637 B`**, **`704` static functions**, **`120.741` TAC ops**.

| Aspek | Laras Saat Ini (`8342489`) | Patokan Tercepat | Target Antara | Target Akhir |
|---|---:|---|---:|---:|
| **Self-compile throughput (`LOC/s`)** | `19.652` (`-O0`) / `11.927` (`-O2`) | V3/TCC/Jai (`100k–700k+ LOC/s`) | **≥ 40.000 LOC/s** (`≤ 600 ms` `-O0`) | **≥ 100.000 LOC/s** (`≤ 240 ms` `-O0`) |
| **Per-function (`µs/fn`)** | `1.726` (`-O0`) / `2.843` (`-O2`) | DMD (`~19,8 µs/fn`\*); Clang/Zig (`~80–89 µs/fn`\*) | **≤ 800 µs/fn** (`-O0`) | **≤ 100 µs/fn** (stretch: `≤ 20 µs/fn`) |
| **Program kecil (`hello`, `lto_verify`)** | **`9–15 ms` (`-O0`), `18 ms` (`-O2`)** | Luma/Dewdrop (`~10–50 ms`) | **Pertahankan ≤ 15 ms** | **≤ 10 ms** |
| **Bootstrap penuh (`install --verify`)** | `5.594 ms` (fast: `2.682 ms`) | — | **≤ 3.500 ms** (`fast ≤ 1.500 ms`) | **≤ 2.000 ms** |
| **Efisiensi backend** | `IPC 2,05–2,07`, `branch-miss 0,31–0,38%` | — | Pertahankan `IPC ≥ 2,0` | `branch-miss ≤ 0,4%` |

\* Angka presisi `19.8 µs/fn` (DMD) dan `88.9 µs/fn` (Zig) dari tangkapan layar belum terverifikasi di web publik; klaim umum yang terverifikasi: V `100k–700k LOC/s`, Dewdrop ~31 ms median, Luma ~50 ms, DMD jauh lebih cepat dari LLVM.

## Review Focus

1. **Stale generation entries in O(1) `last_def_index`:** A vreg reused or never defined in a new function must return `999999`, never the instruction index from a previous function.
2. **Non-defining TAC opcodes in `last_def_index`:** Side-effect-only opcodes (`op_label`, `op_jmp`, `op_br_false`, `op_param`, `op_ret`, `op_fn_end`, `op_print_*`, `op_byte_set`, `op_word_set`, `op_list_set`, `op_list_add`, `op_list_free`, `op_sb_*`) must never overwrite the last defining index for `dsts[i]`.
3. **Aliased/reused modules in `source_start`:** `source_graph.laras` calls `reuse()` which copies an earlier `src_start` into later `modules` slots; any deduped sorted index must preserve the exact maximum `start <= offset`.
4. **Shadowed local bindings in O(1) `sym_h`:** Inner-scope bindings with the same name hash must shadow outer ones and be restored cleanly on scope pop without corrupting the hash table.
5. **IR equivalence under `optimize_tac` pass fusion:** `opt_level == 1, 2, 3` must keep identical output values/traps/effects on `lto_verify`, `laras verify std`, and `G2 == G3` byte-identical self-host.

---

### Task 1: O(1) Per-Function `last_def_index` (Point 2)

**Files:**
- Modify: `compiler/ir/laras_to_tac.laras:136-155` (`last_def_index`, `last_def_type`)
- Modify: `compiler/ir/laras_to_tac.laras` (function-level reset on `op_fn_begin` and recording on defining `tac.emit_inst` calls)
- Test: Self-host `G1 -> G2 -> G3` + `lto_verify` (`-O0`, `-O2`) + `laras verify std` + `laras doctor`

**Interfaces:**
- Consumes: `ops`, `dsts`, `tys`, `st_buffer`
- Produces: Existing `pub fn last_def_index(ops, dsts, vreg) -> u64` and `pub fn last_def_type(ops, dsts, tys, vreg) -> u64` signatures remain **unchanged** for external callers; internal hot callers read an O(1) per-function `def_idx` / `def_gen` table (or `ops.len()` watermark guard).

- [ ] **Step 1: Measure exact share of remaining `947 ms` `lower_ns` spent in `last_def_index`**
  - Run a scratch ablation in `/tmp/prof_ld_o1` checking instruction delta via `sudo perf stat -e cycles,instructions,branches,branch-misses`.
  - Record baseline: `4,72 B` instr, `2,31 B` cycles, `650,5 M` branches, `lower_ns = 947 ms` (`-O0`).
- [ ] **Step 2: Implement O(1) `last_def` tracking with generation stamping**
  - Pack `def_gen` and `def_idx` per vreg (e.g., reset via `gen += 1` at `op_fn_begin` so zero O(V) clearing per function).
  - Verify Review Focus #1 (stale vreg returns `999999`) and #2 (non-defining ops excluded).
- [ ] **Step 3: Verify fixed-point & regression suite**
  - Run: `G1 -> G2 -> G3` (`-O2`), `cmp g2 g3`, `lto_verify` (`-O0`/`-O2`), `laras verify std`, `laras doctor`.
  - Expected: `G2 == G3 BYTE-IDENTICAL`, `PASS` on all checks.
- [ ] **Step 4: Benchmark with `perf stat` and commit**
  - Record new `-O0` and `-O2` `cycles`, `instructions`, `lower_ns`, `LOC/s`, `µs/fn`.
  - Commit on `main`: `perf(lower): O(1) gen-stamped last_def tracking`.

---

### Task 2: Profile & Speed Up `optimize_tac` (`opt_ns`: `557 ms` → `≤ 200 ms`, Point 3a)

**Files:**
- Modify: `compiler/ir/tac.laras:2865-2899` (`optimize_tac` and its 4 `-O2` passes: `global_values`, `opt_unified_bb_pass`, `opt_simplify_config`, `opt_safe_dce_function`)
- Test: `G1 -> G2 -> G3` (`-O2`) + `lto_verify` (`-O0`/`-O2`) + `laras verify std`

**Interfaces:**
- Consumes: `ops`, `dsts`, `a1s`, `a2s`, `tys`, `opt_level`
- Produces: Same `pub fn optimize_tac(...) -> u64` signature and semantics.

- [ ] **Step 1: Time each individual pass inside `optimize_tac` in a scratch dir**
  - Measure `global_values`, `opt_unified_bb_pass`, `opt_simplify_config`, and `opt_safe_dce_function` separately on `native_cc.laras` (120.741 TAC ops).
  - Rank passes by ms and instructions.
- [ ] **Step 2: Optimize the #1 and #2 hottest passes**
  - Replace any remaining O(N) / O(F²) scans with gen-stamped O(1) arrays or single-pass fusion.
  - Skip no-op rebuilds when a function/pass makes 0 rewrites.
- [ ] **Step 3: Verify Review Focus #5 + full suite**
  - Run `G1 -> G2 -> G3` (`-O2`), `cmp g2 g3`, `lto_verify` (`-O0`/`-O2`), `laras verify std`, `laras doctor`.
  - Expected: `G2 == G3 BYTE-IDENTICAL`, `opt_ns` materially reduced on `perf stat`.
- [ ] **Step 4: Commit on `main`**
  - `perf(opt): eliminate hotspots in optimize_tac`.

---

### Task 3: Speed Up `verify_with_location` (`verify_ns`: `150 ms` → `≤ 50 ms`, Point 3b)

**Files:**
- Modify: `compiler/ir/tac.laras:590-690` (`tac_verify`, `verify_with_location`)
- Test: Same verification suite; `tac_verify` **remains always enabled** on `-O0`–`-O3`.

- [ ] **Step 1: Audit allocations and per-function resets inside `verify_with_location`**
  - Check whether any table is reallocated or zero-filled per function instead of gen-stamped.
  - Check whether `-O0` runs `verify_with_location` once inside `lower_tokens` and `-O2` runs it again only because `optimize_tac` changed the IR (skip re-verify only if `optimize_tac` returned `0` changes!).
- [ ] **Step 2: Apply minimal fix**
  - Reuse buffers / gen-stamp tables and keep every safety check intact.
- [ ] **Step 3: Verify negative verifier tests + full suite**
  - Confirm `laras doctor` (`E2_ERR 42/52/53`), `laras verify std`, `lto_verify`, `G2 == G3`.
- [ ] **Step 4: Commit on `main`**
  - `perf(verify): reuse gen-stamped state in verify_with_location`.

---

### Task 4: O(1) `find_constant`, `sym_h`, and Deduped `source_start` (`lower_ns` → `< 350 ms`)

**Files:**
- Modify: `compiler/ir/laras_to_tac.laras` (`find_constant`, `binding_index`, `source_start`)
- Modify: `compiler/semantic/source_graph.laras` (optional: expose unique sorted start list without altering `modules` layout)

- [ ] **Step 1: Measure share of `find_constant`, `binding_index`, and `source_start` on post-Task-1 binary**
- [ ] **Step 2: Implement O(1) `find_constant` hash table (same trailer pattern as `fn_ht`)**
- [ ] **Step 3: Implement scoped O(1) `sym_h` lookup with undo-log rollback on scope exit (Review Focus #4)**
- [ ] **Step 4: Implement O(log M) binary search over unique sorted module starts (Review Focus #3)**
- [ ] **Step 5: Verify `G2 == G3`, `lto_verify`, `laras verify std`, `laras doctor`, `perf stat` and commit each sub-step independently.**

---

### Task 5: `codegen_ns` (`137–239 ms`) & `pack_ns` (`50 ms`)

**Files:**
- Modify: `compiler/backend/tac_x64.laras`
- Modify: `compiler/backend/native_image.laras`

- [ ] **Step 1: Pre-size `code` buffer proportionally to `ops.len()` (`ops.len() * 12`) to eliminate slab/list growth copies during emission.**
- [ ] **Step 2: Optimize `pack_ns` ELF header/section write path (avoid per-byte `add` loops).**
- [ ] **Step 3: Verify `G2 == G3`, `lto_verify`, `perf stat` and commit.**

---

### Task 6: Bootstrap Pipeline (`install` & `install --verify` → `< 2,0–3,5 s`)

**Files:**
- Modify: `tools/bootstrap/laras_bootstrap.laras`

- [ ] **Step 1: Time each phase of `command_install` (`mkdir/cp`, `g1`, `g2`, `g3`, `cmp`, parallel `laras`/`laras-lsp`, `mv`).**
- [ ] **Step 2: Replace redundant shell forks with single batched staging commands.**
- [ ] **Step 3: Measure `BOOT_FAST_MS` and `BOOT_VERIFY_MS` before/after.**
- [ ] **Step 4: Verify `BOOTSTRAP_INSTALL: PASS (fast G1)` and `PASS (G2 == G3 byte-identical)`, then commit.**

---

### Task 7 (Architectural Horizon — Requires Owner Decision Before Implementing)

These steps can push normalized throughput past **`100.000+ LOC/s` (`≤ 240 ms` self-compile)** and **`≤ 20–100 µs/fn`**:
1. **Default `fn_cache` incremental compilation** (reuse unchanged compiled functions across builds — warm builds drop to `< 100 ms`, similar to Luce warm `0,83 s` / Zig incremental).
2. **Parallel per-module lexing + lowering** (fork/worker threads across the 18 files on multi-core hosts; deterministic merge before codegen so `G2 == G3` stays byte-identical).
3. **AST-free / token-direct single-pass lowering** (like Dewdrop's zero-AST direct-to-SSA design, eliminating redundant intermediate arrays).
4. **Fast `install` using `g1 -O0`** (cuts fast `install` from `2,68 s` → `~1,8 s`, tradeoff: installed `laras-native` is `-O0` instead of `-O2` unless `--verify` is used).

Do NOT implement Task 7 items without explicit owner approval per item.
