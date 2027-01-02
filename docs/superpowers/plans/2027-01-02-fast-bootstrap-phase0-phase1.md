# Fast Bootstrap & Self-Compilation (Phase 0 & Phase 1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (Native) or superpowers:subagent-driven-development to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add zero-overhead `--timing` phase instrumentation to `laras-native`, record the real Linux x86-64 baseline in `docs/benchmarks/bootstrap-baseline.md`, fix the latent 16-vs-18-file closure bug in `tools/bootstrap/laras_bootstrap.laras`, and separate fast single-generation bootstrap from `--verify` determinism checks (without using E1 in `--install`).

**Architecture:** All edits stay on `main` using the isolated `/tmp/laras-v3-dir/` toolchain (`laras-native` rebuilt via temp file + `mv`, never overwritten in place). `native_image.laras` reuses its existing `CLOCK_NS = 419` host op to populate an opt-in timing vector without altering the existing `samples` layout consumed by `tools/harness/benchmark.laras`. `laras_bootstrap.laras` stages all 18 required compiler modules and defaults to single-generation `G1`, reserving `G2 == G3` for `--verify`.

**Tech Stack:** Laras native compiler (`compiler/driver/native_cc.laras`, `compiler/backend/native_image.laras`), `tools/bootstrap/laras_bootstrap.laras`, Bash (`bootstrap/C/bootstrap.sh`), Linux x86-64.

**Spec:** [docs/superpowers/specs/2027-01-02-fast-bootstrap-phase0-phase1-design.md](../specs/2027-01-02-fast-bootstrap-phase0-phase1-design.md)

## Global Constraints

- Work only on `main` (per `AGENTS.md` and owner decision 2027-01-02).
- Never modify or delete `bootstrap/C/pair_pin.txt`, `bootstrap/C/pair_verify.c`, `bootstrap/C/snapshot.c`, or `bootstrap/E1/`.
- Rebuild `laras-native` to `/tmp/laras-native.new` and `mv` into `/tmp/laras-v3-dir/laras-native`; never overwrite in place or run `laras build` concurrently with replacing it.
- Keep `tools/harness/benchmark.laras` `samples` layout backwards-compatible.
- Do not claim unrun tool checks (e.g., `tcc` is not installed on this host).
- Defer any Phase 2/3 edits until `docs/benchmarks/bootstrap-baseline.md` contains real `--timing` data.

## Review Focus

1. **`--timing` alters output bytes:** Running `laras-native ... --timing` must produce a byte-identical ELF64 binary (same SHA-256) to running without `--timing`.
2. **Existing `samples` layout regression:** `tools/harness/benchmark.laras` must continue passing with zero change to its expected `samples` indices.
3. **`laras_bootstrap.laras` missing modules (`fn_cache.laras`, `pgo_profile.laras`):** `command_stage` and `stage_compiler_into_suffix` must copy all 18 modules so `PATH=/nonexistent ./g1 native_cc.laras linux-x64 g2` succeeds cleanly.
4. **`bootstrap/C/bootstrap.sh --install` without a `laras-native` seed:** Must exit non-zero with a clear diagnostic rather than silently falling back to E1.
5. **Corrupt/existing destination paths:** `laras_bootstrap install` and `bootstrap/C/bootstrap.sh --install` must refuse to overwrite an existing destination and must preserve `pair_verify` checks on every non-`--install` mode.

---

### Task 1: Add `--timing` Phase Instrumentation to `native_image.laras` & `native_cc.laras`

**Files:**
- Modify: `compiler/backend/native_image.laras`
- Modify: `compiler/driver/native_cc.laras`
- Test: `compiler/laras_native/timing_flag_verify.laras` (or shell smoke test via rebuilt `laras-native`)

**Interfaces:**
- Produces in `native_image.laras`:
  - `pub fn build_measured_timed(is_linux: u64, source: string, modules: List<u64>, mut bin: List<u64>, structured: u64, opt_level: u64, mut timings: List<u64>, profile: List<u64>) -> u64`
  - Appends to `timings` (in order, 9 words): `tac_in_ops`, `compile_modules_ns`, `tac_out_ops`, `optimize_ns`, `verify_ns`, `dedup_ns`, `codegen_ns`, `pack_ns`.
- Consumes in `native_cc.laras`:
  - Tail flag `--timing` (parsed in `main` alongside `-O*`, `--fn-cache`, `--pgo-profile`).
  - Prints single line on success:
    `TIMING target=<t> opt=O<n> source_bytes=<B> modules=<M> tac_in=<I> tac_out=<O> artifact_bytes=<A> read_ns=<..> lower_ns=<..> opt_ns=<..> verify_ns=<..> dedup_ns=<..> codegen_ns=<..> pack_ns=<..> write_ns=<..> total_ns=<..>`

