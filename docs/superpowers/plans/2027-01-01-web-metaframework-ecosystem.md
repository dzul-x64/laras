# Web Meta-Framework Ecosystem Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give `packages/web/` a typed `config.laras`, extension points A then C, `systemd` + `runit` deploy generators, and the compiler-backed WASM hydration ABI while preserving frozen language and platform contracts.

**Architecture:** Enum types gain a single-word PACE/GPMDI boxed representation so `config.laras` can be a pure `WebConfig` value. `web_cli apply` emits a generated driver that statically `use: config` and runs via `laras build`/`laras run`; hooks dispatch into the real `server.laras`, build modules emit idempotent artifacts, and `deploy.laras` generates systemd/runit files from exhaustive `match`. WASM hydration adds `env.dom_*` imports and a `hydrate` entry.

**Tech Stack:** Laras (native Linux x64, C emission, WASM), `packages/web/` modules, PACE/GPMDI, `wasm_host.js`.

**Spec:** `docs/superpowers/specs/2027-01-01-web-metaframework-ecosystem-design.md`

## Global Constraints

- Work on `main`; record HEAD and status before edits; preserve user edits; no new CI, service, second mandatory session or recurring audit.
- One native general-purpose language; no JS/C++/Python/Rust target; no mandatory MSVC, foreign runtime or GC; no mandatory Virtual DOM.
- Native Linux x64 and Windows x64 compiler parity preserved; new CLI and deploy verified on Linux x64 only, with no Windows CLI claim.
- D16: config uses ordinary Laras expressions in `.laras`, library-defined types, constructors, named args, nested collections, literal data or bounded pure function; no file/network/process IO and no hidden effects; applying changes is explicit execution; no extra markup grammar, data mode or type system.
- 35.2 B: typed constructors, no dedicated package grammar. M15 (workspace/lockfile/checksum) is not in this scope; only in-project modules.
- WASM: explicit imports, bounded memory, explicit permissions; unsupported operations rejected before publication with source span and target diagnostic.
- Public API docs in English; no stage logs in source; `git diff --check` clean; evidence stored outside the source tree; never mark an unrun check passed.

## Review Focus

1. **Enum payload ownership and cleanup** — dropping or reassigning a boxed enum holding `string` or `struct` payload must not leak or double-free: pinned by Task 1 cleanup/lease probe.
2. **Non-exhaustive `match` and unknown variant on enum-valued config** — adding a `DeployKind` variant must break existing generators at compile time: pinned by Task 1 and Task 4 compile-fail probes.
3. **Generated driver resolution of a project-local `config.laras`** — `use: config` must resolve from the generated entry without hardcoding repo paths: pinned by Task 2 generated-driver run from `/tmp/opencode`.
4. **Hook short-circuit and `on_error` on a real HTTP request** — a rejecting `before_handle` hook must stop the handler and return its status; a failing handler must invoke `on_error`: pinned by Task 3 real loopback request checks.
5. **Idempotent build-module artifact and WASM capability violation** — running `apply` twice must not duplicate generated contributions; an undeclared `env.dom_*` import or out-of-bounds WASM memory must be rejected: pinned by Task 5 and Task 6 adverse probes.

---

### Task 1: Enum as a first-class aggregate value (PACE/GPMDI boxed handle)

**Files:**
- Modify: `compiler/ir/laras_to_tac.laras` (`resolve_type_annotation`, `construct_enum`, `parse_enum_match`, `enum_variant_find`, `enum_variant_count`, struct field and `List<T>` lowering)
- Create: `compiler/laras_native/enum_aggregate_verify.laras`

**Interfaces:**
- Consumes: existing `enum Name:` declaration, `Name.Variant(expr)`, `match` lowering, PACE/GPMDI allocation contracts.
- Produces: enum values usable as struct field types, function parameter/return types, `List<T>` elements, with `u64`, `bool`, `string` and struct payloads; single-word boxed handle with deterministic cleanup.

