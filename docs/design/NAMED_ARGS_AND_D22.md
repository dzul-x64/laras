# Named Arguments & D22 Reactive Programming Contract

> **Status:** Design contract aligned with [Laras_Philosophy.md](../spec/Laras_Philosophy.md) (`2026-12-31`). Named arguments (`fn(param: expr)`) are **already supported** in `compiler/ir/laras_to_tac.laras:859-915` (positional first, named after, rejects unknown/duplicate names). The D22 runtime subset (`source`, `derived`, equal-value stop-propagation, cycle rejection, batch depth, `eval_count`) is implemented in `packages/web/signals.laras`. Static compiler enforcement of D22 reactive syntax and IDE cost hints remain future work.

## 1. Named Arguments (Aligned with `Laras_Philosophy.md` line 12)

Philosophy rule: **`When ambiguous argument, require named.`**

| Rule | Alignment |
|---|---|
| **Canonical spelling (`fn(name: expr)`)** | Single canonical spelling (H13); reuses `:` from parameter and `struct` syntax. |
| **Positional first, named after** | Positional arguments may appear only before the first named argument; once a named argument appears, all following arguments must be named. |
| **No duplicates / unknown / missing required** | Rejected at compile time with truthful diagnostics (span + valid parameter list). |
| **Left-to-right evaluation** | Arguments evaluate in call-site source order for deterministic side effects and H9 cleanup, regardless of declaration order. |
| **Pure defaults only (future)** | Optional default values may only be pure/constant expressions so hidden allocation/I/O cannot sneak into call sites. |
| **Ambiguity enforcement** | Ambiguous adjacent arguments of the same type (e.g., flags/counts) should prefer named syntax. |

## 2. D22 · Reactive Programming (Aligned with `Laras_Philosophy.md` lines 1005 & 1037)

Philosophy rules:
- `When reactive binding, require explicit boundary and require binding contract and lifetime bounded by source and reject unsafe borrow. When ordinary parameter, require snapshot. When derived value, require read only.`
- `D22 explicit sync intent`, `infer dependencies`, `infer update order`, `derived readonly`, `pure derived`, `reject instant cycle`, `ownership controls lifetime release`, `static direct`, `runtime tracking only if needed`, `batch updates`, `stop propagation`, `ordinary -> not reactive cost`.

| Contract Element | Required Behavior |
|---|---|
| **Explicit boundary** | Reactivity only exists inside explicit reactive scopes/APIs; ordinary code pays **zero** tracking overhead. |
| **Mutable source** | Assignment allowed only on explicit reactive sources; ordinary parameters receive a **snapshot**. |
| **Derived value** | Pure, **read-only**, dependencies and update order inferred automatically; stops propagation when value is equal and comparison is cheap/safe. |
| **Effect boundary** | Runs initially and after observed changes; no implicit repeated I/O; H9 deterministic cleanup runs before re-run or scope exit. |
| **Cycle rejection** | Instant cycles (`a -> b -> a`) are rejected statically (or via `reactive.add_edge_checked(...)` for dynamic graphs). Feedback requires explicit step/delay. |
| **Execution strategy** | Prefer **static direct** dispatch first; runtime tracking and batching only when needed. Internal algorithms may reference `.refs/solid/packages/signals/`. |
| **IDE visibility** | LSP/editor surfaces inferred dependencies, strategy (static vs runtime), tracking allocation, and evaluation cost. |

## 3. Related Documents

- [Web Frontend Grammar](WEB_FRONTEND_GRAMMAR.md)
- [Web Backend Grammar](WEB_BACKEND_GRAMMAR.md)
- [Web Framework Reference Sources (SolidJS & ElysiaJS)](WEB_FRAMEWORK_REFERENCES.md)
- [Reactive Runtime (`packages/web/signals.laras`)](../../packages/web/signals.laras)
- [Reactive Dependency Guard (`library/std/reactive.laras`)](../../library/std/reactive.laras)
