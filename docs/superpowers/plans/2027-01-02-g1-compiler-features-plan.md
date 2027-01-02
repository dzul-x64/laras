# G1 Remaining Compiler Features & DX Target Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement the remaining frozen G1 owner decisions (`§2.5 #2–#8`) in dependency order — `gpmdi` `Result` + H9 automatic cleanup, postfix `?`, implicit tail expressions, top-level scripts without `main`, strict A02 reversed-bare-ident enforcement, contextual integer literal inference, risky-precedence parentheses diagnostics, and `_* :=` discard cleanup — while keeping `G2 == G3` byte identity and zero regressions across `-O0`–`-O3`.

**Architecture:** All syntax and semantic rules live in one frontend/IR lowering authority (`compiler/ir/laras_to_tac.laras`) reusing existing TAC opcodes and H9 cleanup infrastructure (`cleanup_push` slot 7, `emit_cleanup_frees`, `cleanup_mark_released`, `cleanup_pop_to`, and `with` slot 6). Each feature ships with a dedicated standalone `.laras` verifier plus updates to `compiler/laras_native/syntax_matrix_negative_verify.laras` (flipping `approved_target_pending` / `known_divergence` cases to `implemented`), and rebuilds `/tmp/laras-v3-dir/laras-native` atomically via temp file + `chmod +x` + `mv`.

**Tech Stack:** Laras native (`laras-native` Linux x64), `compiler/ir/laras_to_tac.laras`, `compiler/frontend/tokens.laras`, `compiler/ir/tac.laras`, `compiler/driver/policy_check.laras`, `library/alloc/gpmdi.laras`, `compiler/diagnostics/diagnostics.laras`.