- [ ] **Step 1: Verify baseline fails on `--timing`**
  Run: `/tmp/laras-v3-dir/laras-native compiler/laras_native/lto_verify.laras linux-x64 /tmp/timing_red -O0 --timing`
  Expected: non-zero exit (unrecognized flag) and no `TIMING ` line.

- [ ] **Step 2: Add `build_measured_timed` in `compiler/backend/native_image.laras`**
  Keep `prepare_program`, `emit_program`, and `build_measured` untouched so existing callers (`benchmark.laras`) keep their exact `samples` layout. Factor/add timed wrappers around `laras_to_tac.compile_modules`, `tac.optimize_tac` + `retain_program`, `tac.tac_verify`, `dedup_strings`, `tac_x64.compile_tac_to_x64_string_opt`, and `pack_elf64*`/`pack_pe32plus*`.

- [ ] **Step 3: Wire `--timing` in `compiler/driver/native_cc.laras`**
  Add `--timing` to `is_option_flag` and the tail option loop in `main`, measure `read_ns` around `source_graph.read_modules`, `write_ns` around `publish`, and `total_ns` end-to-end; print the `TIMING ...` line only when `--timing` is set and compilation/publish succeeded.

- [ ] **Step 4: Rebuild `laras-native` safely**
  Run:
  ```bash
  /tmp/laras-v3-dir/laras-native compiler/driver/native_cc.laras linux-x64 /tmp/laras-native.new -O2 && mv /tmp/laras-native.new /tmp/laras-v3-dir/laras-native
  ```
  Expected: exit 0.

- [ ] **Step 5: Test `--timing` output and byte-identity parity**
  Run `laras-native` on `compiler/laras_native/lto_verify.laras` with `-O0` and `-O2`, with and without `--timing`, comparing `sha256sum` and verifying every `TIMING` key is present with `total_ns >= codegen_ns`. Clean up `/tmp` artifacts.

- [ ] **Step 6: Commit**
  ```bash
  git diff --check && git add compiler/backend/native_image.laras compiler/driver/native_cc.laras
  git commit -m "timing: add --timing phase breakdown to native_image and native_cc"
  ```

---

### Task 2: Record Phase 0.3 Baseline in `docs/benchmarks/bootstrap-baseline.md`

**Files:**
- Create: `docs/benchmarks/bootstrap-baseline.md`

- [ ] **Step 1: Measure `laras-native` self-compile (`-O0` and `-O2`, cold & warm) with `--timing`**
  Stage the 18-module closure into a fresh `/tmp` directory, run `-O0` twice (cold, warm) and `-O2` twice (cold, warm), capturing full `TIMING` lines and wall times.

- [ ] **Step 2: Measure `bootstrap/C/bootstrap.sh` baseline (`-O2` + double-build E1)**
  Run `CC=gcc bash bootstrap/C/bootstrap.sh "$work"` in a fresh temp directory and record wall time and output.

- [ ] **Step 3: Measure `laras check` and `laras build` on starter + representative `examples/`**
  Use `PATH="/tmp/laras-v3-dir:$PATH" LARAS_SYSROOT="$PWD/compiler/sysroot"` and record cold/warm wall times via `date +%s%N`.

- [ ] **Step 4: Write `docs/benchmarks/bootstrap-baseline.md`**
  Include exact host specs, git SHA, raw `TIMING` lines, cold/warm tables, bottleneck identification (>50% total time), and note the latent 16-file bug in `laras_bootstrap.laras`.

- [ ] **Step 5: Commit**
  ```bash
  git add docs/benchmarks/bootstrap-baseline.md
  git commit -m "bench: record Phase 0.3 bootstrap and self-compile baseline"
  ```

---

### Task 3: Fix 18-Module Closure & Separate Fast vs `--verify` in `tools/bootstrap/laras_bootstrap.laras`

**Files:**
- Modify: `tools/bootstrap/laras_bootstrap.laras`

**Interfaces:**
- `command_stage` and `stage_compiler_into_suffix`: copy all 18 modules (adding `compiler/backend/fn_cache.laras` and `compiler/backend/pgo_profile.laras`).
- CLI modes:
  - `regenerate <seed> <out>` (default: 1 generation `G1`, `--fast` kept as alias)
  - `regenerate --verify <seed> <out>` (full `G1 -> G2 -> G3` + `cmp -s g2 g3`)
  - `install <seed> <dest>` (default: 1 generation `G1` -> `laras` + `laras-lsp` -> atomic `mv -nT`)
  - `install --verify <seed> <dest>` (full `G1 -> G2 -> G3` + `cmp -s g2 g3` -> `laras` + `laras-lsp` -> atomic `mv -nT`)

- [ ] **Step 1: Verify baseline `command_stage` misses `fn_cache.laras` and `pgo_profile.laras`**
  Confirm via `git grep -n "fn_cache\|pgo_profile" tools/bootstrap/laras_bootstrap.laras` (expect 0 matches).