- [ ] **Step 1: Write the failing verification program**

Create `compiler/laras_native/enum_aggregate_verify.laras` covering: `enum DeployKind` with `Systemd(SystemdOptions)`, `Runit(RunitOptions)`, `DockerScratch(DockerScratchOptions)`; struct field `kind: DeployKind`; `pub fn make_kind() -> DeployKind`; `List<DeployKind>`; exhaustive `match` with payload binding on `string` and struct fields; drop/reassign of a boxed enum holding a `string` payload; print `ENUM_AGGREGATE_VERIFY: N/N`.

- [ ] **Step 2: Run it to verify it fails**

Run: `laras run compiler/laras_native/enum_aggregate_verify.laras`
Expected: FAIL with `LARAS_40` (struct field / `List<T>` / struct or `string` payload) or `LARAS_93` (enum return type).

- [ ] **Step 3: Implement single-word boxed enum representation**

In `compiler/ir/laras_to_tac.laras`, recognize `enum` declarations in `resolve_type_annotation`, allocate the tag+payload box through PACE/GPMDI with one handle word in struct fields, lists and signatures, and bind ownership/cleanup to the handle. Keep `construct_enum` and `parse_enum_match` diagnostics `42` (unknown variant), `40` (payload type mismatch) and duplicate/non-exhaustive arm checks intact; apply the same representation across Native, C emission and WASM lowering.

- [ ] **Step 4: Run positive and adverse probes**

Run: `laras run compiler/laras_native/enum_aggregate_verify.laras`
Expected: `ENUM_AGGREGATE_VERIFY: N/N` with N equal to the number of checks written in Step 1.
Adverse probes (separate temp files outside the tree): unknown variant → `42`; wrong payload type → `40`; non-exhaustive `match` → compile error; boxed string payload drop/lease → no leak or double release.
Run existing gates: `laras run compiler/laras_native/laras_to_tac_verify.laras`, `laras run compiler/laras_native/stage6_verify.laras`, `laras run packages/web/metaframework_parity_verify.laras`, `laras run tools/spec_check/laras_check.laras -- --check`.

- [ ] **Step 5: Commit**

`git add compiler/ir/laras_to_tac.laras compiler/laras_native/enum_aggregate_verify.laras && git commit -m "feat(compiler): box enum values as single-word PACE handles"`

---

### Task 2: Typed `config.laras` model, `web.laras` facade and `web_cli new`

**Files:**
- Create: `packages/web/web_config.laras`, `packages/web/web.laras`
- Modify: `packages/web/web_cli.laras` (`command_new`, `command_help`, add `apply`/`deploy` dispatch stubs)
- Create: `packages/web/web_config_verify.laras`

**Interfaces:**
- Consumes: Task 1 enum-as-field/return/`List<T>` support.
- Produces: types `DeployKind`, `HookPhase`, `HydrationMode`, `SystemdOptions`, `RunitOptions`, `DockerScratchOptions`, `RouteConfig`, `Hook`, `HookBinding`, `HydrationConfig`, `BuildModule`, `DeployTarget`, `WebConfig`, and `web_config()` contract for `config.laras`. `web.laras` makes `use: web` resolvable via `source_graph.read_modules`.

- [ ] **Step 1: Write the failing config verification**

Create `packages/web/web_config_verify.laras` containing a full `web_config()` value (matching the spec type list), plus checks for `match target.kind:` and `match binding.phase:` exhaustiveness, and `WEB_CONFIG_VERIFY: N/N`.

- [ ] **Step 2: Run it to verify it fails**

Run: `laras run packages/web/web_config_verify.laras`
Expected: FAIL because `packages/web/web_config.laras` and `web.laras` do not exist.

- [ ] **Step 3: Implement the typed config model and `web_cli new` change**

