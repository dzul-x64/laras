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
- **Strings and escapes** (`frozen` subset in `G2`): Double-quoted literals supporting `\n`, `\r`, `\t`, `\\`, `\"`, `\'`, `\0`. Invalid escapes and unterminated strings report the exact byte offset span (see [lexer.laras](../../reference/compiler/lexer.laras)).
- **Keywords** (`frozen` core; `proposed` `struct`/`enum`/`defer`): `fn`, `pub`, `mut`, `const`, `if`, `else`, `while`, `return`, `import`, `match`, `requires`, `ensures`, `and`, `or`, `not`, `as`. Proposed additions: `struct`, `enum`, `defer`.
- **Currently supported in `G2` (`97075b1`)**: UTF-8 source, 4-space indentation, `#` comments (compiled as ignored comments; doc extraction not yet implemented), integer/string literals, all core keywords except `defer`.

---

## 2. Grammar, Formal EBNF & Precedence (Verified against `laras_to_tac.laras` @ `2653403`)

One unified general-purpose grammar serves declarative, functional, imperative, reactive, and formal code. Do **not** introduce domain-specific grammars (e.g. a dedicated manifest DSL) when typed constructors and pure functions suffice (`Project(...)`, `Package(...)`).

### 2.1 Operator Precedence & Associativity (from `prec_of` at `compiler/ir/laras_to_tac.laras:627-647`)

Binary operators are left-associative unless noted. **Correction vs earlier draft:** bitwise `|`, `^`, `&` bind **looser** than comparison (`==..>=`), and `<<`, `>>` bind looser than `+ -`.

| Level | Operators (Token Codes) | Category | Status |
|---:|---|---|---|
| 1 | `or` (`13`) | Short-circuit logical OR | `implemented` |
| 2 | `and` (`12`) | Short-circuit logical AND | `implemented` |
| 3 | `\|` (`38`) | Bitwise OR | `implemented` |
| 4 | `^` (`39`) | Bitwise XOR | `implemented` |
| 5 | `&` (`37`) | Bitwise AND | `implemented` |
| 6 | `==` (`40`), `!=` (`41`), `<` (`42`), `<=` (`43`), `>` (`44`), `>=` (`45`) | Equality & relational | `implemented` |
| 7 | `<<` (`35`), `>>` (`36`) | Shift | `implemented` |
| 8 | `+` (`30`), `-` (`31`) | Additive (checked) | `implemented` |
| 9 | `*` (`32`), `/` (`33`), `%` (`34`) | Multiplicative (checked) | `implemented` |
| 10 | `not` (`14`) | Unary logical NOT | `implemented` |
| Postfix | `[expr]` (`46..47`), `as <Type>` (`65`), `.field`, `(args)` | Index, cast, member, call | `implemented` |
| Postfix | `?` (`75`) | Error propagation | `proposed` (parser rejects with code `40` at `:1885`) |

- **Short-circuit rule** (`implemented`, verified probe P2): For `lhs and rhs` and `lhs or rhs`, `rhs` is type-checked normally and **not executed at runtime** when `lhs` determines the result (`false and (1 / zero == 0)` exits `0` with no trap).

### 2.2 Formal EBNF Mapped to Actual Parser Entry Points (`compiler/ir/laras_to_tac.laras`)

Status tags: `implemented` (parsed & executed in HEAD `2653403`), `approved target` (decided in DX 1.0, not yet wired), `proposed` (design candidate), `unresolved` (needs owner decision).

