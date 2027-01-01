# Web Meta-Framework Ecosystem Design

Status: proposed design (owner-approved direction, 2027-01-01). Baseline: `2bf3b16` on `main`.
Scope: typed `config.laras`, extension points (A to C), `systemd` + `runit` deploy generators, existing hydration contract completion. Documentation and examples are deferred by owner decision. Platform-specific deploy adapters (Vercel, Cloudflare, Netlify) are held.

## Intent and why

`packages/web/` has 10 measurable capabilities (`metaframework_parity_verify.laras` 10/10) and supporting HTTP/2, HTTP/3/QUIC, VP8/AVIF and TypeScript modules, but no extension points, only one deploy target (`Dockerfile` FROM scratch in `deploy.laras`), and a hydration contract whose pieces are not yet connected (`ui.island_open` emits attributes, `wasm_host.js` implements a generic host, `dom_wasm.laras` only calls `println`). Source inspection of `/home/da578/Documents/Projects/js_framework_ref/` (Next.js, Nuxt, SvelteKit; sources only, no builds) shows the missing piece is extensibility and packaging, not the 10-feature checklist.

The goal is to move Laras from a verified core + toolchain toward an extensible platform **without** adding a second language, a foreign runtime, a mandatory Virtual DOM, or a new parser.

## Decisions already made by the owner

1. Configuration uses **native Laras** (`config.laras`), not `laras.toml`. `web_cli new` stops writing `laras.toml`, `main.laras` and `styles.css`; it writes only `config.laras`. `laras.toml` remains the frozen compiler project manifest (`Laras_Philosophy.md:368`); there is no overlap of responsibility.
2. Configuration uses **Bentuk 2**: closed sets are `enum` types with exhaustive `match`, not string discriminants. Compiler support for `enum` in struct fields, function return types, `List<T>` and struct/string payloads is fixed first.
3. Extension points target **C (build-time modules)**, approached **from A (static hook table) first**.
4. Deploy expands to **systemd** and **runit** (Void Linux semantics), generated deterministically. Platform-specific targets are held.
5. Hydration keeps **the existing island + generic `wasm_host.js` contract**; no `zero_js` mode is introduced. The 0 KB app JS + ~6.7 KB generic host model is retained; pure hypermedia is acknowledged but not implemented.
6. Documentation and user examples are skipped for now.

## Constraints

- Frozen ecosystem direction (`AGENTS.md`, `Laras_Philosophy.md:91`): one native general-purpose language; Native Linux x64 and Windows x64 preserved; no JS/C++/Python/Rust target; no mandatory MSVC, foreign runtime or GC; no mandatory Virtual DOM; WASM requires explicit imports and bounded memory; unsupported operations rejected with spans.
- D16 (`Laras_Philosophy.md:1031`): configuration uses ordinary Laras expressions in `.laras` files, library-defined types, constructors, named arguments, nested collections; static config is literal constant data or a bounded pure function; no file, network or process IO and no hidden effects; applying changes is explicit execution. No extra markup grammar, data mode or type system.
- 35.2 B (`Laras_Philosophy.md:997`): typed `Package(...)` constructor with `Dependency(...)`/`Provider(...)`, not a dedicated package grammar.
- M15 (`Laras_Roadmap.md:88`): workspace, deterministic resolution, lockfile, checksum, vendoring, offline install are the prerequisite for third-party package distribution; local in-project modules do not require M15.
- Execution rules: work on `main`; no new CI, service, second mandatory session or recurring audit; `git diff --check` clean; English public API docs; no stage logs in source; no publication authority.
- Claims of platform runtime behavior require real execution on that platform; generated config that is not executed is reported as *generated config verified, runtime not executed*.

## Approaches considered

| Area | Options | Chosen | Reason |
|---|---|---|---|
| Config format | `laras.toml` vs native `config.laras` | native `config.laras` | One language, one semantic authority; no second parser; D16 |
| Config typing | string discriminants (`kind`, `phase`, `mode`) vs typed `enum` | typed `enum` (Bentuk 2) | Exhaustive `match` makes unsupported targets/phases a compile error; uses existing type system |
| Extension points | A static hooks; B dynamic binary plugins; C build-time modules | A then C | B conflicts with static native build and deterministic cleanup; C needs no plugin ABI, compiles modules with the app/CLI |
| Deploy | A deterministic profile generator; B per-platform adapter packages | A (systemd + runit) | B depends on M15 and foreign SDKs; A is pure deterministic text generation testable locally |
| Hydration | pure hypermedia (0 KB total JS); generic host + WASM island; Virtual DOM client | generic host + WASM island (existing) | Owner rejected a new `zero_js` mode; Virtual DOM violates non-goals |

## Architecture

