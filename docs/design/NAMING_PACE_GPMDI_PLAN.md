# Variable Naming, PACE, and GPMDI Mandatory Integration Plan

> **Status:** Planning document (`2026-12-31`). **No runtime/compiler enforcement changed yet.**

> [!IMPORTANT]
> **Contract amendment resolved (`2026-12-31`)**
>
> By explicit owner approval, `Laras_Philosophy.md` (`P107.3` / `P107.4`), `Laras_Check.py`, and `AGENTS.md` have been amended to promote **GPMDI backed by PACE** to the mandatory data-structure layer and prohibit direct `linux.alloc(...)` without explicit consent (`allow: raw_alloc`). All existing safety invariants (`no implicit disk`, `preserve contracts`, `preserve borrows`, `measure peak`, `reference rollback`) remain preserved.

---

## 1. Absolute Target Allocation Stack

No application, example, tool, or framework module (including `packages/web/`) may allocate raw memory directly via `linux.alloc(...)` or manage hand-coded byte offsets (`REQ_OFF`, `BODY_OFF`, `SIGNALS_OFF`, etc.).

```mermaid
flowchart TD
    APP["Application & Framework\n(packages/web/, examples/, tools/)"]
    STD["Standard Data Structures\n(List, Set, Map, Ring, SignalGraph, Buffer)"]
    GPMDI["GPMDI Layer\n(Representation & Migration Manager)"]
    PACE["PACE Layer\n(Budgeted Ledger: U + C + R + A = L)"]
    HOST["Host Memory Primitive\n(linux.alloc / windows / bounded WASM memory)"]

    APP --> STD
    STD --> GPMDI
    GPMDI --> PACE
    PACE --> HOST
```

| Layer | Allowed Responsibility | Forbidden |
|---|---|---|
| **Application / Framework** | Declare semantic structures & pass named arguments | Calling `linux.alloc`, writing raw `*_OFF` offsets, bypassing GPMDI |
| **GPMDI** (`library/alloc/gpmdi.laras`) | Own backing storage for **every** data structure, track layout/representation, preserve borrows & contracts, support rollback & peak accounting | Implicit disk I/O, bypassing PACE, silent OOM |
| **PACE** (`library/alloc/pace.laras`, `pace_coord.laras`) | Enforce `U + C + R + A = L` ledger invariant, reserve/commit/release/rollback, deterministic H9 cleanup | Hidden GC, unbounded growth, swallowing allocation errors |
| **Host Primitive** | Raw OS/WASM page acquisition inside `PACE` only | Direct exposure to application code |

---

## 2. Variable & Identifier Naming Conventions

Aligned with `docs/reference/STYLE.md` and Laras readability goals.

### 2.1 Casing Rules

| Kind | Style | Example |
|---|---|---|
| Local variable / binding | `snake_case` | `request_len`, `available_stock`, `node_count` |
| Function / method | `snake_case` (verb or predicate) | `create_signal_node`, `reserve_bytes`, `has_cycle` |
| Parameter | `snake_case` (clear for named args!) | `label:`, `width_px:`, `budget_bytes:` |
| Struct field | `snake_case` | `eval_count`, `remaining_stock`, `ledger_limit` |
| Module / file | `snake_case` | `pace_coord.laras`, `wasm_host.js` |
| Type / `struct` / `enum` | `PascalCase` | `PaceLedger`, `SignalNode`, `HttpRequest` |
| Constant (`const`) | `SCREAMING_SNAKE_CASE` | `MAX_BODY_BYTES`, `PACE_ERR_INSUFFICIENT`, `SIG_COUNT` |

### 2.2 Semantic Suffixes & Prefixes (PACE / GPMDI / Buffers)

| Pattern | Meaning | Example |
|---|---|---|
| `*_ledger` | PACE 40-byte accounting ledger | `app_ledger`, `web_ledger` |
| `*_store` / `*_pool` | GPMDI-managed container backing store | `signal_store`, `response_pool` |
| `*_bytes` | Size/limit strictly in bytes | `budget_bytes`, `payload_bytes`, `peak_bytes` |
| `*_count` / `*_len` | Element count or logical length | `node_count`, `route_len`, `eval_count` |
| `*_cap` | Maximum capacity in elements or bytes | `queue_cap`, `body_cap` |
| `*_idx` / `*_id` | Validated index or stable node/record ID | `source_id`, `derived_id`, `edge_idx` |
| `*_err` / `*_rc` | Explicit error or return status code | `alloc_err`, `connect_rc` |
| `is_*` / `has_*` | Boolean/predicate (`0` or `1` / `bool`) | `is_dirty`, `has_traversal` |
| `*_off` | Raw byte offset (**restricted to `PACE` / `GPMDI` internals only**) | `slot_off` (forbidden in app code) |