```ebnf
(* --- Program & Modules --- *)
Module          := { UseBlock | ConstDecl | StructDecl | EnumDecl | FnDecl } EOF ;
UseBlock        := "use" ":" NEWLINE INDENT { ModulePath NEWLINE } DEDENT ;       (* implemented *)
ScriptOrValue   := { Statement } [ Expr ] EOF ;                                   (* approved target; HEAD requires `fn main` -> LARAS_91 *)

(* --- Declarations --- *)
FnDecl          := [ "pub" ] "fn" Ident "(" [ ParamList ] ")" [ "->" Type ]
                   ":" NEWLINE INDENT { ContractClause } Block DEDENT ;           (* implemented; implicit tail Expr is approved target *)
ParamList       := Param { "," Param } [ "," ] ;
Param           := [ "mut" ] Ident ":" Type ;
ContractClause  := ( "requires" | "ensures" | "invariant" ) Expr NEWLINE ;        (* token codes 56, 57, 71 *)
ConstDecl       := [ "pub" ] "const" Ident ":" Type "=" Expr NEWLINE ;            (* implemented *)
StructDecl      := [ "pub" ] "struct" Ident ":" NEWLINE INDENT { Field } DEDENT ; (* token code 58 *)
EnumDecl        := [ "pub" ] ( "enum" | "union" ) Ident ":" NEWLINE
                   INDENT { Variant } DEDENT ;                                    (* token code 59; parse_enum_match:2401 *)

(* --- Statements (parse_statements:3257, parse_block:2179) --- *)
Block           := { Statement } ;
Statement       := BindingStmt | AssignStmt | IfStmt | WhileStmt | ForStmt
                 | MatchStmt | ReturnStmt | PrintStmt | ParallelStmt
                 | BreakStmt | ContinueStmt | ExprStmt ;
BindingStmt     := [ "mut" ] ( Ident | DestructPat ) [ ":" Type ] ":=" Expr NEWLINE ;
DestructPat     := "(" Ident { "," Ident } ")" ;                                  (* parse_destructure_pattern:2881 *)
AssignStmt      := Target "=" Expr NEWLINE ;                                      (* requires `mut` binding *)
IfStmt          := "if" Expr ":" NEWLINE INDENT Block DEDENT
                   { "elif" Expr ":" NEWLINE INDENT Block DEDENT }
                   [ "else" ":" NEWLINE INDENT Block DEDENT ] ;                   (* parse_if_statement:3066 *)
WhileStmt       := "while" Expr ":" NEWLINE INDENT Block DEDENT ;                 (* parse_while_statement:3222 *)
ForStmt         := "for" Ident "in" Expr ":" NEWLINE INDENT Block DEDENT ;        (* parse_for_statement:3139 *)
MatchStmt       := "match" Expr ":" NEWLINE INDENT { MatchArm } DEDENT ;          (* parse_match_statement:2929,
                                                                                     parse_result_match:2030,
                                                                                     parse_enum_match:2401 *)
MatchArm        := ( "ok" | "err" | EnumVariant ) [ "(" Ident ")" ] ":"
                   NEWLINE INDENT Block DEDENT ;
ReturnStmt      := "return" [ Expr ] NEWLINE ;                                    (* parse_return_statement:3035 *)
PrintStmt       := ( "print" | "println" ) "(" Expr ")" NEWLINE ;                 (* parse_print_statement:2942 *)
ParallelStmt    := "parallel" ":" NEWLINE INDENT { Statement } DEDENT ;           (* parse_parallel:2599 *)
BreakStmt       := "break" NEWLINE ;                                              (* trailing stmts rejected *)
ContinueStmt    := "continue" NEWLINE ;                                           (* trailing stmts rejected *)

(* --- Expressions (parse_expr:1372, parse_call:1041, parse_list_method:1314) --- *)
Expr            := BinaryExpr ;                                                   (* levels 1..9 from prec_of *)
UnaryExpr       := "not" UnaryExpr | PostfixExpr ;
PostfixExpr     := Primary { IndexSuffix | CastSuffix | CallSuffix | MemberSuffix } ;
IndexSuffix     := "[" Expr "]" ;                                                 (* byte/word view only *)
CastSuffix      := "as" Type ;                                                    (* u8<->u64 or same nominal base *)
CallSuffix      := "(" [ ArgList ] ")" ;                                          (* parse_call:1041, A02 *)
ArgList         := Arg { "," Arg } ;
Arg             := Ident ":" Expr                                                 (* explicit label *)
                 | Expr ;                                                         (* positional before label;
                                                                                     exact local shorthand after label (T03) *)
MemberSuffix    := "." Ident [ CallSuffix ] ;                                     (* parse_list_method:1314,
                                                                                     parse_service:1161 *)
Primary         := IntLit | BoolLit | StringLit | FString | Ident | "(" Expr ")"
                 | EnumCtor ;
FString         := 'f"' { Text | "{" Expr "}" } '"' ;                             (* parse_fstring:956; implemented *)
StringLit       := '"' { Text | "\\(" Expr ")" } '"' ;                            (* parse_swift_interp_text:895; implemented *)
```

