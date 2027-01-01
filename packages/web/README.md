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

- **Working today** on Linux x64 (0 raw `linux.alloc(`, 100% GPMDI/PACE):
  - Stages 1–4 (`65918c1`): `middleware.laras` (path-encoding guard `400`, SvelteKit-grade raw HTTP CSRF `403`), `server.laras` (`GET`/`POST`/`PUT`/`PATCH`/`DELETE`, cookie flags + overflow-free integrity tag, `Transfer-Encoding: chunked`), `ui.laras` (nested layouts, slots, ARIA `role="alert"` error boundary, `<laras-island>`), `route_gen.laras` (runnable `dispatch_route_id`), `ssg.laras` (epoch-gated SSG + 64-bit content-hash asset fingerprinting), `wasm_host.js` (5 hydration schedules + `nextIslandId` + `parseIslandState`), and `web_cli.laras` (`new`, `gen-routes`, `hash-asset`).
  - **Real headless Chromium E2E (`agent-browser 0.45.1` + Chrome for Testing `159.0.8154.112`):**
    - `dom_wasm.wasm` (133 bytes) + `wasm_host.js`: **`BROWSER_E2E_PASS:5/5`** (`load`, `only`, `idle`, `visible`/`IntersectionObserver`, `media`/`matchMedia`).
    - Live `packages/web_inventory/server_main.laras` (427 KB native static binary): initial SSR (`Stok 5`, `Penjualan 0`, `Pendapatan 0`), real browser form fill/click PRG `303` (`Stok 1`, `Penjualan 1`, `Pendapatan 60000`), SSE `/events` (`{"s1":1}`), second buy conflict (`409`), raw `POST /buy` without CSRF (`403`), `/%252fadmin` (`400`), and public `/cms/preview` (`403`).
- **Remaining limits:** no file-watcher `laras dev` yet, `gen-routes` does not yet crawl nested `routes/` directories automatically, and Windows x64 native (`B11`/`B12`) / Zed UI (`B11`) / physical Android (`PHYSICAL_APK`) remain unverified from Linux.
