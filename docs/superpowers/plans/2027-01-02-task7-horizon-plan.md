# Task 7 Architectural Horizon Implementation Plan (4 Points)

> **For agentic workers:** REQUIRED SUB-SKILL: Use `superpowers:subagent-driven-development` (recommended) or `superpowers:executing-plans` to implement this plan task-by-task **only after explicit owner sign-off on each architectural item**. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Push Laras from the current single-threaded algorithmic frontier (`1.095 ms` `-O0` / `21.805 LOC/s`, `1.632 ms` `-O2` / `14.631 LOC/s`, `2.801 ms` fast bootstrap / `5.080 ms` `--verify`) past world-class compiler targets: **`< 100 ms` warm incremental builds**, **`≤ 300–450 ms` cold multi-core self-compile**, **`≤ 240 ms` (`≥ 100.000 LOC/s`) single-pass architectural target**, and **`~1,8 s` fast bootstrap**.

**Architecture:** Four independent, owner-gated architectural steps ordered by risk/return: (1) fast `install` using `g1 -O0` (smallest change, immediate bootstrap win), (2) source-keyed default incremental `fn_cache` bypassing `lower_ns`/`opt_ns`/`verify_ns` on cache hits, (3) deterministic multi-process/worker parallel per-module lexing + lowering with canonical merge before codegen, and (4) single-pass token-direct / AST-free lowering eliminating intermediate copies.

**Tech Stack:** Pure Laras (`compiler/backend/fn_cache.laras`, `compiler/backend/native_image.laras`, `compiler/driver/native_cc.laras`, `compiler/ir/laras_to_tac.laras`, `compiler/semantic/source_graph.laras`, `tools/bootstrap/laras_bootstrap.laras`), Linux x86-64 `spawn_argv`/`wait_pid` (`op_spawn_argv`, `op_wait_pid`).

**Spec:** Current baseline in [docs/benchmarks/bootstrap-baseline.md](../../benchmarks/bootstrap-baseline.md) (`main` @ `de61b2a`). Prior completed plan: [2027-01-02-world-class-compile-speed.md](2027-01-02-world-class-compile-speed.md).

## Global Constraints

- Work only on `main`; preserve existing user edits and inherited obligations (`M1–M5`, `S00–S20`).
- Keep `tac.tac_verify` / `verify_with_location` **ALWAYS enabled** on uncached builds and on cache verification invariants (no unverified IR ever enters codegen).
- Do NOT modify `bootstrap/C/pair_pin.txt`, `bootstrap/C/pair_verify.c`, `bootstrap/C/snapshot.c`, or `bootstrap/E1/`.
- Preserve Windows x64 (`is_linux == 0`) and freestanding (`is_linux == 2`) paths — any Linux-only parallelism must fall back cleanly to the deterministic single-threaded path.
- Every item must keep **`G2 == G3` byte-identical** fixed point, `lto_verify` (`-O0` and `-O2`), `laras verify std`, and `laras doctor` (`LSP_VERIFY: PASS (13/13)`).
- Never enable implicit disk writes inside compiler libraries; default cache lives strictly in caller-controlled driver CLI (`native_cc.laras`) with `--no-cache` opt-out and deterministic invalidation.

## Review Focus

1. **Stale/poisoned cache hit (Point 2):** Any change to any imported module byte, compiler binary identity, target triple, or `opt_level` must miss cache cleanly; corrupt/truncated cache files must fall back to full compile with zero crash.
2. **Non-deterministic merge order in parallel lowering (Point 3):** Worker completion order must never affect `fid` assignment, string-pool `text_offs`, or emitted machine code bytes (`G2 == G3` must remain byte-identical across runs).
3. **Orphaned worker processes on syntax/semantic error (Point 3):** If any worker fails or is killed, the coordinator must reap all spawned PIDs with `wait_pid` and remove temporary shard files before returning the first canonical error cursor.
4. **Cross-module semantic parity in AST-free lowering (Point 4):** Forward calls, qualified `mod.fn`, `pub` visibility, `const` evaluation, `enum`/`struct` field checks, and negative diagnostics (`LARAS_40/42/52/53/82/83/92/93/95`) must match the existing `laras_to_tac` frontend.
5. **Bootstrap binary optimization level disclosure (Point 1):** If fast `install` ships an `-O0` `laras-native` binary, `--verify` must continue to ship the `-O2` `G3` binary with full `G2 == G3` parity, and `laras_bootstrap` output must explicitly state `(fast G1 -O0)`.

---

### Decision Matrix & Execution Order

