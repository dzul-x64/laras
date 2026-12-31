# Web Frontend Grammar & Design (Declarative HTML/CSS)

> **Status:** Design decision recorded (`2026-12-31`). **Illustrative / not yet implemented** in the compiler or stdlib. Per `AGENTS.md`, adding named arguments to the compiler requires explicit owner approval and a tracked consumer.

## 1. Frozen Design Choices

| Decision | Choice | Notes |
|---|---|---|
| **Component / Markup Style** | **Option B — Declarative Flutter-style (named arguments)** | e.g., `ui.Container(class_name: ..., padding: ..., child: ...)` |
| **Escape Hatches** | **Allowed explicitly:** `html.raw_html(...)`, `css.raw(...)` | Easy to grep/audit; `raw_html` bypasses XSS auto-escaping and must never receive untrusted user input directly. |
| **Package Location** | **Option 3 — `packages/web/` (outside `library/std/`)** | One-way modules: `schema` (shared), `ui` + `css` (`→ schema`), `server` (`→ schema`). Keeps `library/std/` lean and avoids duplicating contracts. |
| **Runtime Target** | **WASM + thin JS DOM bridge** (no JSX, no full JS/TS transpiler) | Aligned with existing WASM contract (`explicit imports`, `bounded memory`, `explicit permissions`). |
| **HTML & CSS Standards** | **HTML Living Standard** + **Modern CSS (Level 3/4/5)** | Flexbox, Grid, Custom Properties (`--var`), container queries, `:has()`. |

## 2. Compiler Prerequisite

Option B relies on **named arguments** at call sites (which `Laras_Philosophy.md` already recommends for ambiguous arguments: `When ambiguous argument, require named`). Until the frontend/parser supports named arguments, prototypes can use struct config objects or positional arguments.

## 3. Declarative HTML Structure (Illustrative)

Three distinct node categories enforced by types:
- **Container nodes** (`Container`, `Column`, `Row`, `Section`, `Button`, `Form`, ...): accept children.
- **Void nodes** (`Image`, `Input`, `Meta`, `Link`, `Divider`): cannot accept children.
- **Text & Fragment nodes:**
  - `ui.Text(content: "Value: \(count)")` — **auto-escaped** against HTML/XSS injection.
  - `html.raw_html(markup)` — explicit escape hatch, unescaped.

```laras
use:
    web: ui, css

fn counter_card(count: u64) -> Node:
    return ui.Container(
        class_name: "card",
        padding: css.rem(1),
        child: ui.Column(
            gap: css.rem(1),
            children: [
                ui.Heading(level: 1, text: "Counter"),
                ui.Text(content: "Value: \(count)"),
                ui.Button(
                    label: "Increment",
                    on_click: ACTION_INC,
                ),
            ],
        ),
    )
```

## 4. Declarative CSS Structure (Illustrative)

Explicit units and typed values (no silent stringly-typed units):
- **Length:** `px`, `rem`, `em`, `pct`, `vw`, `vh`, `fr`.
- **Color:** `hex`, `rgb`, `rgba`, `css.var(...)`.
- **Layout & State:** `Display`, `Align`, `Justify`, `Cursor`, `hover`, `focus`, `media`, `root` tokens, `keyframes`.
- **Escape hatch:** `css.raw("backdrop-filter: blur(12px);")`.

```laras
fn app_styles() -> StyleSheet:
    return css.sheet([
        css.root([
            css.define("bg", css.hex(0x0f172a)),
            css.define("fg", css.hex(0xe2e8f0)),
            css.define("accent", css.hex(0x6366f1)),
        ]),
        css.rule(".card", [
            css.display(Display.Grid),
            css.gap(css.rem(1)),
            css.padding(css.rem(1)),
            css.background(css.var("bg")),
            css.color(css.var("fg")),
            css.border_radius(css.px(12)),
            css.raw("backdrop-filter: blur(12px);"),
        ]),
    ])
```

## 5. Related References

- [Web Framework Reference Sources (SolidJS & ElysiaJS)](WEB_FRAMEWORK_REFERENCES.md)
- [Laras Philosophy](../spec/Laras_Philosophy.md)
- [L5 App & UX Layer](../layers/L5_APP_UX.md)