### 1. Compiler: `enum` type-annotation completion

Native enum syntax already works for `enum Name:` declaration, unit variants, `u64`/`bool` payloads, `Name.Variant(expr)` construction, and exhaustive `match` with payload binding. Probes on `2bf3b16` (`/tmp/opencode/enum_probe*.laras`) show:

- `LARAS_40`: enum as a struct field type, `List<Enum>`, enum payload of struct type, `string` payload used in an expression.
- `LARAS_93`: enum as a function return type.

Fix `resolve_type_annotation` and its consumers in `compiler/ir/laras_to_tac.laras` so that enum types are valid in struct fields, function signatures, `List<T>`, and struct/`string` payloads; keep exhaustiveness and duplicate-arm diagnostics intact. **Owner decision 2a:** enums use a single-word PACE/GPMDI boxed handle consistently in struct fields, `List<T>` and function returns across Native, C and WASM; payload `string` and `struct` must be fully functional in Phase 1 (not merely type-checked), with ownership and deterministic cleanup preserved. Add native regression probes for every case above plus negative cases (unknown variant `42`, payload type mismatch `40`, non-exhaustive `match`).

### 2. Typed `config.laras` model (in `packages/web/`)

```
enum DeployKind:
    Systemd(SystemdOptions)
    Runit(RunitOptions)
    DockerScratch(DockerScratchOptions)

enum HookPhase:
    OnRequest
    BeforeHandle
    AfterHandle
    OnError

enum HydrationMode:
    IslandWasm

struct SystemdOptions:
    service: string
    description: string
    user: string
    working_directory: string
    exec_start: string
    restart: string

struct RunitOptions:
    service: string
    user: string
    log_enabled: bool
    autostart: bool
    exec_command: string

struct DockerScratchOptions:
    binary_name: string
    port: u64

struct RouteConfig:
    directory: string
    layout: string
    error_page: string

struct Hook:
    symbol: string

struct HookBinding:
    phase: HookPhase
    hook: Hook

struct HydrationConfig:
    mode: HydrationMode
    wasm_path: string

struct BuildModule:
    symbol: string

struct DeployTarget:
    kind: DeployKind

struct WebConfig:
    app_name: string
    routes: RouteConfig
    hooks: List<HookBinding>
    hydration: HydrationConfig
    deploy: List<DeployTarget>
    build_modules: List<BuildModule>
```

`service` belongs only to the deploy options, never duplicated on `DeployTarget`. `DockerScratch` carries `binary_name` and `port` required by `emit_dockerfile`; `SystemdOptions` carries `working_directory` and `exec_start` required by the unit emitter. `Hook.symbol`, `BuildModule.symbol` and file paths stay `string` because they are open-ended names (no first-class function pointer in the native target); `HookPhase`, `DeployKind` and `HydrationMode` are enums. `config.laras` is a pure function `pub fn web_config() -> WebConfig` returning literal data.

**Owner decision 1a — runtime loading:** `source_graph.read_modules` resolves `use:` statically at compile time. `web_cli apply` therefore emits a small generated driver that does `use: config` and calls `web_config()`, then compiles and runs that driver through `laras build`/`laras run`. There is no dynamic loading of an arbitrary path into a prebuilt binary, and `web_cli` keeps its existing `use: linux` base.

### 3. Extension points, phase A then C

**Owner decision 3a — runtime contract:** hook functions take `(arena: slice<mut u8>, request_offset: u64, request_length: u64) -> u64` status. `on_request` and `before_handle` may short-circuit with an HTTP status; `on_error` runs when a handler or earlier hook fails.

- **Phase A:** `web_cli apply` emits `generated_hooks.laras` from `WebConfig.hooks` with explicit ordered dispatch at `on_request`, `before_handle`, `after_handle`, `on_error`, and injects that dispatch into the real `server.laras` request pipeline (real consumer). Hook functions are ordinary Laras functions in the same project; effects follow target capabilities. Verified by positive and adverse request/response checks on real HTTP requests, including CSRF rejection, rate-limit rejection and hook order.
- **Phase C:** `WebConfig.build_modules` names pure Laras build functions executed by `web_cli apply` (through the generated driver, decision 1a) to contribute routes, `<head>` fragments, auto-imports or generated artifacts. No interpreter or new grammar; modules compile natively with the driver and run only on explicit execution (D16). A generated artifact is written deterministically and idempotently; conflicting contributions are rejected.

### 4. Deploy generators (`deploy.laras`, `web_cli`)