Implement the exact types from the spec's Architecture §2 in `packages/web/web_config.laras` and a `use:` facade in `packages/web/web.laras`. Change `command_new` to write **only `config.laras`** (no `laras.toml`, `main.laras`, `styles.css`), emitting a valid `pub fn web_config() -> WebConfig` template; update `command_help`. Add `apply` and `deploy` argument dispatch in `web_cli.laras` delegating to Tasks 3–4.

- [ ] **Step 4: Run positive and adverse checks**

Run: `laras run packages/web/web_config_verify.laras` → `WEB_CONFIG_VERIFY: N/N`.
Run: `laras run packages/web/web_cli.laras -- new /tmp/opencode/laras_new_probe` → `WEB_CLI_NEW_OK`, directory contains only `config.laras`.
Adverse: unknown enum variant → `42`; wrong field type → `40`; non-exhaustive `match` on `HookPhase` → compile error; file IO inside `web_config()` → compile error.
Run: `laras run packages/web/web_verify.laras`, `laras run packages/web/metaframework_parity_verify.laras`.

- [ ] **Step 5: Commit**

`git add packages/web/web_config.laras packages/web/web.laras packages/web/web_config_verify.laras packages/web/web_cli.laras && git commit -m "feat(web): typed config.laras model and new-only scaffold"`

---

### Task 3: Extension phase A — generated hook dispatch in `server.laras`

**Files:**
- Modify: `packages/web/server.laras`, `packages/web/web_cli.laras`, `packages/web/route_gen.laras`
- Create: `packages/web/hook_codegen.laras`, `packages/web/hook_verify.laras`

**Interfaces:**
- Consumes: `WebConfig.hooks: List<HookBinding>`, Task 2 `web.laras` facade.
- Produces: `hook_codegen.emit_hooks(buffer: slice<mut u8>, offset: u64, hooks: List<HookBinding>) -> u64` emitting `generated_hooks.laras`; hook signature `(arena: slice<mut u8>, request_offset: u64, request_length: u64) -> u64`; dispatch phases `on_request`, `before_handle`, `after_handle`, `on_error` wired into `server.laras`.

- [ ] **Step 1: Write the failing hook verification**

Create `packages/web/hook_verify.laras` with positive and adverse checks on `hook_codegen.emit_hooks` output (phase order, all four phases, short-circuit status) and real loopback HTTP requests through the hook pipeline: allow, CSRF reject, rate-limit reject, and `on_error` on handler failure. Print `HOOK_VERIFY: N/N`.

- [ ] **Step 2: Run it to verify it fails**

Run: `laras run packages/web/hook_verify.laras`
Expected: FAIL because `hook_codegen.laras` does not exist.

- [ ] **Step 3: Implement hook emission and server injection**

Implement `hook_codegen.emit_hooks` with deterministically ordered dispatch per `HookPhase`; wire the four phases into `server.laras` so `on_request`/`before_handle` may short-circuit with an HTTP status and `on_error` runs on failure. Extend `web_cli apply` to emit `generated_hooks.laras` plus the generated driver (decision 1a: driver `use: config`, compiled/run via `laras build`/`laras run`).

- [ ] **Step 4: Run positive and adverse checks**

Run: `laras run packages/web/hook_verify.laras` → `HOOK_VERIFY: N/N`.
Run generated-driver apply from `/tmp/opencode` with a project-local `config.laras` → expected generated hook file and exit 0.
Run existing gates: `packages/web/metaframework_verify.laras`, `metaframework_e2e_verify.laras`, `web_verify.laras`, `web_cli.laras -- scan-routes`.

- [ ] **Step 5: Commit**

`git add packages/web/hook_codegen.laras packages/web/hook_verify.laras packages/web/server.laras packages/web/web_cli.laras packages/web/route_gen.laras && git commit -m "feat(web): phase A static hook dispatch in server pipeline"`

---

### Task 4: Deploy generators for systemd and runit

**Files:**
- Modify: `packages/web/deploy.laras`, `packages/web/web_cli.laras`
- Create: `packages/web/deploy_verify.laras`