**Spec:** [Laras_Language_Specification.md](../../spec/Laras_Language_Specification.md) (§2.3–§2.6, especially frozen G1 decisions §2.5 #1–#8), [STDLIB_ERGONOMICS_AUDIT.md](../../reference/STDLIB_ERGONOMICS_AUDIT.md), and `/home/da578/Downloads/Laras_DX_Superpowers.md` (BEKU · DX 1.0).

## Global Constraints

- **Completed baseline:** HEAD `83a121d` on `main` (`G1 #1` unreachable statements after `return`/`break`/`continue` already implemented at `649d40c`; `pace.` and non-exempt `linux.alloc(` already migrated to `gpmdi` at `3db498d..d313b67`).
- **T06–T09 stay deferred** until the owner explicitly resumes them.
- **One semantic authority:** Never add parallel parser/checker paths for CLI, LSP, or scripts; keep `tac.tac_verify` / `verify_with_location` **always enabled** on `-O0`–`-O3`.
- **D04 GPMDI-only:** `gpmdi` remains the sole public gate to managed memory; `pace` stays private inside `library/alloc/gpmdi.laras`. Zero new raw `linux.alloc(` outside approved bootstrap/internal layers.
- **No silent breakage:** Preserve Linux x64, Windows x64 (`is_linux == 0`), and freestanding (`is_linux == 2`). Never modify `bootstrap/C/pair_pin.txt`, `bootstrap/C/pair_verify.c`, `bootstrap/C/snapshot.c`, or `bootstrap/E1/`.
- **Atomic compiler install:** Always rebuild `/tmp/laras-v3-dir/laras-native` via temp file + `chmod +x` + `mv`, and verify `G2 == G3` byte identity after every compiler change.
- **No unauthorized push:** Commit locally per task on `main`; do not `git push` without explicit user approval.

## Dependency Order

```text
F1 (gpmdi Result + H9 LIFO cleanup)
 └─► F2 (postfix `?` for Result / Option)
      └─► F8 (clean up `_* :=` discards across repo)
F3 (implicit tail expression in fn / closure / block / module)
 └─► F4 (top-level script without `fn main()`, exit 0 on normal end)
F5 (strict A02 `reversed_bare_ident_a02` caller audit -> migrate -> reject)
F6 (contextual integer literal inference + overflow/narrowing rejection)
F7 (risky-precedence parentheses diagnostic per G1 #8)
```

*(F3, F5, F6, and F7 are independent of F1/F2 and can be reviewed or merged cleanly one by one.)*

## Review Focus

1. **Primary error vs cleanup failure (F1 + F2):** When `?` triggers an early `Err(e)` return while a live `gpmdi` store/region is on the H9 cleanup stack, cleanup must run in reverse acquisition order **without** clobbering `e`, and must record any cleanup failure distinctly.
2. **No silent error conversion or `Option`/`Result` mixing (F2):** Applying `?` on `Option<T>` inside a function returning `Result<T, E>` (or mismatched error types `ErrA` vs `ErrB`) must fail at compile time with an explicit type diagnostic before emitting IR.
3. **Implicit tail expression vs script exit code (F3 + F4):** `fn add_one(v: u64) -> u64:\n    v + 1` must return `v + 1`, whereas a top-level script ending with `42` must exit `0` (not `42`) unless an explicit exit call is used.
4. **Effect order & zero silent reorder (F2 + F5):** `f(a?, b?)` evaluates left-to-right and stops before evaluating `b?` if `a?` returns `Err`; strict A02 `p(ticket, owner)` rejects with `LARAS_81` after migrating legacy callers instead of silently swapping arguments.
5. **Contextual literal boundaries & precedence traps (F6 + F7):** `18446744073709551615` (`u64::MAX`) fits `u64`, `18446744073709551616` rejects with overflow span, `256` into `u8` rejects; `a & mask == 0` and `1 << n + 1` emit explicit-parentheses diagnostics without silently flipping `prec_of` before caller impact is reported.

---

### Task F1: `gpmdi` Typed Handles, `Result<T, AllocError>`, and H9 Automatic LIFO Cleanup

**Files:**
- Modify: `library/alloc/gpmdi.laras` (add `AllocError` enum/codes, typed store/region handle helpers returning `Result`, keep existing raw helpers during incremental migration until callers switch)
- Modify: `compiler/ir/laras_to_tac.laras:2775-2860` (`cleanup_push`, `emit_cleanup_frees`, `cleanup_mark_released`, `cleanup_pop_to`) — register `gpmdi` owned handles on H9 cleanup stack (slot 7) and release in reverse acquisition order on fallthrough, `return`, `break`, `continue`, and `?` early exit
- Test: `compiler/laras_native/gpmdi_h9_cleanup_verify.laras` (new)

**Interfaces:**
- Consumes: existing `pace` private API inside `library/alloc/gpmdi.laras`; existing slot 7 cleanup stack in `compiler/ir/laras_to_tac.laras`.
- Produces:
  - `AllocError` codes distinguishing budget/OOM, invalid store/region, and cleanup failure.
  - Typed acquire/open entrypoints returning `Result` while preserving `gpmdi` as the sole public gate (`pace` remains private).
  - Automatic LIFO release at scope exit, early `return`, `break`, `continue`, and `?` propagation without double release on moved/manually released handles.

- [ ] **Step 1: Write failing test `compiler/laras_native/gpmdi_h9_cleanup_verify.laras`**
  - Cover: normal scope exit (reverse order release), early `return` mid-scope, partial construction (second acquire fails → first still released), explicit move/consume (no double release), zero-budget OOM returns `Err` (no sentinel `0` confusion), and zero heap leaks on repeated loop iterations.
- [ ] **Step 2: Run test to verify baseline fails**
  - Run: `/tmp/laras-v3-dir/laras-native compiler/laras_native/gpmdi_h9_cleanup_verify.laras linux-x64 /tmp/laras-f1/gpmdi_h9_cleanup_verify -O2`
  - Expected: FAIL (typed `Result` handle API / auto cleanup not yet registered for `gpmdi` handles).
- [ ] **Step 3: Add `AllocError` and `Result`-returning handle constructors to `library/alloc/gpmdi.laras`, and wire H9 scope cleanup registration in `compiler/ir/laras_to_tac.laras`**
  - Keep existing `open_store`/`acquire_region`/`release_region`/`close_store` intact during transition so the 42 migrated verify files stay green until their callers adopt `Result` + `?`.
  - Preserve primary error when cleanup also fails (never overwrite primary error code).
- [ ] **Step 4: Rebuild `laras-native` atomically (`G2 == G3`) and run verification**
  - Verify `gpmdi_h9_cleanup_verify.laras` passes on `-O0` and `-O2`, plus existing `owned_verify.laras` and `pace_verify.laras`.
- [ ] **Step 5: Commit**
  - `git add library/alloc/gpmdi.laras compiler/ir/laras_to_tac.laras compiler/laras_native/gpmdi_h9_cleanup_verify.laras`
  - `git commit -m "feat(gpmdi): add Result-backed handles and H9 automatic LIFO cleanup (F1)"`

---

### Task F2: Postfix `?` Error Propagation Operator (`Result` and `Option`)

**Files:**
- Modify: `compiler/frontend/tokens.laras` (confirm/document token code `75` for `?`)
- Modify: `compiler/ir/laras_to_tac.laras` (`parse_expr` postfix loop around `:1885`, currently rejecting token `75` with code `40`)
- Modify: `compiler/laras_native/syntax_matrix_negative_verify.laras` (update `qmark_operator` expectation from `80 / approved_target_pending` to `0 / implemented`, add new negative cases for mismatched error type and `Option` inside `Result` fn)
- Test: `compiler/laras_native/qmark_operator_verify.laras` (new)

**Interfaces:**
- Consumes: F1 `emit_cleanup_frees` on early return; existing `Result` / `Option` tag representation in `laras_to_tac.laras`.
- Produces: Postfix `expr?` inside functions returning matching `Result<T, E>` or `Option<T>`:
  - On `ok(v)` / `some(v)`: yields `v` (single evaluation of `expr`).
  - On `err(e)` / `none`: runs `emit_cleanup_frees(st_buffer, sym_v, ops, dsts, a1s, a2s, tys, 0, 0)` (LIFO H9 cleanup), then returns `err(e)` / `none` immediately.
  - Rejects: `?` outside `Result`/`Option`-returning fn, `?` on non-`Result`/`Option` value, `Option?` in `Result` fn (no silent mixing), and `Result<T, E1>?` in `Result<U, E2>` fn (no implicit conversion).

- [ ] **Step 1: Write failing test `compiler/laras_native/qmark_operator_verify.laras`**
  - Positive: `ok` unwrap, `err` early return, chained `f()?.g()`, left-to-right effect order (`a()? + b()?` does not evaluate `b()` when `a()` fails), `Option` `some`/`none` propagation, and `err` running H9 cleanup in reverse order without losing `e`.
  - Negative (checked via `syntax_matrix_negative_verify.laras`): `qmark_outside_result_fn`, `qmark_option_in_result_fn`, `qmark_mismatched_err_type`, `qmark_on_u64`.
- [ ] **Step 2: Run baseline test to verify current rejection (`LARAS_80` / code `40`)**
- [ ] **Step 3: Implement postfix `?` in `compiler/ir/laras_to_tac.laras` postfix loop**
  - Reuse the exact same tag-check + branch + `emit_cleanup_frees` + `op_ret` lowering as explicit `match` early return (zero duplicated cleanup paths).
  - Verify evaluation order and single evaluation of operand.
- [ ] **Step 4: Rebuild `laras-native` atomically (`G2 == G3`) and verify**
  - Run `qmark_operator_verify.laras` on `-O0`, `-O1`, `-O2`, `-O3`.
  - Run `syntax_matrix_negative_verify.laras` and confirm `qmark_operator` is now `implemented`.
- [ ] **Step 5: Commit**
  - `git add compiler/ir/laras_to_tac.laras compiler/laras_native/qmark_operator_verify.laras compiler/laras_native/syntax_matrix_negative_verify.laras`
  - `git commit -m "feat(ir): implement postfix ? error propagation with H9 cleanup (F2)"`

---

### Task F3: Implicit Tail Expression in Value-Producing Contexts

**Files:**
- Modify: `compiler/ir/laras_to_tac.laras` (`parse_statements` / function-body lowering where missing explicit `return` currently produces `LARAS_87`)
- Modify: `compiler/laras_native/syntax_matrix_negative_verify.laras` (flip `implicit_tail_expr_fn` from `87 / approved_target_pending` to `0 / implemented`, add negative test for declaration-only module yielding no value)
- Test: `compiler/laras_native/implicit_tail_verify.laras` (new)

**Interfaces:**
- Consumes: existing `parse_statements`, `parse_expr`, `emit_cleanup_frees`, and `check_value` in `compiler/ir/laras_to_tac.laras`.
- Produces: Unified tail-expression rule across:
  - Functions with non-unit return type (`fn add_one(v: u64) -> u64:\n    v + 1`).
  - Closures and expression blocks (where supported by current parser).
  - Module-as-value (`Project(...)` already implemented in `manifest_value.laras`).
  - Explicit `return` preserved for early return; declaration-only module never implicitly produces a value; trailing unreachable statement after explicit `return`/`break`/`continue` remains rejected (`LARAS_81`).

- [ ] **Step 1: Write failing test `compiler/laras_native/implicit_tail_verify.laras`**
  - Cover: pure expression tail (`v + 1`), `if/else` tail with matching types, early `return` + implicit tail fallback, tail expression with live H9 resource (cleanup runs before returning value), and type mismatch rejected with code `40`.
- [ ] **Step 2: Run baseline test to verify current `LARAS_87`**
- [ ] **Step 3: Lower final bare expression in value-producing block as checked return value in `compiler/ir/laras_to_tac.laras`**
  - Run `check_value` against declared return type, then `emit_cleanup_frees`, then `op_ret`.
  - Do not allow declaration-only blocks/modules to fabricate a value.
- [ ] **Step 4: Rebuild `laras-native` atomically (`G2 == G3`) and verify**
  - Run `implicit_tail_verify.laras` on `-O0`–`-O3` and `syntax_matrix_negative_verify.laras`.
- [ ] **Step 5: Commit**
  - `git add compiler/ir/laras_to_tac.laras compiler/laras_native/implicit_tail_verify.laras compiler/laras_native/syntax_matrix_negative_verify.laras`
  - `git commit -m "feat(ir): support implicit tail expression in value-producing contexts (F3)"`

---

### Task F4: Top-Level Script Without `fn main()` (Exit `0` on Normal Completion)

**Files:**
- Modify: `compiler/ir/laras_to_tac.laras` (module entry synthesis where missing `fn main` currently emits `LARAS_91`)
- Modify: `compiler/laras_native/syntax_matrix_negative_verify.laras` (flip `top_level_script_no_main` from `91 / approved_target_pending` to `0 / implemented`)
- Test: `compiler/laras_native/top_level_script_verify.laras` (new)

**Interfaces:**
- Consumes: existing statement lowering (`parse_statements`) and explicit `main()` entry path.
- Produces: When a root source file has executable top-level statements and no `fn main`, synthesize an internal entry function returning `0` after running top-level statements in lexical order (including H9 cleanup).
  - Trailing integer expression (e.g. `42`) **never** becomes the process exit code (process exits `0`).
  - Library/declaration-only files with neither `fn main` nor top-level executable statements still reject as executable entry (`LARAS_91`).
  - Non-zero exit requires an explicit mechanism (e.g. `fn main() -> u64` returning non-zero or explicit exit call).

- [ ] **Step 1: Write failing test `compiler/laras_native/top_level_script_verify.laras`**
  - Compile and run via driver: (a) `println("hello")`, expect stdout `hello` and exit `0`; (b) `42`, expect exit `0` (NOT `42`); (c) `x := 20\nprintln(x + 22)`, expect stdout `42` and exit `0`; (d) declaration-only module without `main` still rejected with `LARAS_91`.
- [ ] **Step 2: Run baseline test to verify `LARAS_91`**
- [ ] **Step 3: Implement synthesized script entry returning `0` in `compiler/ir/laras_to_tac.laras`**
- [ ] **Step 4: Rebuild `laras-native` atomically (`G2 == G3`) and verify**
  - Run `top_level_script_verify.laras` and `syntax_matrix_negative_verify.laras`.
- [ ] **Step 5: Commit**
  - `git add compiler/ir/laras_to_tac.laras compiler/laras_native/top_level_script_verify.laras compiler/laras_native/syntax_matrix_negative_verify.laras`
  - `git commit -m "feat(ir): allow top-level scripts without main exiting 0 (F4)"`

---

### Task F5: Strict A02 `reversed_bare_ident_a02` Caller Audit, Migration, and Enforcement

**Files:**
- Modify: `compiler/ir/laras_to_tac.laras:1041-1105` (`parse_call`)
- Modify: any legacy callers identified in Step 1 across `compiler/`, `library/`, `tools/`, `packages/`, `examples/`
- Modify: `compiler/laras_native/syntax_matrix_negative_verify.laras` (flip `reversed_bare_ident_a02` from `0 / known_divergence` to `81 / implemented`)
- Test: `compiler/laras_native/argument_binding_verify.laras` (extend with reversed-bare-ident rejection case)

**Interfaces:**
- Consumes: existing `parameter_index` and `parse_call` in `compiler/ir/laras_to_tac.laras` (T03 `8a9d6db`).
- Produces: When a bare local identifier is passed positionally at slot `i`, and its exact name matches a *different* parameter slot `j != i` (conflict between positional and name-based interpretation), reject with `LARAS_81` instead of silently binding positionally or reordering.

- [ ] **Step 1: Audit all call sites in the repository for positional bare-identifier name collisions**
  - Run a semantic/AST or token-level check across the repo (never regex-only blind rewrite) and list every affected call site.
- [ ] **Step 2: Migrate all identified legacy callers to explicit labels (or matching parameter order)**
  - Preserve exact evaluation order and runtime behavior for every migrated caller.
- [ ] **Step 3: Add conflict check in `parse_call` (`compiler/ir/laras_to_tac.laras`) returning `81`**
  - Verify `p(owner, ticket)` succeeds, `p(ticket: ticket, owner: owner)` succeeds, `p(ticket: 9, owner)` succeeds, and `p(ticket, owner)` rejects with `LARAS_81`.
- [ ] **Step 4: Rebuild `laras-native` atomically (`G2 == G3`) and verify**
  - Run `argument_binding_verify.laras`, `syntax_matrix_negative_verify.laras`, and compile checks on all migrated caller trees.
- [ ] **Step 5: Commit**
  - `git add` only touched callers, `compiler/ir/laras_to_tac.laras`, and tests.
  - `git commit -m "feat(parse): reject conflicting reversed bare identifiers per A02 (F5)"`

---

### Task F6: Contextual Integer Literal Inference and Overflow / Narrowing Rejection

**Files:**
- Modify: `compiler/ir/laras_to_tac.laras` (literal lowering and `check_value` so mathematical literal value is preserved until unique target type context is resolved)
- Test: `compiler/laras_native/integer_literal_inference_verify.laras` (new)

**Interfaces:**
- Consumes: existing constant-fact tracking and `check_value`.
- Produces: Per frozen G1 #7:
  - Unique type context (`u8`, `u16`, `u32`, `u64`, `i64`): infer that type if mathematical value fits losslessly.
  - Unconstrained fallback: `u64` (non-negative), `i64` (negative).
  - Reject overflow (e.g. `18446744073709551616`), unproven narrowing (e.g. `256` into `u8`), and ambiguous contexts with explicit span diagnostic.

- [ ] **Step 1: Write failing test `compiler/laras_native/integer_literal_inference_verify.laras`**
  - Boundary checks: `5000000000000000000`, `18446744073709551615` (`u64::MAX`), `255` into `u8` (pass), `256` into `u8` (reject), `18446744073709551616` (reject with span), negative literal fallback `i64`.
- [ ] **Step 2: Run baseline test to record current gaps**
- [ ] **Step 3: Implement deferred literal type resolution + exact range checks in `compiler/ir/laras_to_tac.laras`**
- [ ] **Step 4: Rebuild `laras-native` atomically (`G2 == G3`) and verify**
- [ ] **Step 5: Commit**
  - `git commit -m "feat(types): implement contextual integer literal inference and range checks (F6)"`

---

### Task F7: Risky-Precedence Explicit-Parentheses Diagnostics (G1 #8)

**Files:**
- Modify: `compiler/driver/policy_check.laras` (add diagnostic for unparenthesized risky precedence combinations without altering `prec_of` yet)
- Test: `compiler/laras_native/precedence_lint_verify.laras` (new)

**Interfaces:**
- Consumes: `compiler/ir/laras_to_tac.laras:627-647` (`prec_of`: `or=1, and=2, |=3, ^=4, &=5, cmp=6, <</>>=7, +/-=8, */ %=9, not=10`).
- Produces: Explicit diagnostic flagging:
  - Bitwise (`|`, `^`, `&`) mixed with comparison (`==`, `!=`, `<`, `<=`, `>`, `>=`) without parens (e.g. `a & mask == 0`).
  - Shift (`<<`, `>>`) mixed with additive (`+`, `-`) without parens (e.g. `1 << n + 1`).
  - Compound binary expression followed by `as <Type>` without parens.
  - Parenthesized equivalents `(a & mask) == 0`, `(1 << n) + 1`, `(x + y) as u8` produce zero diagnostics.

- [ ] **Step 1: Write failing test `compiler/laras_native/precedence_lint_verify.laras`**
- [ ] **Step 2: Run baseline test to confirm no diagnostic yet**
- [ ] **Step 3: Implement minimal check in `compiler/driver/policy_check.laras` and report affected repo lines before any future `prec_of` change**
- [ ] **Step 4: Verify `precedence_lint_verify.laras` passes and report repo-wide impact count**
- [ ] **Step 5: Commit**
  - `git commit -m "feat(policy): flag unparenthesized risky precedence combinations (F7)"`

---

### Task F8: Repository-Wide `_* :=` Discard Cleanup (Post F1 + F2)

**Files:**
- Modify: files with `_* :=` discards across `compiler/`, `library/`, `tools/`, `packages/`, `examples/` (in separate clean waves per directory)
- Verify: affected `*_verify.laras` suites + `G2 == G3` byte identity for `compiler/` waves

**Interfaces:**
- Consumes: F1 (`gpmdi` `Result` + H9 cleanup) and F2 (postfix `?`).
- Produces: Replacement of silent `_* :=` discards with explicit `?` propagation, proper `match` handling, or documented intentional discard with semantic reason (never hiding real errors).

- [ ] **Step 1: Re-inventory real non-comment `_* :=` lines (baseline noted in audit: `~1,970` lines)**
- [ ] **Step 2: Migrate wave-by-wave (`library/` → `compiler/` → `tools/` → `packages/` → `examples/`), verifying each wave before committing**
- [ ] **Step 3: Update `docs/reference/STDLIB_ERGONOMICS_AUDIT.md` with exact final remaining counts**
- [ ] **Step 4: Commit each wave cleanly**

---

## Final Verification Gate (After Each Task & At End)

- `G2 == G3` byte identity whenever any `compiler/` module changes.
- `syntax_matrix_verify.laras` passes across `-O0`, `-O1`, `-O2`, `-O3`.
- `syntax_matrix_negative_verify.laras` reports `0 mismatch` (with flipped entries accurately marked `implemented`).
- All 11 core suite tests pass (`verify_status_verify`, `naming_parity_verify`, `argument_binding_verify`, `project_value_verify`, `source_location_verify`, `short_circuit_opt_verify`, `syntax_matrix_verify`, `syntax_matrix_negative_verify`, `lrt3_fn_cache_verify`, `mod_shard_verify`, `owned_verify`).
- `git diff --check` clean; no untracked junk committed.