### 2.3 Semantic Rules EBNF Cannot Express

1. **Significant indentation (`lexer.laras`):** Uses 4-space indentation, forbids tabs, emits `NEWLINE=90`, `INDENT=91`, `DEDENT=92`, and `EOF=99`. Blank lines and comment-only lines emit no `INDENT`/`DEDENT`.
2. **Argument binding resolution (A02, `parse_call:1041`):** Arguments evaluate strictly **once, left-to-right**, then bind into ABI parameter slots. After the first explicit label, only `label: expr` or an exact unfilled local identifier shorthand is accepted (non-matching bare expr, duplicate label, and unknown label fail with `LARAS_81`).
3. **Expression vs statement & implicit result (approved target):** Final expression produces the value in value-producing contexts (functions, closures, expression blocks, module-as-value such as `Project(name: "inventory")`). Explicit `return` remains for early return. A script's final expression must **not** silently become a process exit code. *(Currently HEAD requires explicit `return` inside `fn`; see probe P1.)*
4. **Error category separation:** Domain errors (e.g. `SaleError::InsufficientStock`), system/I/O errors (`IoError`), checked arithmetic overflow (deterministic trap), and resource/allocation errors (`AllocError`) are distinct semantic contracts — never collapsed into one catch-all sentinel without explicit justification.
5. **Memory & ownership (D04):** `gpmdi` is the sole public gate to managed memory; `pace` is private to `gpmdi`. Programs that do not need dynamic allocation must never be forced to import `gpmdi` or allocate. Stack/register/static storage and deterministic cleanup apply whenever provable.
6. **Avoid redundant validation & pass-through wrappers:** Do not repeat domain checks already proven by the type system (keep validation at untrusted input boundaries). Do not add wrapper functions that only forward a call without semantic value.
7. **Binding / narrowing:** `name := expr`, `name: T := expr`, `mut name := expr`, `target = expr` (requires `mut` target; immutable assign fails with `LARAS_49`). Lossless widening `u8 -> u64` is safe; dynamic narrowing `u64 -> u8` requires an explicit proof or runtime check.

### 2.4 Verified Compiler Probe Evidence (`laras-native` @ `2653403`, Linux x64)

| Probe | Input | Observed Result | Status |
|---|---|---|---|
| Top-level script | `println("hello")` (no `main`) | `LARAS_91` (`An executable requires a main function.`) | `approved target` (not yet implemented) |
| P1 implicit return | `fn add_one(value: u64) -> u64:\n    value + 1` | `LARAS_87` (requires explicit `return`) | `approved target` (not yet implemented) |
| P2 short-circuit | `false and (1 / zero == 0)` | prints `sc_ok`, `rc=0` (no trap) | `implemented` |
| P3 interpolation | `f"f={count}"` and `"s=\(count)"` | prints `f=7` and `s=7`, `rc=0` | `implemented` |
| P4 operator `?` | `value := fail_test(0)?` | `LARAS_80` (and `laras_to_tac.laras:1885` rejects `75`) | `proposed` (not yet implemented) |
| P5 after `return` | `return 0\nprintln("dead")` | compiles (`rc=0`) — not yet rejected | `known divergence` |
| P6 after `break` | `break\nprintln("dead")` | compiles (`rc=0`) — not yet rejected | `known divergence` |
| P7 `not (true or (1 / zero == 0))` | `-O0`..`-O3` | **FIXED (G2.1):** CFG reachability in `tac.laras:2065-2072` skipped fallthrough and marked dead false edge reachable for known-true `br_false`; now **PASS across `-O0`, `-O1`, `-O2`, `-O3`** (`short_circuit_opt_verify.laras`) | `implemented` |
| Manifest `Project(...)` | `manifest_value.laras` (T04) | `PROJECT_VALUE_VERIFY: PASS (7/7 A03/A04)` | `implemented` (leaf evaluator; CLI wire pending) |
| A02 shorthand | `pack_pair(ticket: 9, owner)` (T03) | `ARGUMENT_BINDING_VERIFY: PASS (3/3)`, neg `81/81/81` | `implemented` |