**Interfaces:**
- Consumes: `WebConfig.deploy: List<DeployTarget>`, `DeployKind` exhaustive `match` from Task 1.
- Produces: `emit_systemd_unit(buffer: slice<mut u8>, offset: u64, options: SystemdOptions) -> u64`, `emit_runit_service(buffer: slice<mut u8>, offset: u64, options: RunitOptions) -> u64`, `emit_deploy_bundle(arena: slice<mut u8>, targets: List<DeployTarget>, out_directory: string) -> u64`; `web_cli deploy <config> <out_dir>`.

- [ ] **Step 1: Write the failing deploy verification**

Create `packages/web/deploy_verify.laras` asserting byte-exact output of `emit_dockerfile` (preserved), `emit_systemd_unit` (`[Unit]`, `Type=simple`, `ExecStart`, `Restart=on-failure`, `User`, `WorkingDirectory`, `WantedBy=multi-user.target`), and `emit_runit_service` (`run`, `log/run`, `finish`, `conf`, `down` rules per `void-docs` and `runsv(8)`), plus `DEPLOY_VERIFY: N/N`.

- [ ] **Step 2: Run it to verify it fails**

Run: `laras run packages/web/deploy_verify.laras`
Expected: FAIL because the emitters do not exist.

- [ ] **Step 3: Implement the emitters and `web_cli deploy`**

Implement both emitters in `deploy.laras` using exhaustive `match target.kind:`; write each target into a distinct subdirectory under `out_directory` with `run`/`log/run` executable bits set. Wire `web_cli deploy` through the generated driver (decision 1a). `chpst -u` and `svlogd -tt` only when `user` / `log_enabled` are set.

- [ ] **Step 4: Run positive and adverse checks**

Run: `laras run packages/web/deploy_verify.laras` → `DEPLOY_VERIFY: N/N`.
Run `web_cli deploy` on a `/tmp/opencode` config with all three `DeployKind` variants → expected files; `sh -n` on every generated `run` and `log/run` → exit 0.
Adverse: missing `service` or `exec_start`, `DockerScratch` without `port`, unknown `DeployKind` variant → compile error `42`/`40`.
Report honestly: *generated config verified, runtime not executed* unless systemd/runit actually runs on the host.

- [ ] **Step 5: Commit**

`git add packages/web/deploy.laras packages/web/deploy_verify.laras packages/web/web_cli.laras && git commit -m "feat(web): systemd and runit deploy generators"`

---

### Task 5: Extension phase C — pure build-time modules

**Files:**
- Modify: `packages/web/web_cli.laras`
- Create: `packages/web/build_module_codegen.laras`, `packages/web/build_module_verify.laras`

**Interfaces:**
- Consumes: `WebConfig.build_modules: List<BuildModule>`, Task 3 generated driver (decision 1a).
- Produces: `build_module_codegen.emit_apply_driver(arena: slice<mut u8>, out_path: string) -> u64`; build module functions are pure Laras functions returning a bounded `BuildArtifact` value consumed by `web_cli apply`.

- [ ] **Step 1: Write the failing build-module verification**

Create `packages/web/build_module_verify.laras` with a pure module that contributes one route entry and one `<head>` fragment, asserting generated artifact contents, idempotence across two `apply` runs, and rejection of conflicting contributions. Print `BUILD_MODULE_VERIFY: N/N`.

- [ ] **Step 2: Run it to verify it fails**

Run: `laras run packages/web/build_module_verify.laras`
Expected: FAIL because `build_module_codegen.laras` does not exist.

- [ ] **Step 3: Implement pure build-module execution**

Implement `emit_apply_driver` producing a generated `use: config` driver that calls `web_config()` and invokes each `BuildModule.symbol` through statically generated calls; no interpreter or new grammar; artifacts written only on explicit execution (D16) and byte-identical on repeat runs; conflicting route/head keys are rejected with a diagnostic.

- [ ] **Step 4: Run positive and adverse checks**