### 2.3 Mandatory Full-Word Naming Rules (All Source Code, Without Exception)

Approved `2026-12-31`: keep **`snake_case`** (H13 single canonical style across the entire repository), and enforce these **4 rules** on every source file without exception:

1. **Context-carried naming (no redundant prefixes):** Let the module, `struct`, or function name carry the parent noun so local names stay short **full words** (`source_value` inside `signals.laras`, `body_length` inside `parse_request`, `remaining` inside `commit_sale`, `status` inside `send_error`).
2. **Zero truncated English words + closed acronym/unit allowlist:**
   - **Forbidden (truncated words):** `ctx`, `idx`, `len`, `rem`, `val`, `tmp`, `res`, `cfg`, `mgr`, `ver`, `cur`, `err`, `num`, `str`, `buf`, `req`, `resp`, `no`, `eo`, `ps`, `pe`.
   - **Closed allowlist (universal acronyms & SI/UI units only):** `id`, `url`, `uri`, `api`, `http`, `json`, `html`, `css`, `svg`, `utf8`, `wasm`, `lsp`, `pace`, `gpmdi`, `px`, `rem`, `em`, `ms`, `us`, `ns`, `kb`, `mb`.
3. **Scope-proportional full words:** Narrow scope (1–5 lines) uses 1 full word (`index`, `count`, `cursor`, `error`, `value`). Function scope (6–30 lines) uses 2 full words (`path_start`, `node_count`, `body_length`). Public API / parameter / `const` uses full words + explicit unit when ambiguous (`budget_bytes`, `timeout_ms`, `width_px`).
4. **Type-driven clarity:** Prefer domain newtypes (`Bytes`, `Millis`, `RoutePath`) so parameter names do not repeat unit suffixes and the compiler checks units statically.
- **Exception:** `i`, `j`, `k` are allowed only for loop indices (`<= 30` lines), and `x`, `y` only for pure math/coordinates.
- **Named arguments:** Parameter names are part of the public API contract (`fn(budget_bytes: ...)`), so never abbreviate public parameter names.

---

## 3. PACE Integration Contract

Source of truth: [pace.laras](../../library/alloc/pace.laras) and [pace_coord.laras](../../library/alloc/pace_coord.laras).

- Every managed region initializes a **PACE ledger** with explicit limit `L`:
  `U` (unreserved) + `C` (local credit) + `R` (reserved) + `A` (active allocated) = `L`.
- Every allocation follows the explicit lifecycle:
  1. `pace_reserve` (or credit transfer)
  2. `pace_commit` (records active bytes `A` and updates peak)
  3. On failure: `pace_rollback` (no leaked reservation)
  4. On scope exit (H9 deterministic cleanup): `pace_release` in reverse order
- Every function checks `PACE_OK`; `PACE_ERR_OVERFLOW`, `PACE_ERR_INSUFFICIENT`, `PACE_ERR_BAD_ALIGN`, and `PACE_ERR_INVARIANT` propagate explicitly.

---

## 4. GPMDI Integration Contract

Current prototype: `examples/l3_data_infra/gpmdi_pace/main.laras`.

- Extract a reusable module `library/alloc/gpmdi.laras` (**Phase 1 complete**) that:
  - Accepts a **PACE ledger handle** as its sole memory source (never calls `linux.alloc` directly).
  - Exposes typed handle-based containers: `GpmdiBuf`, `GpmdiList`, `GpmdiMap`, `GpmdiSet`, and `GpmdiGraph`.
  - Records **peak memory**, **migration count**, and **active bytes** for IDE/LSP cost visibility.
  - Preserves live borrows and collection contracts across layout changes.
  - Supports **rollback** to the previous verified representation on failure.
  - Enforces **zero implicit disk I/O**.

### 4.1 Adaptive Representation Roadmap (Research-Grounded)

