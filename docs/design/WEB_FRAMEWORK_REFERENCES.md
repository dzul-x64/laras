# Web Framework Reference Sources (SolidJS & ElysiaJS)

> Status: **Research & design traceability only** — does not imply compiler or stdlib support. Per `AGENTS.md`, any new language syntax/feature requires owner approval and a concrete consumer or reproduced problem.

## Persistent Shallow Clones (`.refs/`, gitignored)

| Project | Repository | Path | Commit SHA | Commit Date | License |
|---|---|---|---|---|---|
| **SolidJS** | `https://github.com/solidjs/solid.git` | `.refs/solid/` | `5b21d70ac102803cd39869d1815297e01df341fc` | `2026-12-30` | MIT |
| **ElysiaJS** | `https://github.com/elysiajs/elysia.git` | `.refs/elysia/` | `80f63b9ec0d32f5ba85b2ec15c840347073e2dcd` | `2026-12-20` | MIT |

## Key Packages / Modules to Study

### Frontend — SolidJS (`.refs/solid/packages/`)
- `signals/` — core fine-grained reactive graph (`createSignal`, `createMemo`, effects) without a Virtual DOM.
- `solid/` — high-level primitives and ownership/cleanup scopes (aligns well with Laras H9 deterministic cleanup).
- `compiler/` & `babel-plugin/` — compile-time extraction of reactive expressions into direct template updates.
- `web/` — DOM rendering, template cloning, hydration, and event delegation.
- `html/` & `h/` & `universal/` — non-JSX alternatives (`html` tagged templates, hyperscript builder, renderer-agnostic host interface).

### Backend — ElysiaJS (`.refs/elysia/src/`)
- `index.ts`, `compose.ts`, `dynamic-handle.ts` — chainable modular plugin composition and route compilation.
- `schema.ts`, `type-system/`, `replace-schema.ts` — runtime validation coupled with static type inference (TypeBox pattern).
- `context.ts`, `cookies.ts`, `form-data.ts`, `parse-query.ts`, `ws/` — HTTP request/response lifecycle.
- `error.ts`, `trace.ts`, `manifest.ts` — structured error handling and observability.

## Alignment with Existing Laras Contracts

From [AGENTS.md](../../AGENTS.md), [Laras_Philosophy.md](../spec/Laras_Philosophy.md), and [Laras_Roadmap.md](../spec/Laras_Roadmap.md):

1. **No framework/DB gate on CVN:** `start CVN` explicitly must not require a web framework.
2. **One frontend & validated typed IR:** `frontend` requires shared semantics and validated typed IR for Native, C, and **WASM** (`explicit imports`, `memory layout`, `bounded memory`, `explicit permissions`).
3. **No mandatory foreign runtime:** native builds stay independent of Node/Bun/C.
4. **No dedicated HTML/CSS/JSX/TS markup contract yet:** the roadmap covers **D22 Reactive** (state store/event dispatch, currently in [examples/l5_app_ux/reactive](../../examples/l5_app_ux/reactive)) and **WASM** for isolated browser hosts — there is **no** frozen contract for HTML/CSS templating, JSX, JS transpilation, or TS translation.
5. **Recommended frontend path (aligned with Laras philosophy):**
   - Prefer **Laras → WASM + minimal JS host bridge** (or **Laras → typed builder API emitting HTML/CSS strings + tiny static JS/WASM runtime**), rather than building a full JS/TS transpiler.
   - Avoid translating/maintaining TypeScript as an intermediate language unless a concrete external consumer requires it: Laras itself already has static types.
