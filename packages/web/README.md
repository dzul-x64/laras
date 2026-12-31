# `packages/web/` — Laras Full-Stack Web Package (Option 3)

Standalone full-stack web package kept **outside `library/std/`** with strict one-way module dependencies:

```text
packages/web/
├── schema.laras   # Shared API contract, JSON validation, OpenAPI 3.1 builder
├── signals.laras  # D22 reactive runtime (source/derived, stop-propagation, cycle check) -> schema
├── ui.laras       # Declarative HTML/UI builder (auto-escaped + raw_html escape hatch) -> schema
├── css.laras      # Declarative CSS builder (typed units + css.raw escape hatch) -> schema
├── server.laras   # Native HTTP/1.1 helpers, traversal guard, bounded bodies -> schema
├── bridge.js      # Minimal thin JS host bridge (~1 KB, no Virtual DOM)
├── wasm_host.js   # Explicit WASM-to-DOM host import loader (bounded 64 KB linear memory)
├── dom_wasm.laras # Minimal WASM-target reactive counter module
└── app_demo.laras # Declarative end-to-end demo serving UI, CSS, API, OpenAPI 3.1, and Scalar docs
```

## Run Locally

From the repository root:

```bash
laras run packages/web/app_demo.laras
```

Endpoints (default `http://127.0.0.1:8090`):
- `/` — declarative HTML UI with auto-escaped text, explicit `raw_html`, reactive counter, and stock purchase demo
- `/styles.css` — declarative CSS with `:root` tokens, Grid/Flex, `@media`, and explicit `css.raw`
- `/bridge.js` — thin JS bridge for `data-action` events
- `/health` — service health JSON
- `/api/state` — current `{ "count": ..., "doubled": ..., "stock": ..., "evals": ... }`
- `/api/inc` (`POST`) — increments `SIG_COUNT` and updates derived `SIG_DOUBLED` via `signals.laras`
- `/api/sales` (`POST`, `{"qty": 4}`) — atomic sale against stock `5` (`200` → `1` left, second request → `409 Conflict`, invalid/`qty=0` → `400 Bad Request`)
- `/openapi.json` — live OpenAPI 3.1.0 specification
- `/api-docs/` — offline **Scalar** 3-column API viewer backed by vendored `docs/reference/api/vendor/scalar-api-reference.js`

## Status & Limits

- **Working today** on Linux x64 using **named arguments** (`fn(param: expr)`) and the D22 `signals.laras` runtime (tested with unit + live E2E HTTP suite).
- **WASM DOM binding** is represented via the thin `bridge.js` + HTTP API seam; direct WASM-to-DOM host imports are not yet wired.
- **Browser visual check** is still manual (automated HTTP checks verify status codes and payload contents).