Informed by modern adaptive data structures:
- **Adaptive Radix Tree (ART):** dynamically resizes internal nodes (`Node4 → Node16 → Node48 → Node256`) to match key fanout while staying deterministic and cache-friendly.
- **PGM-Index & ALEX (Learned Indexes):** bounded-error piecewise linear segments (`PGM-Index`) for compact read-heavy range scans, and gapped sorted leaf arrays (`ALEX`) for updatable mixed workloads. Recent VLDB/hybrid designs (e.g., *Hyper*, *HIACS*, *SIDLE*) combine learned shortcuts with node-grained layout alignment.
- **Representation Morphing & Storage Strategies (PyPy / V8 Elements Kinds):** switch representations only when measured workload savings outweigh migration cost, guarded against thrashing. Because Laras is statically typed, GPMDI adapts **density and access layout**, not dynamic type boxing.

| Mode | Representation | Best Workload | Status |
|---|---|---|---|
| `MODE_LINEAR` | Contiguous flat array | Small `N`, sequential scan, low overhead | Implemented (`library/alloc/gpmdi.laras`) |
| `MODE_HASH` | Open-addressing hash table | Growing `N`, frequent point lookups | Implemented (`library/alloc/gpmdi.laras`) |
| `MODE_ART` | Adaptive Radix Tree byte-radix filter | String/prefix keys, routes, sparse fanout | Implemented (`library/alloc/gpmdi.laras`) |
| `MODE_SORTED_GAP` | Gapped sorted array (ALEX-inspired) | Range scans + moderate mixed updates | Implemented (`library/alloc/gpmdi.laras`) |

Mandatory transition guardrails for every mode switch:
1. **Hysteresis:** separate promote/demote thresholds so workloads near the break-even point cannot oscillate (`hash ↔ linear`).
2. **Visible cost:** every transition records `peak_bytes`, `migration_count`, and lookup cost metrics.
3. **Budgeted atomic switch with rollback:** acquire shadow storage from **PACE** (`U + C + R + A = L`), build and verify the new layout without mutating the source layout, swap the active mode only on success, and roll back cleanly on any failure.

---

## 5. Phased Migration Plan

| Phase | Deliverable | Exit Criteria |
|---|---|---|
| **Phase 0 — Owner Amendment** | Resolve the `AGENTS.md` / `Laras_Philosophy.md` rule conflict (promote GPMDI from opt-in to mandatory default if approved). | `python3 Laras_Check.py` passes with updated clause. |
| **Phase 1 — Extract `library/alloc/gpmdi.laras`** | Move core GPMDI primitives out of `examples/l3_data_infra/gpmdi_pace/` into `library/alloc/gpmdi.laras` wired directly to `pace.laras`. | Unit tests verify `U + C + R + A = L`, peak tracking, OOM rejection, and rollback. |
| **Phase 2 — Migrate `packages/web/`** | Replace raw `linux.alloc(ARENA_SIZE)` and manual `*_OFF` constants in `schema.laras`, `signals.laras`, `server.laras`, and `app_demo.laras` with `gpmdi.*` backed by `pace.*`. Rename ambiguous locals (`m`, `p`, `ps`) per Section 2. | `laras check` OK, D22 signals test PASS, 15/15 E2E HTTP suite PASS, zero raw `*_OFF` in `app_demo.laras`. |
| **Phase 3 — Migrate `library/std/` Collections & Tools** | Back `List`, `Set`, `Map`, and LSP scratch arenas through `gpmdi` → `pace`. | `laras verify std` and `laras verify lsp` PASS with zero regressions. |
| **Phase 4 — Static Enforcement (LSP / Compiler)** | Add `tools/lsp/lsp_alloc.laras` diagnostics flagging direct `linux.alloc(...)` or manual `*_OFF` outside `library/alloc/pace*.laras` and `gpmdi.laras`, plus naming-convention hints. | LSP replay proves warning/hint emission on violating snippets and zero false positives on compliant code. |

---

## 6. Related Documents

- [Documentation Style Guide](../reference/STYLE.md)
- [Named Arguments & D22 Contract](NAMED_ARGS_AND_D22.md)
- [L3 Data & Infra Layer](../layers/L3_DATA_INFRA.md)
- [PACE Ledger (`library/alloc/pace.laras`)](../../library/alloc/pace.laras)
- [PACE Coordinator (`library/alloc/pace_coord.laras`)](../../library/alloc/pace_coord.laras)
