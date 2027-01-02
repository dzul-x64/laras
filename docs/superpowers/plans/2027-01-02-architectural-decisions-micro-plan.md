# Architectural Decisions Micro-Plan (Laras Compiler)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement and verify the 4 major architectural decisions from `TODO.md` in strict priority order, broken into small, independently verifiable micro-tasks on Linux x64.

**Architecture:** Start with **Priority #1 (Persistent per-function disk IR cache)** because it delivers real incremental builds without altering the runtime ABI. Follow with **Priority #2 (Dynamic PGO profile format)** behind a versioned header/trailer with clean fallback. Defer **Priority #3 (Alias/struct SROA)** and **Priority #4 (Separate-unit LTO linker)** behind explicit soundness and benchmark gates so compiler readability and determinism remain intact.

**Tech Stack:** Laras (self-hosted native compiler), Linux x64 v3 isolated toolchain (`/tmp/laras-v3-dir`, `LARAS_SYSROOT="$PWD/compiler/sysroot"`), `/tmp/laras-runner` verification harness.

**Spec:** [TODO.md](../../../TODO.md) and [AGENTS.md](../../../AGENTS.md).

## Global Constraints

- Work only on `main`; preserve existing user edits; no new CI/service/branch.
- Keep native Linux x64 and Windows x64 compatibility; no mandatory C tools on native build path.
- Never silently skip failures; any corrupted cache/profile/IR record MUST fall back safely or fail explicitly with a diagnostic.
- Always compare optimized/cached/linked outputs against an independent clean `O0` or single-graph baseline (`REPRO_BUILD` byte-identity check where applicable).
- Respect the 4 excluded external blockers (`ZED-UI/VSIX-PKG/WINDOWS-NATIVE`, `BARE-METAL-BOARD`, `WINDOWS-NTFS-B12`, `GUI-BROWSER`).
- Always rebuild `laras-native` via temp file + `mv` (`/tmp/laras-native.new` → `/tmp/laras-v3-dir/laras-native`), never overwrite in place.
- Run `git diff --check` before every commit.

## Review Focus

- Corrupted or truncated on-disk cache file (bad magic, bad version, bad checksum, zero-byte file) must never crash or miscompile; must fall back to clean compilation.
- Checked integer multiplication overflow (`exit 136`) in any hashing/checksum routine (keep FNV-1a/mix helpers masked against u64 overflow, matching `incremental_key_verify.laras`).
- PGO profile trailer shorter than header length or exceeding capture buffer (`4096B`) must fail closed or fall back without reading out of bounds.
- Escaping struct/array slices mutated through calls or aliases must never be promoted or folded across writes.
- Separate-unit LTO must preserve exported symbols, ABI calling conventions, and indirect call targets without dead-stripping reachable entries.

---

## Phase 1 (Priority #1): Persistent Per-Function IR Cache to Disk

### Task 1.1: Define Record Format, Key Derivation, and Checksum Module

**Files:**
- Create: `compiler/backend/fn_cache.laras`
- Test: `compiler/laras_native/fn_cache_roundtrip_verify.laras`

**Interfaces:**
- Produces:
  - `pub fn cache_magic() -> u64` (`1279349315`)
  - `pub fn cache_version() -> u64` (`1`)
  - `pub fn mix_u64(hash: u64, value: u64) -> u64` (overflow-safe)
  - `pub fn compute_key(fn_id: u64, body_hash: u64, dep_hash: u64, api_hash: u64, target_id: u64, compiler_version: u64, opt_level: u64) -> u64`
  - `pub fn encode_record(key: u64, ops: List<u64>, dsts: List<u64>, a1s: List<u64>, a2s: List<u64>, tys: List<u64>, mut out_bytes: List<u64>) -> u64`
  - `pub fn decode_record(raw: List<u64>, expected_key: u64, mut ops: List<u64>, mut dsts: List<u64>, mut a1s: List<u64>, mut a2s: List<u64>, mut tys: List<u64>) -> u64` (`0` = hit, nonzero = miss/corrupt)

- [ ] **Step 1: Write failing roundtrip & corruption test**
  In `compiler/laras_native/fn_cache_roundtrip_verify.laras`, encode a 3-instruction TAC snippet, verify exact decode match (`0`), then mutate: magic byte, version byte, key byte, payload byte (checksum mismatch), and truncate buffer — expect nonzero return on every negative case.
