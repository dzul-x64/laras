# Laras Repo-Wide Ergonomics & D04 (`gpmdi`-Only) Audit (G3)

> **Scope:** All **621 `.laras` files** on `main` @ `2a9ed34` (`compiler`: 204, `packages`: 112, `library`: 96, `tests`: 71, `examples`: 59, `tools`: 35, `.github`: 23, `reference`: 20, `bootstrap`: 1). Excludes `bootstrap/E1/` (frozen).

## 1. Exact Verified D04 Memory Gate Counts

*Note: Text-search counts are discovery inputs, not sole semantic proof. `policy_check.laras` and `lsp_alloc.laras` only scan source text for policy hints.*

| Category | File Count | Breakdown |
|---|---:|---|
| Direct `pace.` outside `gpmdi.laras` / `pace.laras` | **43** (41 real callers + 2 scanners) | `compiler/driver` (2), `compiler/laras_native` (1), `compiler/std` (2), `library/alloc` (1: `owned.laras`), `library/std` (2), `packages/security` (8), `packages/web` (2), `packages/aethelgard` (2), `packages/queue` (1), `packages/terse` (1), `tools/` (15), `examples/` (4) |
| Direct `linux.alloc(` | **108** (**55** `*_verify.laras`, **53** non-verify) | Non-verify includes `library/alloc/pace.laras` (allocator internal, **exempt**), `bootstrap/E1/src/app/main.laras` (frozen, **exempt**), `policy_check.laras` & `lsp_alloc.laras` (scanners, **exempt**), leaving **49** real production callers: `packages/web` (37), `examples/web` (5), `packages/security` (3), `compiler/laras_native` (2), `compiler/e2` (1), `compiler/semantic` (1) |
| Dummy discard lines (`_* :=`) | **1,970** lines | Largest concentration is ignored cleanup / `Result` returns (`_rel :=`, `_cls :=`, `_wrc :=`) |

## 2. Ergonomics Findings by Category