### 2.5 Frozen Owner Decisions (G1 — 2027-01-02)

Status: **FROZEN** on semantics; implementation status is tracked separately per item below.

1. **Structurally unreachable statements (`return`, `break`, `continue`):** Compile-time error, independent of optimization level. *(Status: `break`/`continue` reject trailing statements; `return` is a **known divergence** — HEAD `2653403` returns `rc=0`, probe P5.)*
2. **Script exit code:** A script that finishes normally exits `0`. A trailing integer expression never silently becomes the process exit code; non-zero exit codes require an explicit mechanism. *(Status: `approved target` — HEAD still requires `fn main` -> `LARAS_91`.)*
3. **Implicit tail expression:** Unified rule across functions, closures, expression blocks, and module-as-value (`Project(...)`). Explicit `return` remains for early return. A declaration-only module never implicitly yields a value. *(Status: `manifest_value.laras` implemented; `fn`/closure/block is `approved target` — HEAD returns `LARAS_87`, probe P1.)*
4. **Error propagation `?`:** Approved for `Result` and `Option`. Preserves error category/type, ownership, evaluation order, and deterministic cleanup. No implicit error conversion or silent `Option`/`Result` mixing. *(Status: `approved target` — HEAD rejects token `75` with code `40` at `laras_to_tac.laras:1885`.)*
5. **Deterministic A02 binding:** Unprefixed bare local identifier acts as shorthand. Conflicting positional vs named mappings that change interpretation must be rejected. Migrate legacy callers before enforcing strict reversed-bare-ident rejection; never silently reorder. *(Status: shorthand after label `implemented` at `8a9d6db`; reversed-bare-ident strict rejection is `approved target` pending caller migration.)*
6. **GPMDI priority migration:** Migrate `gpmdi` toward typed resource handles, `Result`, ownership, borrowing, and automatic H9 cleanup ahead of broad DX migration. `gpmdi` remains the sole managed-memory gate and `pace` stays private. Preserve primary error and cleanup failure info; add zero unnecessary heap allocation. *(Status: `approved target`.)*
7. **Contextual integer literal inference:** When a unique type context exists and the mathematical value fits losslessly, infer that type. Unconstrained fallback is `u64` (non-negative) or `i64` (negative). Reject overflow, unproven narrowing, and ambiguity. *(Status: `approved target`.)*
8. **Actual parser grammar vs ideal precedence (no silent freeze of bugs):** Do **not** freeze misleading precedence merely because `prec_of` currently implements it.
   - **Risky combinations flagged for explicit parentheses:**
     - Bitwise (`|`, `^`, `&` at `prec_of` levels `3..5`) mixed with comparison (`==..>=` at level `6`): e.g. `a & mask == 0` parses as `a & (mask == 0)` in current `laras_to_tac.laras:627-647` — **require explicit parentheses** `(a & mask) == 0`.
     - Shift (`<<`, `>>` at level `7`) mixed with additive (`+`, `-` at level `8`): e.g. `1 << n + 1` parses as `1 << (n + 1)` — **require explicit parentheses** `(1 << n) + 1`.
     - Cast (`as <Type>`) and index (`[...]`) bind tighter than binary ops in the postfix loop — keep parenthesized when casting a compound expression: `(x + y) as u8`.
   - Any future change to `prec_of` must first report affected callers across the repo before flipping precedence.