- [ ] **Step 2: Run test to verify failure**
  Run: `PATH="/tmp/laras-v3-dir:$PATH" LARAS_SYSROOT="$PWD/compiler/sysroot" laras build compiler/laras_native/fn_cache_roundtrip_verify.laras /tmp/fn_cache_test`
  Expected: FAIL (module `fn_cache` not found).
- [ ] **Step 3: Implement `compiler/backend/fn_cache.laras`**
  Use little-endian 8-byte words: `[magic, version, key, inst_count, checksum, ops..., dsts..., a1s..., a2s..., tys...]`. Guard `raw.len() < 40` and exact length `40 + inst_count * 40`.
- [ ] **Step 4: Run test to verify pass across `O0–O3`**
  Run: `/tmp/laras-runner --bench compiler/laras_native/fn_cache_roundtrip_verify.laras`
  Expected: exit `0`, identical output across `O0–O3`.
- [ ] **Step 5: Commit**
  `git diff --check && git add compiler/backend/fn_cache.laras compiler/laras_native/fn_cache_roundtrip_verify.laras && git commit -m "cache: add per-function TAC record encoder/decoder with checksum"`

### Task 1.2: Safe Atomic Disk Read/Write Helpers

**Files:**
- Modify: `compiler/backend/fn_cache.laras`
- Test: `compiler/laras_native/fn_cache_io_verify.laras`

**Interfaces:**
- Produces:
  - `pub fn write_record_file(path: string, key: u64, ops: List<u64>, dsts: List<u64>, a1s: List<u64>, a2s: List<u64>, tys: List<u64>) -> u64`
  - `pub fn read_record_file(path: string, expected_key: u64, mut ops: List<u64>, mut dsts: List<u64>, mut a1s: List<u64>, mut a2s: List<u64>, mut tys: List<u64>) -> u64`

- [ ] **Step 1: Write failing I/O test**
  Test writing to a temp path, reading back with matching key (PASS), reading with wrong key (miss), reading missing file (miss), reading truncated/corrupt file (miss without panic), and removing temp file afterward.
- [ ] **Step 2: Run test to confirm failure**
  Expected: FAIL (`write_record_file` / `read_record_file` undefined).
- [ ] **Step 3: Implement `write_record_file` and `read_record_file`**
  Reuse `linux.create_file` / `linux.write_all` / `linux.close` (and unlink on partial write), returning nonzero cleanly on any I/O error. Write via temp path when supported.
- [ ] **Step 4: Run test to verify pass**
  Run: `/tmp/laras-runner --bench compiler/laras_native/fn_cache_io_verify.laras`
  Expected: exit `0`.
- [ ] **Step 5: Commit**
  `git diff --check && git add compiler/backend/fn_cache.laras compiler/laras_native/fn_cache_io_verify.laras && git commit -m "cache: add safe disk read/write helpers for per-function IR"`

### Task 1.3: Opt-In Integration in `native_image.prepare_program` + Clean-Build Parity Gate

**Files:**
- Modify: `compiler/backend/native_image.laras`
- Test: Shell parity script run against `compiler/laras_native/lto_verify.laras` and `sroa_multi_verify.laras`

**Interfaces:**
- Consumes: `fn_cache.compute_key`, `fn_cache.read_record_file`, `fn_cache.write_record_file`
- Produces: Opt-in helper `pub fn prepare_program_cached(...) -> u64` preserving the existing `prepare_program` signature unchanged for all callers.

- [ ] **Step 1: Implement `prepare_program_cached` in `compiler/backend/native_image.laras`**
  Compute function slice hash (`op_fn_begin` → `op_fn_end`), lookup per-function record under cache dir; on miss/corrupt, run optimizer + `tac_verify` as usual and store verified record.
- [ ] **Step 2: Verify clean vs cached byte-identity & invalidation**
  Run two builds: (a) clean build with empty cache dir, (b) warm build reusing cache dir, (c) build after corrupting one cache file (must rebuild cleanly). Compare `sha256sum` of all 3 output binaries.
  Expected: all 3 binaries are byte-identical.
- [ ] **Step 3: Run regression suite**
  Run: `laras verify std`, `laras doctor`, `/tmp/laras-runner --strict`.
  Expected: `verify std` exit 0, `LSP_VERIFY: PASS (13/13)`, `--strict` `FAIL=0`.
- [ ] **Step 4: Commit**
  `git diff --check && git add compiler/backend/native_image.laras && git commit -m "cache: add opt-in prepare_program_cached with clean-build parity"`

