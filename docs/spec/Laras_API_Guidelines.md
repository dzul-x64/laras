# Laras API and Documentation Guidelines

Adopted from Rustdoc principles while preserving Laras idioms (`#` implementation comment, `##` declaration doc, `#!` module doc).

- **Baseline**: `97075b16ceb9bb3f6219a2873047ca15ba626c76`
- **Status**: `proposed` (compiler treats `#`, `##`, `#!` as ordinary ignored comments at `97075b1`; `laras doc` extractor is design-specified here).

---

## 1. Comment & Doc Forms

| Form | Meaning | Placement & Rules |
|---|---|---|
| `# text` | Implementation comment | Explains *why* a non-obvious choice exists (e.g., UTF-8 continuation bytes, rollback order). Never narrates code. |
| `## text` | Declaration doc | Attaches to the immediately following `fn`, `struct`, `enum`, or `const`. Blank line before a declaration orphans it (warning). |
| `#! text` | Module doc | Must appear at the start of the module (after optional `#!` shebang on line 1). |

- Use English by default for public API docs.
- Inside fenced code blocks (` ```laras `), leading `#` characters are literal code, not stripped as outer comment markers.
- Attributes (when supported) sit between `##` doc comments and the declaration they modify.

---

## 2. Writing Structure & Sections

Begin with **one concise sentence** stating observable behavior. Include only relevant sections:

- `# Examples` — public API usage from a consumer's point of view.
- `# Errors` — recoverable `Result::Err` conditions and empty/invalid input handling.
- `# Traps` — abnormal termination conditions (e.g., integer overflow, division by zero, OOM `exit(137)`).
- `# Safety` — caller obligations for `unsafe` or FFI boundaries.
- `# Complexity` and `# Allocation` — time/space bounds and conditions for any amortized claim (e.g., doubling growth).
- `# Ownership` — borrowed lifetime constraints (e.g., `SourceBuffer` must outlive `Token` spans).
- `# Effects` — external I/O, filesystem, network, or process state touched.
- `# Portability` — target differences (Windows x64 vs Linux x64).
- `# Contracts` — `requires` / `ensures` text and proof status (kept distinct from example execution).
- `# Stability` — frozen, proposed, or experimental.
- `# See also` — links in scope using `[Name]` or `[module::Name]`.

### Link Rules & Diagnostics
- `[Name]` resolves within the current module scope; `[types::Span]` resolves across imported modules.
- Broken links, public docs linking to private items, and stale examples emit diagnostics under `laras doc --check`.

---

## 3. Naming Convention

| Category | Convention | Example from `reference/` |
|---|---|---|
| Modules | `snake_case` | `types`, `command`, `retail_order` |
| Types / Enums / Variants | `PascalCase` | `SourceBuffer`, `DiagCode::NarrowingOverflow` |
| Functions / Methods | `snake_case` | `load_source`, `lower_guarded_div` |
| Predicates | `is_<adj>` / `has_<noun>` | `is_digit`, `is_unsaved` |
| Borrowed lookup | `get` / `lookup_<x>` | `lookup_symbol` |
| Owning conversion | `from_<src>` / `into_<dst>` | `String::from_utf8`, `into_bytes` |
| Fallible conversion | `try_from` / `parse_<x>` returning `Result` | `parse_args`, `parse_target` |
| Mutators | verb phrase on `&mut` | `push_sample`, `recover_to_newline` |
| Constants | `UPPER_SNAKE_CASE` | `LSP_BODY_CAPACITY` |
| Failure values | descriptive `PascalCase` enum variant | `DimensionMismatch`, `AliasOutput` |

Avoid duplicate alias APIs expressing the same intent.

### Allowed Acronyms, Units & Hint Candidates (A09)

Single operational reference shared by `compiler/driver/policy_check.laras` and `tools/lsp/lsp_alloc.laras`:
- **Allowed acronyms:** `id`, `url`, `uri`, `api`, `http`, `json`, `html`, `css`, `svg`, `utf8`, `wasm`, `lsp`, `pace`, `gpmdi`.
- **Allowed units (in unit context):** `px`, `rem`, `em`, `ms`, `us`, `ns`, `kb`, `mb`. Trailing CSS unit `*_rem` (e.g. `padding_rem`, `font_size_rem`) is allowed; bare `rem` or `rem_*` is flagged as truncated `remaining`.
- **Abbreviation hint candidates (`NAME_ABBR`):** `ctx`, `idx`, `len`, `val`, `tmp`, `res`, `cfg`, `mgr`, `ver`, `cur`, `err`, `num`, `str`, `buf`, `req`, `resp`, `no`, `eo`, `ps`, `pe`, and non-CSS `rem`.
- **External boundaries:** preserve JSON keys, ABI symbols, protocol labels, and generated interoperability names verbatim; do not rename strings, comments, or external symbols by regex.

---

## 4. Reference Examples Across All Five Required Categories

1. **Module**: [types.laras](../../reference/compiler/types.laras) (`#!` module doc + `line_col`).
2. **Generic collection**: `List<T>` / `SyntaxStore` in [parser.laras](../../reference/compiler/parser.laras) (linear arena growth, explicit ownership, empty input returns empty `SyntaxStore`).
3. **Fallible filesystem operation**: `load_source` in [command.laras](../../reference/compiler/command.laras) (distinguishes `MissingInput`, directory path, `InputTooLarge`, invalid UTF-8).
4. **Unsafe / OS boundary**: `emit_checked_add` in [backend.laras](../../reference/compiler/backend.laras) and `laras_host.c` FFI shim (`l_host_op` contract documented in [Laras_Compiler_Architecture.md](Laras_Compiler_Architecture.md)).
5. **Pure function with postcondition / example**: `larger` in [larger.laras](../../reference/examples/larger.laras) (example `larger(12, 42)` returns `42`, zero heap allocation; verified by execution, separate from formal proof).

---

## 5. `laras doc` Tool Specification (`proposed`)

- **`laras doc`** — generates offline searchable HTML using the **same semantic model** as CLI, REPL, LSP, and Zed.
- **`laras doc --open`** — opens the generated index after success.
- **`laras doc --check`** — validates doc links, signatures, and doc examples without modifying published output.

### Example Execution Modes
| Mode | Meaning |
|---|---|
| Default (run) | Executes example in a disposable temp directory with explicit timeout and cleanup. |
| `compile-only` | Checks and compiles without executing. |
| `compile-fail` | Requires the **expected diagnostic category and source span** plus a legal positive neighbor. Timeouts, stale binaries, or unsupported grammar never count as passing. |
| `ignore` | Explicitly skipped with recorded reason. |

### Trust & Safety
- Examples from third-party dependencies are **untrusted** and **never executed by default**.
- Never execute doc examples as a side effect of LSP hover, completion, or formatting.
- Proof status labels (`Verified`, `Unverified`, `Unknown`, `Uncheckable`, `Counterexample`) are displayed separately from example execution labels (`Checked`, `Executed`). Editing any dependency invalidates cached status.

### Caching & Incremental Output
- Cache key: `(effective source hash, semantic dependency hashes, doc options, target)`.
- Compare output bytes before writing so no-change runs perform **zero** file writes.
- One-symbol-change plan: regenerate only the affected item page and search index entry without touching unrelated modules.