Run: `laras run packages/web/build_module_verify.laras` → `BUILD_MODULE_VERIFY: N/N`.
Run `apply` twice on a `/tmp/opencode` project → `diff` of generated artifacts is empty.
Adverse: build module performing file/network/process IO → compile error; conflicting route key → non-zero exit with diagnostic.
Run existing gates: `metaframework_verify.laras`, `metaframework_e2e_verify.laras`, `metaframework_prod_verify.laras`.

- [ ] **Step 5: Commit**

`git add packages/web/build_module_codegen.laras packages/web/build_module_verify.laras packages/web/web_cli.laras && git commit -m "feat(web): phase C pure build-time modules"`

---

### Task 6: WASM hydration ABI (`env.dom_*`, `hydrate` entry, capabilities)

**Files:**
- Modify: `compiler/backend/tac_wasm.laras`, `compiler/ir/laras_to_tac.laras`, `packages/web/dom_wasm.laras`, `packages/web/wasm_host.js`
- Create: `packages/web/hydration_wasm_verify.laras`

**Interfaces:**
- Consumes: `ui.island_open` attributes (`data-island-id`, `data-wasm`, `data-hydrate`, `data-signal-state`), `wasm_host.js` scheduling.
- Produces: source-side declarations for `env.dom_set_text`/`env.dom_set_attr`, a `hydrate` entry receiving initial state, explicit capability + bounded-memory declarations, and `wasm_host.js` wiring from `data-signal-state` into that entry.

- [ ] **Step 1: Write the failing hydration verification**

Create `packages/web/hydration_wasm_verify.laras` checking: a `dom_wasm.laras` module declares `env.dom_set_text` and `env.dom_set_attr`, exposes `hydrate`, parses `data-signal-state`, emits bounded-memory and capability declarations, and `wasm_host.js` applies the resulting DOM mutations; plus adverse cases (undeclared import, memory bound exceeded). Print `HYDRATION_WASM_VERIFY: N/N`.

- [ ] **Step 2: Run it to verify it fails**

Run: `laras run packages/web/hydration_wasm_verify.laras`
Expected: FAIL because backend WASM emits only `env.print_*` and `main()`.

- [ ] **Step 3: Implement the compiler ABI and host wiring**

Extend `tac_wasm.laras` and IR lowering for explicit `env.dom_*` imports, `hydrate` entry, capability and bounded-memory metadata; reject unsupported WASM operations before publication with source span and target diagnostic. Update `dom_wasm.laras` to use `dom_set_text`/`dom_set_attr` and `wasm_host.js` to pass `data-signal-state` into `hydrate`.

- [ ] **Step 4: Run positive and adverse checks**

Run: `laras run packages/web/hydration_wasm_verify.laras` → `HYDRATION_WASM_VERIFY: N/N`.
Build with `laras build packages/web/dom_wasm.laras /tmp/opencode/dom_wasm.wasm --target wasm` and load through `wasm_host.js`; label browser emulation if executed in Node.js.
Adverse: undeclared `env.dom_*` import → target diagnostic with span; out-of-bounds memory → `RangeError` or compile-time rejection per declared bound.
Run existing gates: `packages/web/web_stack_verify.laras`, `metaframework_e2e_verify.laras`, `metaframework_parity_verify.laras`, `laras run tools/spec_check/laras_check.laras -- --check`, `git diff --check`.

- [ ] **Step 5: Commit**

`git add compiler/backend/tac_wasm.laras compiler/ir/laras_to_tac.laras packages/web/dom_wasm.laras packages/web/wasm_host.js packages/web/hydration_wasm_verify.laras && git commit -m "feat(wasm): explicit DOM imports and hydrate entry for islands"`

---

## Execution Notes

- Verify each task independently on Linux x64; record revision, command, expected vs observed, and evidence location outside the source tree.
- Confirm no compiler regression for Windows x64 after Tasks 1 and 6; do not claim Windows execution of the new CLI (decision 5a).
- Platform-specific deploy adapters, documentation and user examples remain out of scope.