| Urutan | Poin | Estimasi Dampak | Risiko | Biaya Kode | Perlu Persetujuan Owner |
|---:|---|---|---|---|---|
| **1** | **Point 4 (`g1 -O0` pada fast `install`)** | Fast `install`: `2.801 ms → ~1.800–2.100 ms` | Sangat rendah (binary `-O0` hanya 1,09× lebih lambat? Tidak — `-O0` compiler jalan lebih lambat ~1,5× saat dipakai user) | ~2 baris | Ya (tradeoff kualitas biner fast `install`) |
| **2** | **Point 1 (Default incremental `fn_cache`, source-keyed)** | Warm self-compile: `1.095 ms → < 100 ms` (**>10×**); warm project rebuild: `< 10 ms` | Sedang (invalidation key & atomic write) | ~120–180 baris | Ya (kebijakan disk cache default + lokasi path) |
| **3** | **Point 2 (Paralel per-module lexing + lowering)** | Cold self-compile (4 core): `1.095 ms → ~350–450 ms` (**~2,5–3×**) | Sedang–Tinggi (merge deterministik, `fid`/string pool, IPC file/pipe) | ~350–500 baris | Ya (arsitektur multi-worker & merge format) |
| **4** | **Point 3 (AST-free / token-direct single-pass lowering)** | Cold single-core self-compile: `836 ms → ~250–400 ms` (`≥ 40k–80k+ LOC/s`) | Tinggi (refactor inti `laras_to_tac.laras`) | Bertahap per sub-pass | Ya (refactor besar frontend) |

---

### Task 1: Fast Bootstrap `install` with `g1 -O0` (Point 4)

**Files:**
- Modify: `tools/bootstrap/laras_bootstrap.laras:370-390,415-425`

**Tradeoff to confirm:**
- Fast `install` builds `g1` with `-O0` (saving ~540 ms on `g1` itself, though `laras` and `laras-lsp` built immediately afterward by `g1 -O0` may run ~20–30% slower — **measure net end-to-end `BOOT_FAST_MS` before keeping!** If net time gets worse, revert immediately).
- `--verify` stays completely unchanged (`g1 -O0`, `g2 -O2`, `g3 -O2`, `cmp -s g2 g3`, installs `g3`).

- [ ] **Step 1: Benchmark baseline `BOOT_FAST_MS` (currently `2.801 ms`) vs `g1 -O0` variant**
  - Measure both `BOOT_FAST_MS` and resulting `laras-native` self-compile speed.
- [ ] **Step 2: Apply only if net `BOOT_FAST_MS` improves materially**
  - Update log line to `BOOTSTRAP_INSTALL: PASS (fast G1 -O0)`.
- [ ] **Step 3: Verify `install` and `install --verify` + commit.**

---

### Task 2: Source-Keyed Default Incremental `fn_cache` (Point 1)

**Files:**
- Modify: `compiler/backend/fn_cache.laras` (add `source_bundle_key` / binary payload header with magic, version, target, opt_level, compiler fingerprint, total source hash)
- Modify: `compiler/backend/native_image.laras:227-270` (`prepare_program_cached` → skip `compile_modules` on source-level cache hit; retain `tac_verify` on miss and integrity checksum on hit)
- Modify: `compiler/driver/native_cc.laras` (default cache dir `.laras-cache/` when writable, explicit `--no-cache` flag, atomic write via `.tmp` + `rename`)

**Interfaces:**
- Consumes: `source`, `modules`, `target`, `opt_level`, `compiler_version`
- Produces:
  - `fn_cache.compute_source_key(source: string, modules: List<u64>, target_id: u64, compiler_version: u64, opt_level: u64) -> u64`
  - `native_cc` flag: `--no-cache` (disables reading/writing default cache; used by bootstrap `G1/G2/G3` parity runs so fixed-point tests always execute cold!)

- [ ] **Step 1: Write negative & positive cache contract tests**
  - Test 1: cold compile writes valid cache entry and passes `lto_verify`.
  - Test 2: warm compile hits cache (`cache_hit=1`, `< 100 ms` on `native_cc.laras`, **byte-identical ELF** to cold compile).
  - Test 3: modifying 1 byte in any imported module invalidates cache (`cache_hit=0`).
  - Test 4: changing `-O0` ↔ `-O2` invalidates cache (`cache_hit=0`).
  - Test 5: truncating/corrupting cache file falls back cleanly to cold compile (`rc=0`).
- [ ] **Step 2: Implement `compute_source_key` + checksum-validated binary record in `fn_cache.laras`**
- [ ] **Step 3: Wire source-keyed fast path into `native_image.prepare_program_cached` and `native_cc.laras`**
  - Always pass `--no-cache` in `laras_bootstrap` parity steps (`g2`, `g3`).
- [ ] **Step 4: Run all 5 tests + `G2 == G3` + `laras verify std` + `laras doctor` + commit.**

---

### Task 3: Deterministic Parallel Per-Module Lexing & Lowering (Point 2)

