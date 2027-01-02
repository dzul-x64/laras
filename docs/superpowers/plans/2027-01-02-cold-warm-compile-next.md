# Cold & Warm Compile Speed (Next Horizon) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Raise the 1 MiB `source_graph` cap, cut cold single-core `-O2` compile time below `1,100 ms` (targeting `< 500 ms` multi-core), shrink warm `-O2` cache hit from `62 ms` toward `~20 ms`, and make `--jobs 4` strictly faster than `--jobs 1` on cold compiles while preserving `G2 == G3` byte-identical determinism.

**Architecture:** Start with the low-risk, high-ROI single-core prerequisites (Task 1: 4 MiB `source_graph` cap; Task 2: O(1) gen-stamped `last_def_index`), then cut warm-hit I/O (Task 3: stat-based fast path with full-hash fallback) and backend single-core cost (Task 4: fused `optimize_tac` + reused `tac_x64` buffers). Only once those are measured, build multi-core scalability on top of them via cached lowered-TAC module shards (Task 5) and per-function parallel `verify`/`opt`/`codegen` (Task 6), verified against real `perf stat` and `--timing` gates.

**Tech Stack:** Self-hosted Laras (`laras-native` Linux x64), PACE allocator, `mod_shard.laras` (`LRSH`), `fn_cache.laras` (`LRSC`), `linux.spawn_argv` / `linux.wait_pid` / `linux.stat_path`, `perf stat`.

**Spec:** Baseline metrics in [docs/benchmarks/bootstrap-baseline.md](../../benchmarks/bootstrap-baseline.md) (Sections 11–12). Current baseline at `d637fd6`: `1,047,618 B` source, `204` module edges, `125,571` TAC ops, cold `-O0` `1,039–1,115 ms`, cold `-O2` `1,490–1,507 ms` (`lower=786–795 ms`, `opt=299–302 ms`, `codegen=206–225 ms`, `verify=95–100 ms`, `pack=36–39 ms`), warm `-O2` `62.4 ms` (`read=23.2 ms`), `G3 == G4` byte-identical `1,639,498 B`.

## Global Constraints

- Work only on `main`; preserve existing user edits and do not push unless asked.
- Keep `tac.tac_verify` / `verify_with_location` **ALWAYS enabled** on `-O0`–`-O3` (once inside `lower_from_tokens`; re-verified after `optimize_tac` when `opt_changes > 0 or opt_level >= 3`).
- Do NOT modify `bootstrap/C/pair_pin.txt`, `bootstrap/C/pair_verify.c`, `bootstrap/C/snapshot.c`, or `bootstrap/E1/`.
- Preserve Windows x64 (`is_linux == 0`) and freestanding (`is_linux == 2`) paths.
- Rebuild `/tmp/laras-v3-dir/laras-native` atomically via temp file + `mv` (never overwrite in place).
- `--jobs 1` stays the default until `--jobs 4` is measured strictly faster than `--jobs 1` on cold `-O2` self-compile with byte-identical output.
- Every task must leave `G2 == G3` byte-identical (`--no-cache`), `lto_verify` (`-O0` & `-O2`), `laras verify std`, and `laras doctor` passing.
- Record all numbers from `perf stat` and `--timing` on the actual Linux x64 host; never claim unrun checks.

## Review Focus

- **Source > 1 MiB (`source_graph.laras`):** A valid multi-module program between `1,048,575 B` and `4,194,302 B` must compile cleanly on native (dynamic `sb` growth) and still reject `> 4,194,302 B` with exit code `97` without buffer overrun.
- **Stale `last_def_index` across function boundaries:** A vreg number reused in a later function must never return a definition index from an earlier function; gen bump on `op_fn_begin` must reset all slots in O(1).
- **Warm cache false hit on same-size, same-mtime edit:** Any content edit that keeps `st_size` identical (or occurs within the same timestamp granularity) must invalidate when full source hashing runs, and `--no-cache` must always bypass the fast path.
- **Shard merge determinism:** Parallel lowered shards merged in arbitrary worker completion order must produce byte-identical `G2 == G3` output matching `--jobs 1`, with zero leaked temp files even if one worker fails.
- **Parallel backend trap & cleanup parity:** A program with traps/invalid TAC under `--jobs 4` must report the same diagnostic/exit code as `--jobs 1` and reap all child PIDs via `linux.wait_pid`.

---

### Task 1: Raise `source_graph` Buffer Cap from 1 MiB to 4 MiB (Prasyarat)

**Files:**
- Modify: `compiler/semantic/source_graph.laras:44-110`

