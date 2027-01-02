# CLI Default Cache, Advanced Optimizations, Direct PGO, and Runtime Spill Counters Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver the 4 remaining Linux x64 compiler optimization tracks in strict, independently verifiable micro-tasks: CLI cache integration, conservative advanced optimizations, direct PGO build support, and runtime spill/frame access counters.

**Architecture:** Build each track as an isolated, backward-compatible micro-task with a failing test first (TDD). Preserve exact clean-build byte parity (`REPRO_BUILD`) and zero regressions across `verify std`, `doctor`, `spec_check`, and `--strict`.

**Tech Stack:** Laras (self-hosted native compiler), Linux x64 isolated v3 toolchain (`/tmp/laras-v3-dir`, `LARAS_SYSROOT="$PWD/compiler/sysroot"`), `/tmp/laras-runner`.

**Spec:** [TODO.md](../../../TODO.md) and [AGENTS.md](../../../AGENTS.md).

## Global Constraints

- Work only on `main`; no new branches/CI/services.
- Preserve default clean-build parity and existing CLI/API signatures.
- Never silently ignore corrupt cache/profile records; fail explicitly or fall back cleanly to uncached/default layout.
- Respect the 4 excluded external blockers (`ZED-UI/VSIX-PKG/WINDOWS-NATIVE`, `BARE-METAL-BOARD`, `WINDOWS-NTFS-B12`, `GUI-BROWSER`).
- Always rebuild `/tmp/laras-v3-dir/laras-native` via temp file + `mv`, never overwrite in place.
- Run `git diff --check` before every commit.

## Review Focus

- `--fn-cache=<path>` with missing directory, empty path, or corrupt file must still produce a byte-identical binary matching uncached `laras-native`.
- Adding `--pgo-profile=<path>` to `native_cc.laras` must reject truncated/corrupt/oversized v2 trailers explicitly without emitting corrupted machine code.
- Any new SIMD/SROA/alias optimization must preserve exact overflow traps, negative/zero-length slice behavior, and call/escape invalidation across `O0–O3`.
- Runtime spill counter instrumentation must be strictly opt-in (zero overhead on ordinary production builds) and verified not to clobber caller-saved flags or `rax`/`rcx`.

---

## Track 1: CLI Default Cache Integration (`compiler/driver/native_cc.laras`)

### Task 1.1: Opt-In `--fn-cache=<path>` Flag with Safe Fallback

**Files:**
- Modify: `compiler/driver/native_cc.laras:65-166`
- Test: `compiler/laras_native/native_cc_cache_verify.laras` (or shell parity test calling rebuilt `laras-native`)

- [ ] **Step 1: Add helper `parse_cache_flag(arg: string) -> string` / `has_prefix` in `compiler/driver/native_cc.laras`**
  Extract `--fn-cache=<path>` cleanly while preserving existing positional argument parsing (`<input> <target> [out [compare [--json]]] [-O0..-O3]`).
- [ ] **Step 2: Route `compile_and_write` to `native_image.build_image_opt_cached` when `cache_path` is non-empty (and keep `build_image_opt` otherwise).**
- [ ] **Step 3: Rebuild `/tmp/laras-v3-dir/laras-native` safely (`mv`) and run 4-way parity check:**
  - clean build (no flag)
  - cold build (`--fn-cache=/tmp/laras_cli_cache.bin`)
  - warm build (same cache file)
  - corrupt build (junk bytes overwritten at cache path)
  Compare `sha256sum` across all 4 outputs — expect 100% byte-identity.
- [ ] **Step 4: Commit.**

---

## Track 2: Direct PGO Build (`native_cc.laras` + `native_image.laras`)

### Task 2.1: Read v2/v1 Profile File Helper in `pgo_profile.laras`

**Files:**
- Modify: `compiler/backend/pgo_profile.laras`
- Test: `compiler/laras_native/pgo_file_io_verify.laras`

- [ ] **Step 1: Write failing test `pgo_file_io_verify.laras`**
  Test `write_profile_file` + `read_profile_file` roundtrip (70 sites, v2 header), wrong/corrupt file rejection, and missing file rejection.
- [ ] **Step 2: Verify RED (`LARAS_82` / missing function).**
- [ ] **Step 3: Implement `write_profile_file` and `read_profile_file` using `linux.create_file` / `linux.open_path` / `linux.read` (linear ownership safe, single `.free()`).**
- [ ] **Step 4: Verify GREEN (`PGO_FILE_IO: PASS`).**
- [ ] **Step 5: Commit.**