- [ ] **Step 2: Update `tools/bootstrap/laras_bootstrap.laras`**
  Add `fn_cache.laras` and `pgo_profile.laras` to both `command_stage` and `stage_compiler_into_suffix`. Add `verify_mode: u64` parameter to `command_regenerate` and `command_install`: default `0` builds `G1` only; `--verify` sets `1` and runs `G1 -> G2 -> G3` + `cmp -s g2 g3`. Keep `--fast` accepted as alias for default `0`.

- [ ] **Step 3: Build `laras_bootstrap` and verify both fast and `--verify` modes**
  Build to `/tmp/laras-bootstrap`, run:
  - `install` to a fresh `/tmp/laras-inst-fast` (time it; expect `BOOTSTRAP_INSTALL: PASS (fast G1)`)
  - `install --verify` to a fresh `/tmp/laras-inst-verify` (time it; expect `BOOTSTRAP_INSTALL: PASS (G2 == G3 byte-identical)`)
  - Run `/tmp/laras-inst-fast/laras verify std` (or smoke test) and confirm fast is >= 2× faster on the `laras-native` stage.
  - Confirm existing destination returns exit 2.

- [ ] **Step 4: Commit**
  ```bash
  git diff --check && git add tools/bootstrap/laras_bootstrap.laras
  git commit -m "bootstrap: fix 18-module closure and default to fast single-gen install"
  ```

---

### Task 4: Fast Mode, Auto-Detect `CC`, and Non-E1 `--install` in `bootstrap/C/bootstrap.sh`

**Files:**
- Modify: `bootstrap/C/bootstrap.sh`

**Interfaces:**
- Modes:
  - `bootstrap/C/bootstrap.sh [workdir]` (default fast legacy C seed: `pair_verify` + `$CC -O0` `seed` + single `native1`, prints `C_BOOTSTRAP_FAST: PASS`)
  - `bootstrap/C/bootstrap.sh --verify [workdir]` (`pair_verify` + `$CC -O2` `seed` + `native1` + `native2` + `cmp` + sample flow, prints `C_BOOTSTRAP: PASS`)
  - `bootstrap/C/bootstrap.sh --install [dest]` (one-shot full `laras-native` + `laras` CLI **without E1**; uses `LARAS_SEED` or `command -v laras-native`; fails explicitly if missing; invokes `laras_bootstrap install <seed> <dest>`)
- `CC` auto-detection when `CC` is unset: `tcc` → `clang` → `gcc` → `cc`.

- [ ] **Step 1: Update `bootstrap/C/bootstrap.sh`**
  Keep `pair_verify.c` and `pair_pin.txt` completely unmodified and mandatory for default and `--verify` modes. Implement `--install` strictly using `laras-native` + `tools/bootstrap/laras_bootstrap.laras` (never E1).

- [ ] **Step 2: Verify all three modes**
  - Run `bash bootstrap/C/bootstrap.sh --install /tmp/laras-oneshot-miss` with `PATH=/usr/bin:/bin` and unset `LARAS_SEED` → expect non-zero exit with explicit missing-seed message (no E1 fallback).
  - Run `LARAS_SEED=/tmp/laras-v3-dir/laras-native bash bootstrap/C/bootstrap.sh --install /tmp/laras-oneshot-ok` → expect exit 0 and working `laras`/`laras-native` in `/tmp/laras-oneshot-ok`.
  - Run `bash bootstrap/C/bootstrap.sh /tmp/cboot-fast` → time it and expect `C_BOOTSTRAP_FAST: PASS` (faster than baseline `-O2` double-build).
  - Run `bash bootstrap/C/bootstrap.sh --verify /tmp/cboot-verify` → expect `C_BOOTSTRAP: PASS`.
  - Clean up `/tmp` test directories.

- [ ] **Step 3: Commit**
  ```bash
  git diff --check && git add bootstrap/C/bootstrap.sh
  git commit -m "bootstrap: add fast -O0 default, CC auto-detect, and full --install mode"
  ```

---

### Task 5: Update Baseline Comparison & Run Verification Gate

**Files:**
- Modify: `docs/benchmarks/bootstrap-baseline.md`

- [ ] **Step 1: Append Phase 1 after-measurements to `docs/benchmarks/bootstrap-baseline.md`**
  Record exact before/after speedup ratios for `bootstrap.sh` and `laras_bootstrap install`, plus the `TIMING` hotspot summary for deciding Phase 2/3 next.

- [ ] **Step 2: Run repo verification gates**
  ```bash
  PATH="/tmp/laras-v3-dir:$PATH" LARAS_SYSROOT="$PWD/compiler/sysroot" laras verify std
  PATH="/tmp/laras-v3-dir:$PATH" LARAS_SYSROOT="$PWD/compiler/sysroot" laras doctor
  git diff --check
  ```
  Expected: all pass cleanly.

- [ ] **Step 3: Commit**
  ```bash
  git add docs/benchmarks/bootstrap-baseline.md
  git commit -m "bench: record Phase 1 speedup vs Phase 0 baseline"
  ```