**Interfaces:**
- Consumes: dynamic `sb` growth in `compiler/backend/tac_x64.laras:6602-6726` (starts 256 B, doubles & frees old buffer) and `l_sb[4194304]` in `compiler/e2/selfhost/preamble.laras:106`.
- Produces: `source_graph` cap constant `4194302` (`4 MiB - 2`, matching `l_sb[4194304]` with headroom for trailing newline + NUL).

- [ ] **Step 1: Verify native cap failure baseline with a >1 MiB synthetic input**
  - Generate a disposable file `/tmp/laras-cap-test.laras` slightly over `1,048,574 B` (e.g. valid `fn main() -> u64: return 42` padded with comment lines).
  - Run: `/tmp/laras-v3-dir/laras-native /tmp/laras-cap-test.laras linux-x64 /tmp/laras-cap-out --no-cache`
  - Expected: fails with status `97` (buffer overflow).

- [ ] **Step 2: Raise `1048574` to `4194302` in `compiler/semantic/source_graph.laras`**
  - Update lines 46, 94, and 105 (`append_source` and `try_read_in_directory`) from `1048574` to `4194302`.
  - Keep the exact overflow status code `97` for inputs exceeding `4194302`.

- [ ] **Step 3: Rebuild `laras-native` atomically and verify positive + adverse cases**
  - Build new binary to `/tmp/laras-v3-dir/laras-native.next`, `mv` over `/tmp/laras-v3-dir/laras-native`.
  - Positive: `/tmp/laras-cap-test.laras` (1.1 MiB) compiles and returns `42`.
  - Adverse: a `4,200,000 B` synthetic file still fails cleanly with status `97`.
  - Parity: self-compile `G2 == G3` byte-identical (`--no-cache`).

- [ ] **Step 4: Commit**
  - `git add compiler/semantic/source_graph.laras`
  - `git commit -m "feat(source_graph): raise concatenated source cap to 4 MiB"`

---

### Task 2: O(1) Generation-Stamped `last_def_index` (Poin 2)

**Files:**
- Modify: `compiler/ir/laras_to_tac.laras:137-160` and emit helpers inside `lower_from_tokens`.

**Interfaces:**
- Consumes: `last_def_index(ops: List<u64>, dsts: List<u64>, vreg: u64) -> u64` callers at lines `154, 357, 360, 2789, 3373, 4059, 4125`.
- Produces: gen-stamped `last_def_map` (`vreg -> index`, `last_def_gen` bumped on every `op_fn_begin`) returning exact same `index` or `4294967295` when undefined.

- [ ] **Step 1: Audit all `last_def_index` call sites and TAC opcodes that define a `dst`**
  - Verify whether `ops.add(...)` can be mutated in place between emit and `last_def_index` (only keep O(1) cache valid for append-only emission; fall back to linear scan when `cache_len != ops.len()` or `ops` shrinks).

- [ ] **Step 2: Record baseline `--timing` and `perf stat` for cold `-O0` and `-O2`**
  - Run `/tmp/laras-v3-dir/laras-native compiler/driver/native_cc.laras linux-x64 /tmp/laras-t2-o0 -O0 --no-cache --timing` and `-O2`.
  - Save `lower_ns`, `cycles`, `instructions`, `IPC`.

- [ ] **Step 3: Implement gen-stamped `vreg -> last_def_idx` table in `compiler/ir/laras_to_tac.laras`**
  - Reuse the proven `gen`-stamped dense array pattern from `compiler/ir/tac.laras` (`verify_map_get_gen` / `verify_map_put_gen`).
  - Bump `def_gen` on `op_fn_begin` so cross-function vreg reuse cannot read stale indices.
  - Keep existing `pub fn last_def_index(ops, dsts, vreg)` signature unchanged for any external callers; add an internal fast path for lowering callers.

- [ ] **Step 4: Verify parity, boundary case, and measure delta**
  - Verify `G2 == G3` byte-identical (`--no-cache`), `lto_verify` (`-O0` & `-O2`), `laras verify std`, `laras doctor`.
  - Verify a multi-function test reusing identical vreg numbers does not leak a def index across functions.
  - Compare `lower_ns`, `cycles`, and `instructions` against Step 2.

- [ ] **Step 5: Commit**
  - `git add compiler/ir/laras_to_tac.laras`
  - `git commit -m "perf(lower): O(1) gen-stamped last_def_index cache"`

---

### Task 3: Stat-Based Fast Path for Warm Image Cache Hit (Poin 3)

**Files:**
- Modify: `compiler/backend/fn_cache.laras`
- Modify: `compiler/driver/native_cc.laras:519-620`