Based on `void-linux/void-docs` (`src/config/services/index.md`) and `runsv(8)`:
- runit service directory requires executable `run` (`exec` in foreground); optional `check` (exit 0 = available), `finish` (receives exit code and `waitpid` status byte), `conf` (env sourced by `run`), `log/run` (pipe from service stdout to log stdin), `down` (no autostart). Void enables via symlink `/etc/sv/<name>` → `/var/service/`, manages via `sv up|down|restart|status|once`; `supervise/` is created on first run.
- `emit_systemd_unit(...)` emits `[Unit]`, `[Service] Type=simple`, `ExecStart`, `Restart=on-failure`, `User`, `WorkingDirectory`, `[Install] WantedBy=multi-user.target`.
- `emit_runit_service(...)` emits `run` (`#!/bin/sh`, `exec`, `chpst -u` when `user` is set), `log/run` (`svlogd -tt` when `log_enabled`), `finish`, `conf`, `down` when `autostart == false`.
- `web_cli deploy <config> <out_dir>` dispatches on `match target.kind:` exhaustively and writes each target into a distinct subdirectory. Verification compares exact bytes against literal expectations and runs `sh -n` on generated shell scripts. No claim of supervisor execution unless systemd/runit actually runs in the verification host.

### 5. Hydration completion (existing contract)

`ui.island_open` already emits `data-island-id`, `data-wasm`, `data-hydrate`, `data-signal-state`; `wasm_host.js` (6,734 bytes, one generic file for all apps) already implements `hydrateAllIslands`, `scheduleIslandHydration` (`load|idle|visible|media|only`), `env.dom_set_text` and `env.dom_set_attr`; `sse.emit_hydration_id` emits hierarchical IDs. `dom_wasm.laras` currently only calls `println`, and `compiler/backend/tac_wasm.laras` emits only `env.print_u64`/`env.print_str` with a fixed 1-page memory.

**Owner decision 4b — compiler/IR WASM change:** add explicit `env.dom_set_text`/`env.dom_set_attr` import declarations source-side, a `hydrate` entry that receives initial state from `data-signal-state`, and capability + bounded-memory declarations. Connect `wasm_host.js` to that ABI and verify with a real WASM module (label browser emulation if run in Node.js). Unsupported WASM operations are rejected before publication with a source span and target diagnostic.

**Owner decision 5a — platform scope:** the generated CLI (`web_cli apply`/`deploy`) and new deploy targets are verified on Linux x64 only; the compiler must not regress Windows x64. Windows execution of the new CLI is not claimed.

## Ordered implementation phases and evidence

1. **Compiler enum fix** — probes for struct field, return type, `List<T>`, struct/`string` payload; negative cases `42`/`40`/non-exhaustive `match`; `git diff --check` clean.
2. **`config.laras` typed model + `web_cli new` contract change** — `new` writes only `config.laras`; positive compile of a full `web_config()`; adverse cases unknown enum variant, wrong field type, non-exhaustive `match`, file IO in config; existing `web_verify`, `metaframework_*` suites remain green.
3. **Extension phase A** — generated hook dispatch, positive and adverse (CSRF reject, rate-limit reject, hook order) checks; existing suites green.
4. **Deploy generators** — `systemd` + `runit` byte-exact output, `sh -n`, exhaustive `match`; `docker-scratch` preserved.
5. **Extension phase C** — pure build-time module adds a route/artifact idempotently; adverse case impure or conflicting module rejected.
6. **Hydration completion** — real WASM island + `wasm_host.js` test; import/capability and memory bounds declared.

Every phase records task ID, revision, actual host, changed paths, command, expected vs observed result, and evidence location outside the source tree. Unrun checks are never marked passed.

## Non-goals and deferred items

- No `laras.toml` parsing for web config, no TOML/YAML/KDL config grammar.
- No dynamic binary plugin ABI, no foreign runtime, no JS target, no Virtual DOM.
- No `zero_js` or pure-hypermedia mode.
- No platform-specific deploy adapters; no documentation or user example catalog yet.
- No M15 package registry or third-party distribution in this scope; only in-project modules.

## Resolved decisions (owner, 2027-01-01)

1. **Runtime loading:** 1a — generated driver with `use: config`, compiled and run via `laras build`/`laras run`.
2. **Enum representation:** 2a — single-word PACE/GPMDI boxed handle; full `string`/`struct` payload in Phase 1.
3. **Hook and build-module runtime:** 3a — `(arena, request_offset, request_length) -> u64`, short-circuit on `on_request`/`before_handle`, `on_error` on failure, dispatch injected into real `server.laras`; Phase C emits idempotent artifacts.
4. **WASM hydration ABI:** 4b — compiler/IR change for `env.dom_*` imports, `hydrate` entry, capability and memory bounds.
5. **Platform scope:** 5a — Linux x64-only for the new CLI and deploy targets; compiler preserves Windows x64 without regression, with no Windows CLI claim.