**Files:**
- Modify: `compiler/semantic/source_graph.laras` (expose per-module slices/paths and topological index `0..M-1`)
- Create: `compiler/ir/mod_shard.laras` (serialize/deserialize per-module token stream + symbol summary + raw TAC shard with canonical module ID)
- Modify: `compiler/driver/native_cc.laras` (Linux x86-64 coordinator spawning up to `N_WORKERS` child processes with `op_spawn_argv` + `op_wait_pid`, deterministic sequential merge by module ID `0..M-1`)
- Fallback: Single-threaded `compile_modules` when `is_linux != 1`, `--jobs 1`, or module count `< 4`.

**Interfaces:**
- Produces:
  - Worker mode flag: `--shard-module <in.laras> <out.shard> <mod_id>`
  - Coordinator flag: `--jobs <N>` (default `1` until parity verified, then owner approves flipping default to CPU count `min(nproc, 4)`).

- [ ] **Step 1: Verify single-module shard round-trip equals monolithic `lower_unit` byte-for-byte**
  - Test on `lto_verify.laras` and 18-module `native_cc.laras` (`--jobs 1` vs monolithic).
- [ ] **Step 2: Implement `mod_shard.laras` (lex + token summary serialization)**
  - Start with parallel **lexing** first (lowest risk: zero cross-module symbol dependencies; proves spawn/wait/reap/cleanup plumbing cleanly).
- [ ] **Step 3: Extend to parallel per-module lowering with canonical `fid`/string-offset remap during merge**
  - Coordinator assigns canonical `fid` ranges and `text_offs` in strict module order `0..M-1`.
  - On any worker error, reap all remaining PIDs (Review Focus #3), clean temp shards, report lowest canonical error cursor.
- [ ] **Step 4: Verify `G2 == G3` byte-identical across `--jobs 1`, `--jobs 2`, `--jobs 4` + measure cold `perf stat` wall/user/sys time + commit.**

---

### Task 4: Incremental Single-Pass / AST-Free Lowering (`laras_to_tac.laras`, Point 3)

**Files:**
- Modify: `compiler/ir/laras_to_tac.laras`
- Modify: `compiler/frontend/lexer.laras`

**Strategy (phased, never a big-bang rewrite):**
- **Sub-task 4a:** Merge `prescan_fns` + `scan_type_enum_flags` into a **single pass** over `kinds` (eliminates one full 200k-token scan).
- **Sub-task 4b:** Replace `consts.hash_span` recomputation inside expression loops with cached token hash array populated once during lexing (eliminates redundant byte-by-byte string hashing on every identifier lookup).
- **Sub-task 4c:** Replace `binding_index` linear backward scan with O(1) scoped hash map + undo-log stack on block exit (Review Focus #4 from prior plan).
- **Sub-task 4d:** Replace `tac.emit_inst` 5-list `add` overhead with pre-sized parallel TAC buffers seeded from `kinds.len() / 2` (eliminates list growth reallocations/copies during lowering).
- **Sub-task 4e (Horizon):** Direct token-to-TAC streaming (no persistent `kinds`/`vals`/`sts`/`lens` arrays for completed modules).

- [ ] **Step 1: Implement Sub-task 4a (single-pass prescan + flags), verify `G2 == G3` + `perf stat`, commit.**
- [ ] **Step 2: Implement Sub-task 4b (lexer-cached token hashes), verify `G2 == G3` + `perf stat`, commit.**
- [ ] **Step 3: Implement Sub-task 4c (scoped O(1) `sym_h` with undo log), verify shadowing/scope negative tests + `G2 == G3` + `perf stat`, commit.**
- [ ] **Step 4: Implement Sub-task 4d (pre-sized TAC buffers), verify `G2 == G3` + `perf stat`, commit.**
- [ ] **Step 5: Evaluate whether Sub-task 4e is still needed based on measured `LOC/s` and `µs/fn`.**

---

## Success Criteria (End of All 4 Points)

- **Warm self-compile (Point 1):** **`< 100 ms`** (byte-identical ELF to cold build).
- **Cold multi-core self-compile (Points 2 + 3):** **`≤ 450 ms`** (`≥ 53.000 LOC/s`), stretch **`≤ 240 ms`** (`≥ 100.000 LOC/s`).
- **Per-function cold time:** **`≤ 640 µs/fn`**, stretch **`≤ 340 µs/fn`**.
- **Bootstrap `install` / `--verify` (Points 1 + 4):** fast **`≤ 1.800–2.100 ms`**, `--verify` **`≤ 3.500 ms`**.
- **Correctness:** `G2 == G3` byte-identical, `lto_verify` (`-O0`/`-O2`) PASS, `laras verify std` PASS, `laras doctor` `LSP_VERIFY: PASS (13/13)`.
