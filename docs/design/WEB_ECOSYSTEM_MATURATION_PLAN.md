# Web Framework Ecosystem Maturation Plan (`packages/web/`)

> **Status:** Planning document (`2026-12-31`). Builds on the verified v0.3 stack (`packages/web/` — 1,202 lines across 9 files, 15/15 E2E HTTP checks, `GPMDI + PACE`, `D22 signals`, named arguments, offline Scalar OpenAPI 3.1, and LSP checks `D22_CYCLE`, `D22_COST`, `ALLOC_RAW`, `NAME_ABBR`).

## 1. Current Baseline (Verified)

| Module | Role | Current Limit / Gap |
|---|---|---|
| [schema.laras](../../packages/web/schema.laras) | Shared JSON validator, error contract, OpenAPI 3.1 emitter, hidden arena writer | Only `json_find_u64` (no string/bool/array parser or full schema validation) |
| [signals.laras](../../packages/web/signals.laras) | D22 reactive graph (`NODE_SOURCE` / `NODE_DERIVED`, cycle check, stop-on-equal, batch, `eval_count`) | Fixed offset arena inside caller slice; not yet backed by `gpmdi` index region |
| [ui.laras](../../packages/web/ui.laras) | Declarative HTML5 builder, auto-escape XSS guard, explicit `raw` escape hatch | Missing layout primitives (`nav`, `form`, `input`, `table`, `aria-*`), reusable component slots, hydration markers |
| [css.laras](../../packages/web/css.laras) | Declarative CSS tokens, typed `px`/`rem`, `var(--token)`, `@media`, `raw_decl` | Missing pseudo-classes (`:hover`, `:focus-visible`), `@keyframes`, CSS nesting/scope hashing |
| [server.laras](../../packages/web/server.laras) | HTTP/1.1 GET/POST, traversal guard, bounded bodies, static file serving | Single-threaded blocking accept loop, no `PUT`/`DELETE`/`PATCH`/`OPTIONS`, no dynamic path params (`/users/:id`), no middleware chain, no query parser |
| [wasm_host.js](../../packages/web/wasm_host.js) & [dom_wasm.laras](../../packages/web/dom_wasm.laras) | Explicit `env` WASM-to-DOM host imports, bounded 64 KB linear memory | `laras build --target wasm` is wired in [laras.laras](../../compiler/driver/laras.laras) (`command_build_wasm`) and verified end-to-end with Node.js |
| [app_demo.laras](../../examples/web/demo/app_demo.laras) | Declarative full-stack demo on `gpmdi` → `pace` (zero `linux.alloc`) | Still imports `linux` solely for `linux.bytes(payload)` due to compiler `LARAS_93` (`-> slice<mut u8>` return) |

---

## 2. Maturation Phases