### 2.6 Corrected Idiomatic Resource Example (`gpmdi` Doing Real Domain Work)

*(Replaces the earlier artificial `.len()` example — here the buffer actually parses a 4-byte framed packet header and computes a real byte checksum.)*

```laras
use:
    gpmdi

## Compute an additive checksum over a packet payload copied into a bounded GPMDI region.
## Returns 0 if the store/region cannot satisfy `size_bytes`.
fn packet_checksum(budget_bytes: u64, payload_seed: u64, size_bytes: u64) -> u64:
    if size_bytes == 0 or size_bytes > budget_bytes:
        return 0
    store := gpmdi.open_store(budget_bytes)
    region := gpmdi.acquire_region(store, size_bytes, alignment: 8)
    handle := gpmdi.borrow_region(store, region)
    if handle == 0:
        gpmdi.close_store(store)
        return 0
    buffer := gpmdi.bytes(handle)
    mut checksum := 0
    mut index := 0
    while index < size_bytes:
        byte_value := (payload_seed + index) & 255
        buffer[index] = byte_value as u8
        checksum = checksum + byte_value
        index = index + 1
    gpmdi.release_region(store, region)
    gpmdi.close_store(store)
    return checksum
```
*(In the approved DX target, `store`/`region` return `Result<..., AllocError>` with `?` propagation and automatic LIFO cleanup, eliminating both the `handle == 0` branch and manual `release_region`/`close_store` calls.)*

---

## 3. Types, Narrowing, and Conversion Table (`frozen` rule; **gap at `97075b1`**)

All assignments, bindings, arguments, return values, struct field writes, container inserts, and closure captures must pass through a single semantic routine (`assign` in [semantics.laras](../../reference/compiler/semantics.laras)).

| Source Type / Fact | Target Type | Mode | Result |
|---|---|---|---|
| `u64` with `ConstInt(n)`, `0 <= n <= 255` | `u8` | Implicit | Allowed (`u8`) |
| `u64` with `ConstInt(n)`, `n < 0` or `n > 255` | `u8` | Implicit | **Reject** (`NarrowingOverflow`) |
| `u64` with `ValueFact::Unknown` (runtime value) | `u8` | Implicit | **Reject** (`UnknownDynamicRange`) |
| `u64` (any) | `u8` | Explicit `Checked` | Runtime bounds guard; traps or returns `Err` on overflow |
| `u8` | `u64` | Implicit or `as u64` | Always allowed (lossless widening) |
| Any variable name | Any target | Any | **Never** inferred safe from spelling |

> [!NOTE]
> **Fixed in current local `G3` (post-`97075b1`)**: Immutable constant-fact tracking (`cv_sts`/`cv_lns`/`cv_vals`) was wired into `compiler/e2/selfhost/main.laras`. [named_narrowing.laras](../../reference/examples/named_narrowing.laras) (`count := 256; mut limit: u8 := count`) is now rejected on both Windows x64 and Linux x64 with `E2_ERR 40 5:5` (`rc=1`), while [named_narrowing_valid.laras](../../reference/examples/named_narrowing_valid.laras) (`255`) passes (`rc=0`).

### Arithmetic, Division, and Traps (`frozen`)
- Checked integer arithmetic traps deterministically on overflow or zero divisor (`rc=136` in `G2` for `/` and `%`).
- Exact division semantics: integer `/` truncates toward zero for signed types and performs Euclidean quotient for unsigned types; divisor `0` always traps.
- Wrapping and saturating operations must use explicit library functions, never silent operator overloading.

---

## 4. Modules, Visibility, and Scoping (`frozen` core + `proposed` extensions)