**Interfaces:**
- Consumes: `linux.stat_path` (native layout: `st_size` at offset `48`, `st_mtime` at offset `88`), `compute_source_key`, `try_read_and_publish_default_cache`.
- Produces: fast manifest `.laras-cache/stat-<hash>.bin` storing entry-path hash, compiler fingerprint, `opt_level`, module count, and per-module `(st_size, st_mtime_sec, st_mtime_nsec)` plus the corresponding `LRSC` image cache key.

- [ ] **Step 1: Verify exact `st_mtime` offset written by `linux.stat_path` in `compiler/backend/tac_x64.laras`**
  - Read `tac_x64.laras` around `stat_path` (`lines 995-1045`) and confirm exact byte offsets for `st_size` and `st_mtime`.

- [ ] **Step 2: Record warm `-O2` baseline (`read_ns`, `write_ns`, `total_ns`)**
  - Run warm `-O2` twice (first populates cache, second measures hit).

- [ ] **Step 3: Implement stat-manifest fast path in `fn_cache.laras` and `native_cc.laras`**
  - Before reading all 204 modules into `sb`, check the stat manifest for the entry path + `opt_level` + `compiler_fingerprint()`.
  - Guard conservatively: if `st_mtime` is missing/zero, any module size/mtime differs, or `--no-cache` is set, fall back to full `source_graph` load + full-byte `compute_source_key`.
  - Write/update the manifest atomically (`.tmp` + `linux.rename_at`) only after a clean cache write.

- [ ] **Step 4: Test all cache contracts**
  - Warm hit matches cold output byte-for-byte.
  - 1-byte edit (including same-size replacement) invalidates and rebuilds accurately.
  - `-O0 <-> -O2` invalidates.
  - Corrupt/truncated manifest falls back cleanly to full source read.
  - Measure new warm `-O2` `read_ns` and `total_ns`.

- [ ] **Step 5: Commit**
  - `git add compiler/backend/fn_cache.laras compiler/driver/native_cc.laras`
  - `git commit -m "perf(cache): add stat-based fast path for warm image cache hits"`

---

### Task 4: Single-Pass Fusion in `opt_ns` & Scratch Reuse in `codegen_ns` (Poin 4)

**Files:**
- Modify: `compiler/ir/tac.laras:1954-3020`
- Modify: `compiler/backend/tac_x64.laras` (hot per-function emission & buffer allocators)

**Interfaces:**
- Consumes: `optimize_tac(ops, dsts, a1s, a2s, tys, opt_level)` and x64 codegen entrypoint.
- Produces: identical TAC semantics and identical ELF64/PE output bytes (or verified semantic parity if pass order improves), lower `opt_ns` and `codegen_ns`.

- [ ] **Step 1: Profile sub-phases of `opt_ns` (`~300 ms`) and `codegen_ns` (`~215 ms`)**
  - Measure which individual passes inside `optimize_tac` and which helpers inside `tac_x64` dominate wall time / cycles.
  - Record numbers in the commit/report before changing any pass.

- [ ] **Step 2: Apply targeted pass skipping / fusion in `compiler/ir/tac.laras`**
  - Skip passes that cannot fire when the previous pass reported `0` changes and no new CFG/constant opportunities were introduced.
  - Hoist/reuse temporary lists across functions instead of allocating and freeing per function inside `optimize_tac`.
  - Keep `tac_verify` **always enabled** per owner rule.

- [ ] **Step 3: Reuse per-function scratch buffers in `compiler/backend/tac_x64.laras`**
  - Pre-allocate and `.clear()` / reset length on hot per-function lists (`p_position`, `p_kind`, `p_tgt`, local label maps) instead of recreating them on every function.

- [ ] **Step 4: Verify & benchmark**
  - `G2 == G3` byte-identical (`--no-cache`), `lto_verify` (`-O0` & `-O2`), `laras verify std`, `laras doctor`.
  - Record `opt_ns`, `codegen_ns`, `total_ns`, `cycles`, `IPC`.

- [ ] **Step 5: Commit**
  - `git add compiler/ir/tac.laras compiler/backend/tac_x64.laras`
  - `git commit -m "perf(backend): fuse unchanged opt passes and reuse codegen buffers"`

---

### Task 5: Per-Module Lowered-TAC Shard Cache & Parallel Coordinator (Poin 1)

**Files:**
- Modify: `compiler/ir/mod_shard.laras`
- Modify: `compiler/ir/laras_to_tac.laras`
- Modify: `compiler/driver/native_cc.laras`
- Test: `compiler/laras_native/mod_shard_verify.laras`

**Interfaces:**
- Consumes: `LRSH` shard format (`mod_shard.laras`), `linux.spawn_argv` / `linux.wait_pid` (`native_cc.laras`).
- Produces: shard payload variant carrying lowered per-module TAC ops + symbol/string relocation table, keyed by module content hash + imported-signature digest; canonical `fid` / `text_offs` / `label` merge in module index order `0..M-1`.