### Phase W1 — Routing, Middleware & Full HTTP/1.1 (Backend, inspired by `.refs/elysia`)
- **Router table backed by GPMDI (`MODE_ART`):** replace linear `if server.eq_str(...)` chains with a declarative route registry (`router.get`, `router.post`, `router.put`, `router.delete`) using prefix/radix matching and dynamic params (`/api/items/:id`).
- **Methods & parsing:** support `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `OPTIONS` (CORS), query string parsing (`?page=1&limit=20`), and header lookup (`Content-Type`, `Authorization`, `If-None-Match`).
- **Lifecycle middleware pipeline:** `on_request` → `before_handle` (auth, rate limit, body limit) → `handler` → `after_handle` (security headers: `CSP`, `X-Content-Type-Options`, `ETag`) → `on_error`.
- **Single-source OpenAPI 3.1 generation:** derive `/openapi.json` directly from the registered GPMDI route table so docs and runtime routes can never drift.
- **Exit criteria:** route-param unit tests, CORS/405/413/403/404 E2E tests, OpenAPI 3.1 parity check against every registered route.

### Phase W2 — Rich Typed Schema & Validation (`schema.laras`)
- Complete JSON parser/emitter helpers for `u64`, `bool`, `string` (escaped UTF-8), nested objects, and bounded arrays inside GPMDI-managed regions.
- Structured field-level validation errors (`422 Unprocessable Entity` with `{ field, rule, message }`).
- Zero-allocation request/response validation hooks shared between HTTP handlers and OpenAPI 3.1 `requestBody`/`responses` schemas.
- **Exit criteria:** fuzz/adversarial test suite (malformed UTF-8, deep nesting, oversized strings, duplicate keys, missing required fields, integer overflow > `u64::MAX`).

### Phase W3 — Compiler WASM Pipeline (`--target wasm` End-to-End)
- Exposed `compiler/backend/tac_wasm.laras` via `laras build <file> [out.wasm] --target wasm` in `compiler/driver/laras.laras` (`command_build_wasm`).
- Add explicit `env.dom_set_text`, `env.dom_set_attr`, and `env.dom_set_counter_u64` import lowering when web DOM builtins are used.
- Enforce bounded linear memory (`min`/`max` pages declared explicitly) and reject unsupported host syscalls at compile time with truthful spans.
- **Exit criteria:** `laras build packages/web/dom_wasm.laras /tmp/dom_wasm.wasm --target wasm` → loaded directly by `packages/web/wasm_host.js` in Node.js (and browser) with verified DOM state updates and zero GC/runtime bloat.

### Phase W4 — Declarative UI Components, Accessibility & Scoped CSS (`ui.laras` + `css.laras`)
- **UI library:** semantic HTML5 primitives (`header`, `nav`, `main`, `footer`, `form`, `label`, `input`, `select`, `table`), required `aria-*` / `alt` accessibility helpers, and SSR-to-WASM hydration IDs (`data-signal-id`).
- **CSS library:** pseudo-classes (`:hover`, `:focus-visible`, `:disabled`), `@keyframes`, CSS custom-property themes (light/dark tokens), and scoped class generation to prevent style collisions.
- **D22 integration:** back `signals.laras` directly by a `gpmdi` region (zero manual offsets), and bind DOM nodes declaratively to derived signal IDs.
- **Exit criteria:** XSS escape suite, accessibility check (all interactive controls have labels/roles, focus states visible), light/dark visual check.

### Phase W5 — Compiler Ergonomics & Full Naming Normalization
- Support returning `slice<mut u8>` from library functions (eliminating `LARAS_93` so `app_demo.laras` removes even the `use: linux` import for `linux.bytes`).
- Normalize remaining short names (`m`, `p`, `ps`, `pe`, `s`, `n`) across `packages/web/` and `tools/lsp/` to full words per [NAMING_PACE_GPMDI_PLAN.md](NAMING_PACE_GPMDI_PLAN.md).
- Expand `tools/lsp/lsp_alloc.laras` naming checks to function parameters and struct fields (not just local `:=` bindings).

### Phase W6 — Packaging, Dev Experience & Real-World Template
- `laras new --template web <dir>` scaffolding a ready-to-run full-stack app with `gpmdi + pace`, `router`, `ui`, `css`, `signals`, OpenAPI 3.1, and offline Scalar docs.
- Live-reload dev watcher mode (`tools/docs` or `laras run --watch`) with deterministic cleanup (no orphan servers).
- Benchmarks comparing **native HTTP + SSR + WASM bridge** latency/memory against documented budgets (never changing defaults from microbenchmarks alone).

---

## 3. Recommended Execution Order

1. **W1 (GPMDI `MODE_ART` Router + OpenAPI Single Source)** — highest immediate leverage for real backend apps.
2. **W2 (Typed JSON & Validation)** — unlocks real CRUD forms and APIs safely.
3. **W3 (`laras build --target wasm`)** — closes the real compiler-to-browser WASM loop.
4. **W4 (UI Components, A11y, Scoped CSS, GPMDI-backed `signals`)** — turns `packages/web` into a pleasant day-to-day framework.
5. **W5 (Remove `LARAS_93` `slice` return limit & full naming sweep)** — eliminates the last `use: linux` shim in user apps.
6. **W6 (Template, Dev UX, Budgets)** — packages the ecosystem for new developers.

## 4. Non-Goals & Guardrails

- No mandatory Virtual DOM, no GC, no Node.js runtime required to run/build Laras web apps.
- No implicit disk I/O or raw `linux.alloc` without explicit `allow: raw_alloc`.
- No unvalidated HTML/CSS injection outside explicit `ui.raw(...)` and `css.raw_decl(...)`.
- Preserve native Linux x64 and Windows x64 parity requirements (verify each platform separately before claiming parity).

## 5. Related Documents

- [Naming, PACE & GPMDI Plan](NAMING_PACE_GPMDI_PLAN.md)
- [Named Arguments & D22 Contract](NAMED_ARGS_AND_D22.md)
- [Web Frontend Grammar](WEB_FRONTEND_GRAMMAR.md)
- [Web Backend Grammar](WEB_BACKEND_GRAMMAR.md)
- [Web Framework References (SolidJS & ElysiaJS)](WEB_FRAMEWORK_REFERENCES.md)