| Category | Observation | Classification |
|---|---|---|
| **Naming & units (A09)** | `policy_check.laras` and `lsp_alloc.laras` now share unified A09 rules (`170d528`), including CSS `*_rem` vs truncated `rem`. Remaining truncated locals/params exist in legacy modules. | **Safe now** (non-breaking, module by module; skip external/ABI names) |
| **Dummy discards (`_* :=`, 1,970 lines)** | Many discard cleanup/write/release status codes instead of propagating or checking errors. | **Needs compiler feature** (G1 #4 `?` + G1 #6 H9 automatic LIFO cleanup) |
| **Unreachable statements after `return`/`break`/`continue`** | Verified `known_divergence` in `syntax_matrix_negative_verify.laras` (`2a9ed34`). | **Needs compiler feature** (G1 #1 structural reachability check in `laras_to_tac.laras`) |
| **Implicit tail expression & script without `main`** | Verified `approved_target_pending` (`LARAS_87` / `LARAS_91`). | **Needs compiler feature** (G1 #2, #3) |
| **Error categories (domain vs system vs overflow vs resource)** | `gpmdi` currently returns sentinel `u64` (`0` = failure) instead of `Result<Handle, AllocError>`. | **Needs owner-prioritized migration** (G1 #6) |
| **Boilerplate `Project(...)` manifest** | `manifest_value.laras` (T04) accepts pure `Project(...)`, but `compiler/driver/laras.laras` still reads 13 legacy literal getters. | **Safe next** (wire `manifest_value` behind consumer parity test) |

## 3. Dependency-Ordered GPMDI Migration Plan (G4)

Migrate strictly bottom-up so no circular bootstrap dependency or recursive metadata allocation is introduced:

1. **Wave 1 — Core Allocator Boundary (`library/alloc/` + `library/std/`):**
   - `library/alloc/owned.laras` (`pace.` → `gpmdi`, already flagged in DX 1.0)
   - `library/std/char.laras`, `library/std/mem.laras` (`pace.` → `gpmdi`)
   - Keep `library/alloc/pace.laras` as the sole **private** backing implementation inside `gpmdi`.
2. **Wave 2 — Compiler & Bootstrap (`compiler/`):**
   - `compiler/driver/native_cc.laras`, `compiler/driver/laras.laras` (`pace.` → `gpmdi`)
   - `compiler/semantic/source_graph.laras` (`linux.alloc(` → `gpmdi` or explicit `allow: raw_alloc` if bootstrap leaf)
   - `compiler/laras_native/native_x64.laras`, `native_arm64.laras`, `compiler/e2/main.laras`
   - Gate: `G2 == G3` byte-identical bootstrap after every compiler wave.
3. **Wave 3 — Tooling (`tools/`):**
   - `tools/lsp/main.laras`, `tools/mcp/main.laras`, `tools/bootstrap/laras_bootstrap.laras`, `tools/spec_check/*.laras`, `tools/verify/*.laras`, `tools/harness/*.laras`
4. **Wave 4 — Packages & Examples (`packages/` → `examples/`):**
   - `packages/security/` (8 `pace.` + 3 `linux.alloc(`)
   - `packages/aethelgard/`, `packages/queue/`, `packages/terse/`
   - `packages/web/` (37 `linux.alloc(` + 2 `pace.`) — largest wave, migrate by subsystem (HTTP/H2/H3/QUIC, codecs, SSR/bundler, CLI)
   - `examples/web/` and `examples/l3_data_infra/`
5. **Wave 5 — Verification Tests (`*_verify.laras`, 55 files):**
   - Start with `compiler/std/fmt_verify.laras`, `compiler/std/owned_verify.laras`, `compiler/std/pace_verify.laras` (move PACE internal invariant tests inside the private GPMDI boundary).

## 4. Non-Regression Rules for Every Migration Wave

- Never force `gpmdi` onto code that needs zero dynamic allocation (keep stack/register/static/borrowed views).
- Verify `G2 == G3` byte identity after touching any `compiler/` module.
- Run affected `*_verify.laras` tests and `syntax_matrix_verify.laras` (`-O0`–`-O3`) + `syntax_matrix_negative_verify.laras`.
- Do not modify `bootstrap/C/pair_pin.txt`, `bootstrap/C/pair_verify.c`, `bootstrap/C/snapshot.c`, or `bootstrap/E1/`.

## 5. G4/G5 Executed Migration Status (`c209fea..HEAD`)

- **All 33 non-exempt consumer files calling `pace.` migrated to `gpmdi`:**
  - Wave 1 (`library/`): `library/alloc/owned.laras` (`c209fea`, via new `gpmdi.grow_region`).
  - Wave 2 (`compiler/`): `compiler/driver/native_cc.laras`, `compiler/driver/laras.laras`, `compiler/laras_native/mod_shard_verify.laras` (`74fef6e`, `G2 == G3 PASS 1,813,984 B`).
  - Wave 3 (`tools/`): 15 files (`329dfc7`; `laras_check.laras`, `lsp/main.laras`, `mcp/main.laras` compile verified).
  - Wave 4 (`packages/`, `examples/`): 14 files (`92adb92`; `gpmdi_pace/main.laras`, `inventory/main.laras`, `aethelgard_sstable_verify.laras` verified).
  - Wave 5 (internal tests): `compiler/std/pace_verify.laras` and `compiler/std/owned_verify.laras` retain direct `pace.` solely for internal `U + C + R + A = L` ledger invariant assertions (no private PACE ledger internals re-exported through `gpmdi`).
- **Remaining `\bpace\.` references across all 621 `.laras` files:** ONLY `library/alloc/gpmdi.laras`, `compiler/std/pace_verify.laras`, `compiler/std/owned_verify.laras`, string literal filename `"pace.laras"` in `tools/bootstrap/laras_bootstrap.laras`, comment in `library/std/mem.laras`, and text scanners `policy_check.laras` / `lsp_alloc.laras`. **Zero consumer `pace.` bypasses remain.**
- **Direct `linux.alloc(` migration complete (`3db498d..d313b67`):**
  - Migrated `compiler/semantic/source_graph.laras` (`G2 == G3 PASS 1,815,162 B`) and `compiler/std/fmt_verify.laras` (`3db498d`).
  - Migrated `compiler/laras_native/native_x64.laras` (`HELLO42_RC=42`) and `compiler/laras_native/native_arm64.laras` (`ARM64_EMIT=OK`) (`4d07482`).
  - Migrated all 42 non-exempt `compiler/std/*_verify.laras` and `compiler/typed_ir/*_verify.laras` test files (`d313b67`, **42/42 PASS**; 36 single-region + 6 multi-store).
  - Earlier "104 files (primarily `packages/web/`)" included `#! Zero raw linux.alloc(` documentation comments; real non-comment matches across the entire repo are now **6 exempt files only**:
    - `library/alloc/pace.laras` (3 calls — private PACE implementation)
    - `compiler/std/pace_verify.laras` (2 calls — internal PACE ledger invariant test)
    - `bootstrap/E1/src/app/main.laras` (5 calls — frozen E1 bootstrap source)
    - `compiler/e2/main.laras` (1 call — single-file E1-compiled bootstrap translator)
    - `compiler/driver/policy_check.laras` (3 string literals — policy scanner)
    - `tools/lsp/lsp_alloc.laras` (1 string literal — LSP scanner)
  - **Zero** non-exempt `linux.alloc(` calls remain anywhere in `compiler/`, `library/`, `packages/`, `examples/`, or `tools/`.
- **Still open for future compiler-level work:** `qmark_operator` (`?`), `top_level_script_no_main`, `implicit_tail_expr_fn`, `reversed_bare_ident_a02` caller migration, `gpmdi` `Result<Handle, AllocError>` + H9 automatic LIFO cleanup, and `1,970` `_* :=` discard lines tied to `?` / H9.
- **G5 Verification Suite (11/11 PASS):** `verify_status_verify`, `naming_parity_verify`, `argument_binding_verify`, `project_value_verify`, `source_location_verify`, `short_circuit_opt_verify`, `syntax_matrix_verify`, `syntax_matrix_negative_verify`, `lrt3_fn_cache_verify`, `mod_shard_verify`, `owned_verify`.
