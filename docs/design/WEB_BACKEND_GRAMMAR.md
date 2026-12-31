# Web Backend Grammar & Design (Declarative HTTP/API)

> **Status:** Design decision recorded (`2026-12-31`). **Illustrative / not yet implemented** in the compiler or stdlib. Per `AGENTS.md`, adding named arguments to the compiler requires explicit owner approval and a tracked consumer.

## 1. Frozen Design Choices

| Decision | Choice | Notes |
|---|---|---|
| **Routing Style** | **Option B — Declarative (named arguments)** | Consistent with [Frontend Option B](WEB_FRONTEND_GRAMMAR.md). |
| **Auto-OpenAPI** | **Enabled** | Route metadata & schemas automatically generate OpenAPI 3.1 `openapi.json`, wired directly to the vendored local **Scalar** viewer (`docs/reference/api/`). |
| **Validation & Errors** | **Typed schemas + `Result<Response, ApiError>`** | No untyped `any`, no hidden exceptions; deterministic H9 cleanup on exit/error. |
| **Resource Limits** | **Explicit bounds** | `max_body_bytes`, `timeout_ms`, `max_connections` declared explicitly on `App`/routes. |
| **Client-Server Contract** | **Shared Laras `struct`s** | Frontend (WASM) and backend share the same contract types; external clients consume generated `openapi.json`. |
| **Package Layout** | **Option 3 — `packages/web/` with strict one-way modules** | `schema` (shared contract core), `ui` + `css` (frontend/WASM → `schema`), `server` (backend + OpenAPI → `schema`). `ui` and `server` do not depend on each other. |

## 2. Declarative Server Structure (Illustrative)

```laras
use:
    web: server, schema

struct SaleRequest:
    sku: string
    qty: u64
    request_id: string

struct SaleResponse:
    status: string
    remaining_stock: u64

fn create_sale(ctx: Context, req: SaleRequest) -> Result<Response, ApiError>:
    if req.qty == 0:
        return err(ApiError.BadRequest("qty must be >= 1"))
    return ok(Response.json(200, SaleResponse(status: "committed", remaining_stock: 1)))

fn build_app() -> App:
    return server.App(
        host: "127.0.0.1",
        port: 8080,
        max_body_bytes: 1048576,
        routes: [
            server.Route(method: Method.Get, path: "/health", handler: health_handler),
            server.Route(
                method: Method.Post,
                path: "/sales",
                body: SaleRequest,
                response: SaleResponse,
                handler: create_sale,
            ),
        ],
    )
```

## 3. Related References

- [Web Frontend Grammar](WEB_FRONTEND_GRAMMAR.md)
- [Web Framework Reference Sources (SolidJS & ElysiaJS)](WEB_FRAMEWORK_REFERENCES.md)
- [Local Scalar API Reference](../reference/api/index.html)