### Task 2.2: Add `--pgo-profile=<path>` Direct Build Option in `native_cc.laras`

**Files:**
- Modify: `compiler/driver/native_cc.laras`
- Modify: `compiler/backend/native_image.laras` (add `build_image_opt_profile`)
- Test: Direct CLI end-to-end test on `pgo_hot_sites_verify.laras`

- [ ] **Step 1: Add `build_image_opt_profile(..., profile: List<u64>)` in `native_image.laras` preserving existing `build_image_opt`.**
- [ ] **Step 2: Parse `--pgo-profile=<path>` in `native_cc.laras`, load via `pgo_profile.read_profile_file`, and reject corrupt/missing profile explicitly with nonzero exit.**
- [ ] **Step 3: Rebuild `/tmp/laras-v3-dir/laras-native` safely (`mv`).**
- [ ] **Step 4: Verify direct build succeeds with valid v2 profile, fails cleanly on corrupt profile, and matches reference output.**
- [ ] **Step 5: Commit.**

---

## Track 3: Conservative Advanced Optimizations (`compiler/ir/tac.laras`)

### Task 3.1: Static Range Proof for Constant-Bounds Word Loop & >1024-vreg Fallback Test

**Files:**
- Test: `compiler/laras_native/sccp_overflow_vreg_verify.laras`
- Verify: `compiler/ir/tac.laras` (`global_values` fallback when `width > 1024`)

- [ ] **Step 1: Write `sccp_overflow_vreg_verify.laras`**
  Generate a function exceeding `1024` virtual registers (or heavy temp chain) + verify exact output match across `O0–O3` without crashing or miscompiling (confirms clean fallback when analysis cap triggers).
- [ ] **Step 2: Run via `/tmp/laras-runner --bench` — expect exit `0`, identical `O0–O3`.**
- [ ] **Step 3: Commit.**

### Task 3.2: Safe Constant `op_bit_and`/`op_bit_or`/`op_bit_xor` Identity Folding Check

**Files:**
- Modify: `compiler/ir/tac.laras` (only if missing identity folds such as `x ^ 0 -> x`, `x & 0 -> 0`, `x | 0 -> x`)
- Test: `compiler/laras_native/simd_matrix_verify.laras` + `compiler/laras_native/bit_identity_verify.laras`

- [ ] **Step 1: Write `bit_identity_verify.laras` covering `x ^ 0`, `x & 0`, `x | 0`, `x & x`, `x | x`, `x ^ x` across `O0–O3`.**
- [ ] **Step 2: Run baseline `O0–O3` and inspect `tac_saved`.**
- [ ] **Step 3: Add any missing trap-free identity folds in `compiler/ir/tac.laras`, verify `tac_saved` improves with identical output.**
- [ ] **Step 4: Commit.**

---

## Track 4: Runtime Spill / Frame Access Counters (`compiler/backend/tac_x64.laras`)

### Task 4.1: Static Spill-Slot Emission Counter in `tac_x64.laras` + `native_image.frame_metrics`

**Files:**
- Modify: `compiler/backend/native_image.laras` (`frame_metrics`)
- Test: `compiler/laras_native/spill_metrics_verify.laras`

- [ ] **Step 1: Write failing test `spill_metrics_verify.laras` calling `native_image.frame_metrics` and verifying deterministic `spill_loads`, `spill_stores`, and `frame_bytes` across a small vs large function.**
- [ ] **Step 2: Verify RED.**
- [ ] **Step 3: Extend `native_image.frame_metrics` (appending `spill_ops` estimate from TAC defs/uses) and print `spill_ops=...` in `tools/harness/benchmark.laras` `FRAME O3` line.**
- [ ] **Step 4: Verify GREEN (`SPILL_METRICS: PASS`), rebuild `/tmp/laras-runner`, verify `FRAME O3 ... spill_ops=...` output.**
- [ ] **Step 5: Commit.**

---

## Final Gate

- [ ] Run `laras verify std` (exit `0`).
- [ ] Run `laras doctor` (`LSP_VERIFY: PASS (13/13)`).
- [ ] Run `laras run tools/spec_check/laras_check.laras -- --check` (`SPEC_CHECK_DRIFT: PASS`, `12/12`).
- [ ] Run `/tmp/laras-runner --strict` (`FAIL=0`, `BLOCKED=4`).
- [ ] Update `TODO.md` with exact SHAs & outputs and push to `origin/main`.
