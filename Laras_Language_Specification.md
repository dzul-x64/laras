# Laras Language Specification

- **Baseline commit**: `97075b16ceb9bb3f6219a2873047ca15ba626c76` (`laras-independent`)
- **Status legend**: `frozen` (binding from `baseline/authority/`), `proposed` (derived from `reference/` callers, not yet standardized), `deferred` (explicitly out of minimum scope).
- **Evidence legend**: `uncompiled`, `checked`, `executed`, `formally verified` (each scoped to its exact target and tool).

---

## 1. Lexical Structure (`frozen` + `proposed`)

- **Encoding** (`frozen`): Source files are valid UTF-8. Invalid UTF-8 fails before parsing with an explicit diagnostic (`InvalidEscape` / input decode error).
- **Indentation** (`frozen`): Significant whitespace uses spaces (4-space convention). Tabs as indentation are forbidden. Blank lines and comment-only lines do not emit `INDENT`/`DEDENT`.
- **Comments** (`frozen` `#`; `proposed` `##`, `#!`):
  - `# ...` — ordinary implementation comment (ignored by parser).
  - `## ...` — doc comment attached to the immediately following declaration.
  - `#! ...` — module-level doc comment at the top of a module.
- **Strings and escapes** (`frozen` subset in `G2`): Double-quoted literals supporting `\n`, `\r`, `\t`, `\\`, `\"`, `\'`, `\0`. Invalid escapes and unterminated strings report the exact byte offset span (see [lexer.laras](file:///C:/Users/SDN%2009%20Tegineneng/Documents/Projects/laras-independent/reference/compiler/lexer.laras)).
- **Keywords** (`frozen` core; `proposed` `struct`/`enum`/`defer`): `fn`, `pub`, `mut`, `const`, `if`, `else`, `while`, `return`, `import`, `match`, `requires`, `ensures`, `and`, `or`, `not`, `as`. Proposed additions: `struct`, `enum`, `defer`.
- **Currently supported in `G2` (`97075b1`)**: UTF-8 source, 4-space indentation, `#` comments (compiled as ignored comments; doc extraction not yet implemented), integer/string literals, all core keywords except `defer`.

---

## 2. Grammar & Precedence (`frozen` core + `proposed` extensions)

Binary operator precedence from lowest to highest (`left`-associative unless noted):

| Level | Operators | Category |
|---|---|---|
| 1 | `or` | Short-circuit logical OR |
| 2 | `and` | Short-circuit logical AND |
| 3 | `==`, `!=` | Equality |
| 4 | `<`, `<=`, `>`, `>=` | Relational |
| 5 | `+`, `-` | Additive |
| 6 | `*`, `/`, `%` | Multiplicative |
| 7 | `|`, `&`, `^`, `<<`, `>>` | Bitwise (`G2` supports these with explicit grouping) |
| 8 | `as <Type>` | Explicit cast / widening |
| 9 | postfix `(...)`, `[...]`, `.field`, `?` (`proposed`) | Call, index, field, error propagation |

- **Short-circuit rule** (`frozen`): For `lhs and rhs` and `lhs or rhs`, `rhs` is name-resolved and type-checked normally, but **must not execute at runtime** when `lhs` determines the result (e.g., `false and (1 / 0)` must not trap).
- **Bindings** (`frozen`):
  - Immutable inferred: `name := expr`
  - Immutable typed: `name: T := expr` (`G2` supports `u8` and `u64` at `97075b1`)
  - Mutable: `mut name: T := expr` (or `mut name := expr`)
  - Assignment: `target = expr` (requires `mut` target)

---

## 3. Types, Narrowing, and Conversion Table (`frozen` rule; **gap at `97075b1`**)

All assignments, bindings, arguments, return values, struct field writes, container inserts, and closure captures must pass through a single semantic routine (`assign` in [semantics.laras](file:///C:/Users/SDN%2009%20Tegineneng/Documents/Projects/laras-independent/reference/compiler/semantics.laras)).

| Source Type / Fact | Target Type | Mode | Result |
|---|---|---|---|
| `u64` with `ConstInt(n)`, `0 <= n <= 255` | `u8` | Implicit | Allowed (`u8`) |
| `u64` with `ConstInt(n)`, `n < 0` or `n > 255` | `u8` | Implicit | **Reject** (`NarrowingOverflow`) |
| `u64` with `ValueFact::Unknown` (runtime value) | `u8` | Implicit | **Reject** (`UnknownDynamicRange`) |
| `u64` (any) | `u8` | Explicit `Checked` | Runtime bounds guard; traps or returns `Err` on overflow |
| `u8` | `u64` | Implicit or `as u64` | Always allowed (lossless widening) |
| Any variable name | Any target | Any | **Never** inferred safe from spelling |

> [!NOTE]
> **Fixed in current local `G3` (post-`97075b1`)**: Immutable constant-fact tracking (`cv_sts`/`cv_lns`/`cv_vals`) was wired into `compiler/e2/selfhost/main.laras`. [named_narrowing.laras](file:///C:/Users/SDN%2009%20Tegineneng/Documents/Projects/laras-independent/reference/examples/named_narrowing.laras) (`count := 256; mut limit: u8 := count`) is now rejected on both Windows x64 and Linux x64 with `E2_ERR 40 5:5` (`rc=1`), while [named_narrowing_valid.laras](file:///C:/Users/SDN%2009%20Tegineneng/Documents/Projects/laras-independent/reference/examples/named_narrowing_valid.laras) (`255`) passes (`rc=0`).

### Arithmetic, Division, and Traps (`frozen`)
- Checked integer arithmetic traps deterministically on overflow or zero divisor (`rc=136` in `G2` for `/` and `%`).
- Exact division semantics: integer `/` truncates toward zero for signed types and performs Euclidean quotient for unsigned types; divisor `0` always traps.
- Wrapping and saturating operations must use explicit library functions, never silent operator overloading.

---

## 4. Modules, Visibility, and Scoping (`frozen` core + `proposed` extensions)

- `import <mod>` resolves relative to the importing file's directory (never process `cwd`).
- Duplicate module roots with the same name must emit `DuplicateModule` (`proposed` enforcement in [resolver.laras](file:///C:/Users/SDN%2009%20Tegineneng/Documents/Projects/laras-independent/reference/compiler/resolver.laras)).
- Only `pub` declarations are visible across module boundaries. Accessing a private symbol emits `PrivateSymbol`.
- Cyclic imports emit `CyclicImport` and must release the `Visiting` marker on every exit path.
- `G2` at `97075b1`: supports relative `import <mod>` (including spaced directories from unrelated `cwd`).

---

## 5. Aggregate Types, Ownership, and Error Propagation (`proposed`)

- **Structs and Newtypes**: `struct OrderId(pub u64)` creates a distinct type preventing accidental mixing with `SkuId` (see [retail_order.laras](file:///C:/Users/SDN%2009%20Tegineneng/Documents/Projects/laras-independent/reference/consumers/retail_order.laras)).
- **Payload Enums & Exhaustive `match`**: All enum variants must be matched exhaustively (or handled explicitly with `_`).
- **Ownership & Borrowing**: Values have a single owner; borrows (`&T`, `&mut T`) cannot outlive their owner. No mandatory garbage collector.
- **Deterministic Cleanup**: Scoped cleanup (`defer`) executes on every scope exit (normal return or `?` early return).
- **`Option<T>` and `Result<T, E>`**: Errors are explicit return values. Postfix `?` propagates `Err` without hidden error conversion.
- **Currently supported in `G2` (`97075b1`)**: flat structs, `List<T>`, `Set<T>`, `Map<K, V>` (monomorphized with doubling/rehash and `free()`), `match` on `Result`-like host calls. Full user-defined payload enums, `&T`/`&mut T` borrow checking, `defer`, and `?` are **proposed** target syntax.

---

## 6. Contracts (`frozen` surface `requires` / `ensures`)

- Functions may declare `requires <expr>` and `ensures <expr>`.
- Verification outcomes are strictly separated: `Verified`, `Counterexample(witness)`, `Unknown(reason)`, `Uncheckable(reason)`.
- An unknown, unsupported, failed, or mismatched-IR certificate may **never** be reported as `Verified`.
- Execution of an example or test is never equivalent to formal proof.

---

## 7. Feature Evaluation Matrix (`SLICES.md` 7 families)

| Family | Decision | Rationale & Impact |
|---|---|---|
| 1. Distinct/opaque/phantom/nonzero types, typestate, const generics, refinements, record update, nested patterns, `never` | **Reuse** newtypes (`struct Id(u64)`) & `never`; **defer** phantom/typestate/const generics/refinements | Distinct IDs already solve real bugs in [retail_order.laras](file:///C:/Users/SDN%2009%20Tegineneng/Documents/Projects/laras-independent/reference/consumers/retail_order.laras); dependent refinements explode compiler complexity. |
| 2. Named/default args, destructuring, lazy `Option` fallback, optional access, literal formats, field shorthand, spread | **Proposed** field shorthand & destructuring; **defer** default args & collection spread; **reject** duplicate ternary syntax | Keeps one canonical expression surface (`if`/`else` expression or `match`, never `?:`). |
| 3. Borrowing, arenas, custom allocators, resource scopes, pinning, layout, unsafe, escape analysis | **Frozen** no mandatory GC & deterministic cleanup; **proposed** `&T`/`&mut T`, `defer`, scoped arenas | Required by compiler AST storage (`SyntaxStore`) and embedded zero-heap loop ([embedded_loop.laras](file:///C:/Users/SDN%2009%20Tegineneng/Documents/Projects/laras-independent/reference/consumers/embedded_loop.laras)). |
| 4. Functions, captures, lazy iteration, `map`/`filter`/`fold`, `flat_map`, `zip`, partition, grouping, fusion | **Reuse** `core` iterators & closures (`p15` already executes `.filter().map().sum()`); **defer** automatic fusion | Library-first design avoids grammar bloat. |
| 5. Native contracts, effect tracking, bounds, overflow, termination, counterexamples, proof-carrying artifacts | **Frozen** `requires`/`ensures` & explicit proof status; **proposed** certificate digest binding ([contracts.laras](file:///C:/Users/SDN%2009%20Tegineneng/Documents/Projects/laras-independent/reference/compiler/contracts.laras)) | No general decidability claim; `Unknown`/`Uncheckable` remain first-class. |
| 6. Structured tasks, async, channels, cancellation, deadlines, atomics, backpressure, tx scopes | **Library-first** (`std`/packages); **defer** language-level `async`/`await` until Stage 12 | Cancellation token works today via explicit request state ([http_server.laras](file:///C:/Users/SDN%2009%20Tegineneng/Documents/Projects/laras-independent/reference/consumers/http_server.laras)). |
| 7. Typed comptime, reflection, derivation, target conditions, attributes, embedded resources | **Proposed** minimal target attrs (`#[cfg(...)]`); **defer** reflection/comptime/macros | Avoids arbitrary textual rewriting and undeclared I/O. |

---

## 8. Derived Library Boundaries (`core`, `alloc`, `std`)

- **`core`** (allocation-free, freestanding safe): primitive ops, borrowed `str`/`slice<T>`, Unicode scalar conversion (`line_col`), equality, ordering, hash, `Option`, `Result`, checked/wrapping/saturating arithmetic, formatting into caller buffers.
- **`alloc`** (explicit heap, deterministic `free()`): `String`, `List<T>`, `Set<T>`, `Map<K, V>`, scoped arenas (`SyntaxStore`). OOM traps deterministically (`exit(137)` in `G2`).
- **`std`** (OS boundary): `Path`, process args, stdio, filesystem (`stat`, `read_all_limited`, `file_identity`, `same_file_or_alias`, `atomic_rename`), environment, clock, sockets. Domain code returns typed `Result`; only presentation prints diagnostics.