- [ ] **Step 1: Define lowered-shard v2 header & relocation contract in `compiler/ir/mod_shard.laras`**
  - Add magic/version tag distinguishing token shards (`v1`) from lowered-TAC shards (`v2`).
  - Include checksum, content hash key, local `text_bytes` table, exported/imported function name spans, and local TAC ops.

- [ ] **Step 2: Add unit tests for lowered-shard roundtrip, corruption rejection, and relocation in `mod_shard_verify.laras`**
  - Verify encode/decode roundtrip, 1-bit flip rejection, truncated file rejection, and `fid`/`text_offs` relocation onto non-zero base offsets.

- [ ] **Step 3: Implement `--lower-shard` worker mode and canonical merge in `laras_to_tac.laras` & `native_cc.laras`**
  - Coordinator assigns dirty/uncached modules to up to `min(jobs, 8)` child workers via `linux.spawn_argv`.
  - Reap **all** child PIDs via `linux.wait_pid(pid) == pid`; unlink temp files on both success and failure paths.
  - Merge cached + freshly built shards strictly in canonical module order `0..M-1`.

- [ ] **Step 4: Benchmark `--jobs 1` vs `--jobs 2` vs `--jobs 4` and single-module edit incremental build**
  - Verify `--jobs 1 == --jobs 2 == --jobs 4` byte-identical.
  - Verify single-file edit only re-lowers the modified module (and dependents whose signature digest changed).
  - Flip default `--jobs` ONLY if `--jobs 4` is strictly faster than `--jobs 1` on cold `-O2` self-compile.

- [ ] **Step 5: Commit**
  - `git add compiler/ir/mod_shard.laras compiler/ir/laras_to_tac.laras compiler/driver/native_cc.laras compiler/laras_native/mod_shard_verify.laras`
  - `git commit -m "feat(parallel): add cached per-module lowered TAC shards"`

---

### Task 6: Parallel Per-Function `verify` / `opt` / `codegen` & Benchmark Report (Poin 5 & 6)

**Files:**
- Modify: `compiler/backend/native_image.laras`
- Modify: `compiler/driver/native_cc.laras`
- Modify: `docs/benchmarks/bootstrap-baseline.md` (add Section 13)

**Interfaces:**
- Consumes: validated/merged TAC partitioned on `op_fn_begin`..`op_fn_end`, `linux.spawn_argv` / `linux.wait_pid`.
- Produces: parallel backend worker dispatch over contiguous function-range slices, canonical ELF64 relocation merge, and final Section 13 benchmark table comparing against baseline and reference compilers (Calx, DMD, V3).

- [ ] **Step 1: Implement function-range partitioning helper in `compiler/backend/native_image.laras`**
  - Split `[0..tac_len)` into up to `min(jobs, 8)` non-overlapping `[start_fn, end_fn)` slices along `op_fn_begin` boundaries.
  - Ensure single-function or tiny inputs stay inline (`jobs = 1`) with zero spawn overhead.

- [ ] **Step 2: Wire per-function parallel `verify` / `opt` / `codegen` slices with canonical merge**
  - Each worker verifies, optimizes, and emits relocatable code bytes + relocation records for its function range.
  - Parent waits for **all** PIDs, checks trap/diagnostic parity (first failing slice in canonical order wins), merges code + relocations in order `0..W-1`, and runs `pack_elf64`.

- [ ] **Step 3: Full verification matrix**
  - `G2 == G3` byte-identical (`--no-cache`, `--jobs 1` and `--jobs 4`).
  - Trap/invalid-program parity (`--jobs 4` matches `--jobs 1` exit code and diagnostic).
  - `lto_verify` (`-O0` & `-O2`), `laras verify std`, `laras doctor`, `NO_LEAKED_TEMP_FILES: PASS`.
  - Rebuild and measure `BOOT_FAST_MS` / `BOOT_VERIFY_MS` on final `HEAD`.

- [ ] **Step 4: Update `docs/benchmarks/bootstrap-baseline.md` (Section 13)**
  - Record cold `-O0`, cold `-O2` (`--jobs 1/2/4`), warm `-O2`, incremental 1-file edit, `perf stat` (`cycles`, `instructions`, `IPC`, `branch-misses`), `LOC/s`, `µs/fn`, and honest comparison against Section 12 and external reference points.

- [ ] **Step 5: Commit**
  - `git add compiler/backend/native_image.laras compiler/driver/native_cc.laras docs/benchmarks/bootstrap-baseline.md`
  - `git commit -m "perf(backend): parallel per-function verify/opt/codegen and Section 13 benchmarks"`