---

## Phase 2 (Priority #2): Dynamic PGO Profile Format

### Task 2.1: Versioned Header/Trailer Decoder (Backward-Compatible)

**Files:**
- Modify: `tools/harness/benchmark.laras` (`decode_profile`)
- Test: `compiler/laras_native/pgo_format_verify.laras`

- [ ] **Step 1: Write failing test for dynamic profile header (`magic`, `version=2`, `site_count`, pairs, `cycles`, `instructions`) plus rejection of truncated/oversized trailers.**
- [ ] **Step 2: Run test to verify failure.**
- [ ] **Step 3: Implement header parser in `decode_profile` supporting both legacy 1024B (v1) and variable-length headered (v2) trailers.**
- [ ] **Step 4: Run `pgo_format_verify`, `pgo_hot_sites_verify`, and `pgo_overflow_sites_verify`.**
- [ ] **Step 5: Commit.**

### Task 2.2: Variable Site Table in `tac_x64.laras` Training Stub (Linux x64)

**Files:**
- Modify: `compiler/backend/tac_x64.laras` (`emit_process_entry`, `count_edge`)
- Test: `compiler/laras_native/pgo_overflow_sites_verify.laras` (expect `branches=70` instead of saturating at `63`)

- [ ] **Step 1: Pre-count fused branch sites per program before emitting `emit_process_entry`.**
- [ ] **Step 2: Emit stack/frame allocation rounded to 16B for `site_count` pairs (up to safe cap or heap/mmap when large) + v2 header.**
- [ ] **Step 3: Rebuild `/tmp/laras-v3-dir/laras-native` safely (`mv`) and `/tmp/laras-runner`.**
- [ ] **Step 4: Verify `pgo_overflow_sites_verify.laras` counts all 70 sites with identical `O0–O3` output and `REPRO_BUILD` parity.**
- [ ] **Step 5: Commit.**

---

## Phase 3 (Priority #3): Narrow Soundness-First Alias & Struct SROA (Only When Triggered by Real Workload)

### Task 3.1: Non-Escaping Byte Buffer Read/Write Separation
- [ ] **Step 1: Add adverse test (escaping slice passed to helper + non-escaping local buffer) proving baseline behavior.**
- [ ] **Step 2: Prove non-escape locally before propagating `op_byte_get` in `global_values()`.**
- [ ] **Step 3: Verify `sccp_mem_verify`, `sroa_safety_verify`, `verify std`, and `--strict` (`FAIL=0`).**
- [ ] **Step 4: Commit.**

### Task 3.2: Single-Block Struct Field Scalar Tracking
- [ ] **Step 1: Add positive + aliasing negative test for struct fields.**
- [ ] **Step 2: Implement field tracking invalidated on any address-escape or call.**
- [ ] **Step 3: Verify `enum_aggregate_verify`, `sroa_safety_verify`, `verify std`.**
- [ ] **Step 4: Commit.**

---

## Phase 4 (Priority #4): Separate-Unit LTO Linker (Deferred Until Single-Graph Compile Time Justifies It)

### Task 4.1: `.laras-ir` Unit Format & Integrity Validator
- [ ] **Step 1: Define versioned binary unit header (magic, version, target, ABI hash, export table, import table, typed TAC).**
- [ ] **Step 2: Add corruption/version-mismatch rejection tests.**
- [ ] **Step 3: Commit.**

### Task 4.2: Multi-Unit Symbol Resolver & Indirect-Call Guard
- [ ] **Step 1: Implement symbol merging preserving exported symbols and indirect-call targets.**
- [ ] **Step 2: Verify output parity against single-graph `lto_verify.laras` (`result=48 banner=LTO_SHARED_LITERAL_CHECK`).**
- [ ] **Step 3: Commit.**

---

## Final Gate

- [ ] Run `laras verify std` (exit `0`).
- [ ] Run `laras doctor` (`LSP_VERIFY: PASS (13/13)`).
- [ ] Run `laras run tools/spec_check/laras_check.laras -- --check` (`SPEC_CHECK_DRIFT: PASS`, `12/12`).
- [ ] Run `/tmp/laras-runner --strict` (`FAIL=0`, `BLOCKED=4`).
- [ ] Update `TODO.md` with exact commit SHAs and measured outputs.
- [ ] Verify `git diff --check` and push to `origin/main`.