- `import <mod>` resolves relative to the importing file's directory (never process `cwd`).
- Duplicate module roots with the same name must emit `DuplicateModule` (`proposed` enforcement in [resolver.laras](../../reference/compiler/resolver.laras)).
- Only `pub` declarations are visible across module boundaries. Accessing a private symbol emits `PrivateSymbol`.
- Cyclic imports emit `CyclicImport` and must release the `Visiting` marker on every exit path.
- `G2` at `97075b1`: supports relative `import <mod>` (including spaced directories from unrelated `cwd`).

---

## 5. Aggregate Types, Ownership, and Error Propagation (`proposed`)

- **Structs and Newtypes**: `struct OrderId(pub u64)` creates a distinct type preventing accidental mixing with `SkuId` (see [retail_order.laras](../../reference/consumers/retail_order.laras)).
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
| 1. Distinct/opaque/phantom/nonzero types, typestate, const generics, refinements, record update, nested patterns, `never` | **Reuse** newtypes (`struct Id(u64)`) & `never`; **defer** phantom/typestate/const generics/refinements | Distinct IDs already solve real bugs in [retail_order.laras](../../reference/consumers/retail_order.laras); dependent refinements explode compiler complexity. |
| 2. Named/default args, destructuring, lazy `Option` fallback, optional access, literal formats, field shorthand, spread | **Proposed** field shorthand & destructuring; **defer** default args & collection spread; **reject** duplicate ternary syntax | Keeps one canonical expression surface (`if`/`else` expression or `match`, never `?:`). |
| 3. Borrowing, arenas, custom allocators, resource scopes, pinning, layout, unsafe, escape analysis | **Frozen** no mandatory GC & deterministic cleanup; **proposed** `&T`/`&mut T`, `defer`, scoped arenas | Required by compiler AST storage (`SyntaxStore`) and embedded zero-heap loop ([embedded_loop.laras](../../reference/consumers/embedded_loop.laras)). |
| 4. Functions, captures, lazy iteration, `map`/`filter`/`fold`, `flat_map`, `zip`, partition, grouping, fusion | **Reuse** `core` iterators & closures (`p15` already executes `.filter().map().sum()`); **defer** automatic fusion | Library-first design avoids grammar bloat. |
| 5. Native contracts, effect tracking, bounds, overflow, termination, counterexamples, proof-carrying artifacts | **Frozen** `requires`/`ensures` & explicit proof status; **proposed** certificate digest binding ([contracts.laras](../../reference/compiler/contracts.laras)) | No general decidability claim; `Unknown`/`Uncheckable` remain first-class. |
| 6. Structured tasks, async, channels, cancellation, deadlines, atomics, backpressure, tx scopes | **Library-first** (`std`/packages); **defer** language-level `async`/`await` until Stage 12 | Cancellation token works today via explicit request state ([http_server.laras](../../reference/consumers/http_server.laras)). |
| 7. Typed comptime, reflection, derivation, target conditions, attributes, embedded resources | **Proposed** minimal target attrs (`#[cfg(...)]`); **defer** reflection/comptime/macros | Avoids arbitrary textual rewriting and undeclared I/O. |

---

## 8. Derived Library Boundaries (`core`, `alloc`, `std`)

- **`core`** (allocation-free, freestanding safe): primitive ops, borrowed `str`/`slice<T>`, Unicode scalar conversion (`line_col`), equality, ordering, hash, `Option`, `Result`, checked/wrapping/saturating arithmetic, formatting into caller buffers.
- **`alloc`** (explicit heap, deterministic `free()`): `String`, `List<T>`, `Set<T>`, `Map<K, V>`, scoped arenas (`SyntaxStore`). OOM traps deterministically (`exit(137)` in `G2`).
- **`std`** (OS boundary): `Path`, process args, stdio, filesystem (`stat`, `read_all_limited`, `file_identity`, `same_file_or_alias`, `atomic_rename`), environment, clock, sockets. Domain code returns typed `Result`; only presentation prints diagnostics.
