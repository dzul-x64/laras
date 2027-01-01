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
  - **Production-hardening evidence (Linux x64):**
    - `dev_runner.py scan-routes --openapi`: recursive `routes/` scan + Astro 5-rule precedence + dynamic `[id]` / `game-[title]` / `[...rest]` param extraction (`ROUTE_SCAN_AND_PARAMS_OK: 9/9`) + automatic OpenAPI 3.1.0 JSON (`OPENAPI_3_1_VERIFY: 5/5`).
    - `dev_runner.py dev`: auto-rebuild + graceful restart (`os.killpg`) + build-failure isolation + `0` orphan processes.
    - Concurrency & race load test on live `server_main.laras`: `LOAD_GET_100: ok=100/100 p50=15.03ms p95=32.51ms p99=46.96ms` (`408 KiB` RSS); `RACE_BUY_20` from stock `5`, `qty=4` → **`303=1, 409=19, other=0`**, final **`stock=1, sales=1`** (`412 KiB` RSS).
    - Security suite: `WEB_SECURITY_PIPELINE_VERIFY: 5/5`, `TLS13_VERIFY: 7/7`, `TLS13_SERVER_VERIFY: 8/8`.
  - **Pure-Laras syscalls, OS CSPRNG & live HTTPS TLS 1.3 (Linux x64, `G2 == G3`):**
    - 7 Linux-first syscalls added (`linux.sleep_ms`, `linux.terminate`, `linux.wait_pid`, `linux.list_dir`, `linux.spawn_path`, `linux.getrandom`, `linux.spawn_argv`), rejecting non-Linux targets with `LARAS_70`.
    - `packages/web/pure_laras_dev_core.laras` (`PURE_LARAS_DEV_CORE_OK: entries=26`), `packages/web/pure_laras_dev_watcher.laras` (`PURE_LARAS_DEV_WATCHER_OK: files=28`), and `packages/web/pure_laras_route_scanner.laras` (`PURE_LARAS_ROUTE_SCANNER_OK: routes=1 openapi_bytes=142`, recursive `SYS_getdents64` + OpenAPI 3.1.0 emitter).
    - `packages/security/security_tls13_https_server.laras` (`aa07ad1`): live RFC 8446 TLS 1.3 HTTPS server using `linux.getrandom` per connection (`CSPRNG_RANDOMNESS_VERIFIED: ServerHello differs across runs`).
    - `packages/web_inventory/server_tls_main.laras`: live multi-connection TLS 1.3 HTTPS server wrapping real `packages/web_inventory/` + `packages/cms/` + `packages/web/` routes with **SNI**, **ALPN `h2` priority** (`http/1.1` fallback), and **fail-safe hot certificate/seed reload** (`TLS_CERT_RELOADED`, keeps old cert on corrupt/empty file).
  - **Pure-Laras HTTP/2 (RFC 9113) + HPACK (RFC 7541) over TLS 1.3 ALPN `h2` (0 raw `linux.alloc(`):**
    - `packages/web/http2_frame.laras`, `packages/web/http2_stream.laras` (16 bounded streams), `packages/web/http2_hpack.laras` (61-entry static table, **bounded 4096 B dynamic table** with FIFO eviction, canonical Huffman trie with Kraft sum == `2^30`), `packages/web_inventory/server_h2_handler.laras`.
    - `HTTP2_VERIFY: 7/7` (RFC 7541 Appendix C vectors `www.example.com` & `no-cache`, integer coding, dynamic eviction, stream guards).
    - Real independent oracle verification against `curl 8.24.0` (`nghttp2/1.70.0`), `nghttp`, and `h2load`:
      - `curl --http2`: `HTTP/2 200 /health`, `HTTP/2 200 /` (`Secure` CSRF cookie), `POST /buy` no-CSRF `403`, valid `POST /buy` `303`, `GET /stock` `{"stock":1,"sales":1,"revenue_idr":60000}`.
      - `curl --http1.1`: `HTTP/1.1 200 OK` regression clean.
      - `h2load -n 64 -c 4 -m 8`: **`64 succeeded, 0 failed, 0 errored, 0 timeout`** (`4.98s`, `12.86 req/s`).
  - **Advanced meta-framework modules (`METAFRAMEWORK_PROD_VERIFY: 6/6`, 0 raw `linux.alloc(`):**
    - `packages/web/i18n.laras` (default locale `en`, secondary `id`, URL prefix + cookie + `Accept-Language` negotiation).
    - `packages/web/assets.laras` (MIME detection, overflow-safe 32-bit hash, `Link` preload, `Cache-Control: immutable`, `<picture>`).
    - `packages/web/deploy.laras` (minimal `FROM scratch` **`Dockerfile`** generator only).
    - `packages/web/session.laras` (stateless 72-byte `HMAC-SHA256` session token with `linux.getrandom` nonce, constant-time verify, expiry reject).
    - `packages/web/telemetry.laras` (W3C `traceparent` parser/generator + structured JSON access log).
  - **Unified pure-Laras CLI (`packages/web/web_cli.laras`, Python `dev_runner.py` removed):**
    - Subcommands: `new <dir>`, `gen-routes <out_file>`, `scan-routes <routes_dir> <out_openapi_json>`, `dockerfile <binary_name> <port> <out_file>`, `bundle-js <in_js> <out_js>`, `hash-asset <in> <out_dir> <stem> <ext>`, `watch <dir> <binary> [max_polls]`.
    - Verified end-to-end as a standalone native Linux x64 binary (`ALL_WEB_CLI_TESTS_OK`: `new`, `scan-routes` OpenAPI 3.1.0, `dockerfile` 129 B `FROM scratch`, `bundle-js` tree-shaking `deadFn` out while keeping `liveFn`, `watch`).
  - **Opt-in SPA client router & pure-Laras bundler (`SPA_BUNDLER_VERIFY: 3/3`):**
    - `packages/web/router_client.js`: opt-in soft navigation (`a[data-laras-nav]`), LRU-16 prefetch cache, `document.startViewTransition` fallback, and `popstate` support (default SSR remains 0 KB JS; syntax-verified with `node --check`).
    - `packages/web/bundler.laras`: CSS comment-stripping/minification, overflow-safe 32-bit bundle hashing, and ES module export reachability tree-shaking.
  - **Linux-first `epoll` + `O_NONBLOCK` + multi-worker `SO_REUSEPORT` (`G2 == G3`, `73f7c910...`, `LARAS_70` on `windows-x64`):**
    - `linux.epoll_create()`, `linux.epoll_ctl_add(epfd, fd)`, `linux.epoll_wait(epfd, events_slice)`, `linux.set_nonblock(fd)`, and `net.listen_localhost_reuseport(port)` (host service `428`, `SO_REUSEADDR` + `SO_REUSEPORT`, backlog `64`) wired into `server_tls_main.laras`.
    - Single-worker consistency: `curl --http2` (`200 /health`, `403` no CSRF, `303` valid buy, `{"stock":1,"sales":1,"revenue_idr":60000}`), `curl --http1.1` (`200 OK`).
    - Multi-worker `--workers 4` (`spawned=4 mode=so_reuseport_epoll`): `h2load -n 64 -c 8 -m 8`: **`64 succeeded, 0 failed, 0 errored, 0 timeout`** (`4.75s`, `13.49 req/s`).
  - **Streaming SSR, typed RPC codegen, cross-file bundler & Source Map v3 (`METAFRAMEWORK_ADV_VERIFY: 3/3`):**
    - `packages/web/streaming_ssr.laras`: RFC 9112 chunked transfer encoding (`<hex>\r\n<data>\r\n`, `0\r\n\r\n`), `<div data-suspense="pending">` fallback slots, and out-of-order `<template>` DOM swap script.
    - `packages/web/rpc_codegen.laras`: scans `pub fn action_*` / `pub fn loader_*` declarations and emits Laras `dispatch_rpc` + JS `fetch` stubs (`X-Laras-RPC: 1`).
    - `packages/web/bundler.laras`: `bundle_two_modules` (cross-file `import` stripping + tree-shaking) and `emit_sourcemap_v3` (Base64-VLQ Source Map v3 JSON).
  - **Real headless Chromium E2E for `packages/web/router_client.js` (`agent-browser`, `SPA_ROUTER_E2E_DONE`):**
    - Verified `pointerenter` prefetch (single `GET /about.html`), soft navigation without reload (`alive: true`), View Transitions API invocation (`vt: 1`), DOM/URL swap (`/about.html`), and `popstate` (`history.back()` -> `/index.html`, `alive: true`).
  - **Cross-worker shared atomic state (`SYS_flock`, `G2 == G3`, `cc9af405...`, `LARAS_70` on `windows-x64`):**
    - `packages/web_inventory/shared_store.laras` synchronizes the 1024-byte `storage_adapter` snapshot via a persistent lockfile (`/tmp/laras_inventory_shared.lock`) + `linux.flock(fd, LOCK_EX/LOCK_UN)` + `unlink_at`/`create_file` across both HTTP/1.1 (`server_tls_main.laras`) and HTTP/2 (`server_h2_handler.laras`), failing closed on write error.
    - **20-request concurrent `POST /buy` race across `--workers 4`** (`stock=5`, `qty=4`, TLS 1.3 + HTTP/2): **`RACE_BUY_20_4WORKERS: 303=1 409=19 other=0`**, and all 4 subsequent `/stock` reads returned **`{"stock":1,"sales":1,"revenue_idr":60000}`** (`RACE_AND_CONSISTENCY_PASS`).
  - **DX pipeline: HMR SSE, TS/JSX transpiler & image optimization (`DX_PIPELINE_VERIFY: 3/3`):**
    - `packages/web/hmr_events.laras` + `packages/web/hmr_client.js`: SSE `/__laras_hmr` CSS hot-swap verified in headless Chromium (`agent-browser`: `alive: true`, `href: "/styles.css?v=42"` without page reload).
    - `packages/web/transpiler.laras` + `packages/web/ts_typecheck.laras` + `web_cli.laras transpile`: runs pure-Laras static type-check (rejects mismatched variable initializers and return types with line numbers, union bitmasks), strips `export interface`/`type`, optional `?:`, unions, arrays, generics, and `as Type`, and transforms recursive JSX (nested tags, props, `{expr}`, self-closing `<img />`, `<>...</>` fragments). Verified against `node --check` + live VNode execution (`App("Laras")`) and fail-closed rejection (`type_errors=2`).
    - `packages/web/image_codec.laras` + `packages/web/image_opt.laras` + `web_cli.laras gen-image`: **100% pure-Laras** RFC 2083 PNG encoder (CRC32 + Adler-32 + DEFLATE stored blocks), RFC 9649 WebP lossless `VP8L` encoder (canonical flat 8-bit Huffman trees), **ITU-T T.81 Baseline JFIF color YCbCr 4:2:0 lossy JPEG encoder** (`encode_jpeg_ycbcr420` with real 2D 8×8 integer DCT, **Annex K.1 QT0/QT1 quantization matrices with IJG quality scaling `1..100`**, **Annex K.3.3.1/K.3.3.2 separate DC Huffman tables**, 162-symbol flat 8-bit AC Huffman, `0xFF -> 0xFF 0x00` byte-stuffing), grayscale JPEG (`encode_jpeg_lossy_gray`), and nearest-neighbor RGBA8 resizer (`resize_rgba_nn`); **temporary `avifenc`/`magick` CLI bridge removed**. Verified with `file` + `magick identify`: `pure.png` (`PNG 8x8 8-bit sRGB 332B`), `pure.webp` (`WEBP 8x8 8-bit sRGB lossless with alpha 434B`), `pure.jpg` (`JPEG 8x8 8-bit Grayscale 170B`), and **`pure_std.jpg` (`JPEG 8x8 8-bit sRGB DirectClass components 3 512B`)**.
    - `packages/web/ts_types.laras` + `packages/web/ts_typecheck.laras` + `packages/web/ts_structural_verify.laras` (Phases 1–4+): interned GPMDI type arena supporting structural object subtyping (width subtyping via variables, optional `?`, missing field, wrong property type), **fresh object literal excess property checks (`TS2353`)**, **intersection types (`A & B`)**, **`readonly` property & `Readonly<T>` mutation rejection (`TS2540`)**, **`enum` object binding (`TS2322`)**, **`satisfies Type` checks (`TS1360`)**, **non-null assertion (`x!`)**, **typed array literal element checking (`string[]`, `number[]`, `boolean[]`)**, **non-generic function parameter arity (`TS2554`), argument type (`TS2345`), and call-initializer return type checking**, generic call-site inference (`function id<T>(x: T): T`), distributive conditional types (`T extends U ? X : Y`), core utility types (`Partial<T>`, `Required<T>`, `Readonly<T>`, `Pick<T, "k">`, `Omit<T, "k">`), and control-flow narrowing (`if (x !== null)`, `if (typeof x === "string" | "number" | "boolean")`). Verified: **`TS_STRUCTURAL_VERIFY: 12/12`** and **cross-checked directly against local Microsoft `tsc 5.9.3 --noEmit --strict`: `TSC_ORACLE_PARITY: 32/32`**.
  - **Unified meta-framework showcase, code-splitting & Fast Refresh (Linux x64, 0 raw `linux.alloc(`):**
    - `packages/web/bundler.laras`: added `code_split_dynamic_imports(...)` rewriting dynamic `import("...")` to `window.__laras_load_chunk("...")` with idempotent chunk loader shim.
    - `packages/web/hmr_client.js`: added state-preserving Fast Refresh (`event: module-refresh` saving/restoring `window.__laras_state` across dynamic ES module re-import; syntax-verified with `node --check`).
    - `packages/web/meta_app.laras`: single standalone native Linux x64 server wiring `i18n` (`/en/`, `/id/`, `Accept-Language`), `telemetry` (W3C `traceparent` + JSON access log), `streaming_ssr` (chunked HTML shell + Suspense `<template>` swap), `session` (`HMAC-SHA256` token issue + constant-time verify), `POST /__rpc/inc` (`X-Laras-RPC: 1`), `GET /__laras_hmr` (`event: module-refresh`), and `assets` (`<picture>`). Verified live: **`META_APP_E2E: 6/6`**.
  - **Reactive component runtime, scoped CSS & production TLS 1.3 HTTP/2 meta-routes (Linux x64, 0 raw `linux.alloc(`):**
    - `packages/web/runtime.js`: opt-in zero-dependency browser runtime with fine-grained `signal`, `computed`, `effect`, `batch`, `onCleanup`, and **keyed DOM list reconciliation (`renderList`)**. Verified in real headless Chromium (`agent-browser`): `countText: "5:10"`, `sameNode: true` (DOM identity preserved across reorder), `cleaned: 1` (`onCleanup` fired on unmount), `remaining: 1`.
    - `packages/web/bundler.laras`: added `scope_css(...)` (Svelte/Vue-style `.cls[data-l-<tag>]` selector scoping with zero runtime overhead).
    - `packages/web_inventory/server_h2_handler.laras` + `server_tls_main.laras`: wired **W3C `traceparent` header** (per-response OS `getrandom`), **`alt-svc: h3=":8444"; ma=86400`**, `/id/meta`, `/en/meta`, and `POST /__rpc/ping` directly into live **TLS 1.3 + HTTP/2 + HPACK + `epoll` + `SO_REUSEPORT --workers 4`**. Verified with **`curl --http2`** (`4/4` pass + `H2_ALT_SVC_H3_PASS`) and **`h2load -n 64 -c 8 -m 8`**: **`64 succeeded, 0 failed, 0 errored, 0 timeout`** (`5.80s`, `11.04 req/s`).
  - **Pure-Laras QUIC v1 (RFC 9000/9001) + HTTP/3 (RFC 9114) + QPACK (RFC 9204) foundation (Linux x64, `G2 == G3` `e6791f80...`, 0 raw `linux.alloc(`):**
    - Real Linux x64 UDP `SOCK_DGRAM` host ops `431..433` (`net.udp_bind_localhost`, `net.udp_recvfrom`, `net.udp_sendto`), rejecting `windows-x64` with `LARAS_70`. Verified live with Python `socket.SOCK_DGRAM` client (`UDP_REAL_ECHO_PASS`: `b'hello-laras-quic-udp-431'`).
    - `packages/security/security_aes128_gcm.laras` + `security_aes128_gcm_verify.laras`: pure-Laras FIPS-197 AES-128 + NIST SP 800-38D GCM AEAD (constant-time tag check). Verified: **`AES128_GCM_VERIFY: 3/3`** (FIPS-197 Appendix B KAT + NIST SP 800-38D TC1 + AAD roundtrip/tamper).
    - `packages/web/quic_varint.laras`, `quic_packet.laras`, `quic_tls.laras`, `http3_qpack.laras` (99-entry static table + bounded **4096 B dynamic table** with FIFO eviction), `http3_frame.laras` (`DATA`/`HEADERS`/`SETTINGS`/`GOAWAY`, `QPACK_MAX_TABLE_CAPACITY=4096`), `http3_verify.laras`. Verified: **`HTTP3_VERIFY: 5/5`** (including all 5 **official RFC 9001 Appendix A.1 Initial key derivation vectors**).
- **Remaining honest limits:** HTTP/3 live UDP handshake state machine (ClientHello → ServerHello → Finished → 1-RTT `STREAM` serving `curl --http3-only` end-to-end) and QUIC loss recovery/congestion control are not yet wired into a live `server_h3_main.laras`. `ts_types.laras`/`ts_typecheck.laras` cover the verified 32-case core structural TS engine (not full 100% Microsoft `tsc` parity). `image_codec.laras` covers lossless PNG/WebP and lossy grayscale + color YCbCr 4:2:0 DCT Baseline JPEG (Annex K.1/K.3.3; no AVIF/VP8 encoder yet). Windows x64 native (`B11`/`B12`), Zed UI (`B11`), physical Android (`PHYSICAL_APK`), and `D36 CVN` cannot be executed/verified from this Linux-only host.
