# Declarative-First Grammar, Syntax Interaction Matrix & Stdlib Ergonomics Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Lock down Laras's declarative-first formal EBNF grammar against the real parser (`laras_to_tac.laras`), prove syntax-combination interactions with deterministic positive/negative tests, and audit/align ergonomics and the GPMDI-only memory gate (D04) across **all 621 `.laras` source files** in the repository (`compiler`: 204, `packages`: 112, `library`: 96, `tests`: 71, `examples`: 59, `tools`: 35, `.github`: 23, `reference`: 20, `bootstrap`: 1; excluding frozen `bootstrap/E1/` and read-only historical baselines unless explicitly authorized).

**Architecture:** Treat `compiler/ir/laras_to_tac.laras` (18 `parse_*` entry points) as the ground truth for what is actually supported today, separate `supported` vs `proposed` vs `rejected` in one authoritative formal grammar spec, test pairwise syntax interactions through real compiled executables (`laras-native`), and run targeted ergonomic/D04 audits across `compiler/std/` and `library/` without breaking existing callers or introducing new grammar forms where typed constructors suffice.

**Tech Stack:** Laras native (`/tmp/laras-v3-dir/laras-native` on Linux x64), `compiler/ir/laras_to_tac.laras`, `compiler/driver/policy_check.laras`, `docs/spec/Laras_Language_Specification.md`, `docs/spec/Laras_API_Guidelines.md`, `gpmdi`.

**Spec:** `docs/spec/Laras_Philosophy.md`, `docs/spec/Laras_Language_Specification.md`, `docs/spec/Laras_API_Guidelines.md`, and `/home/da578/Downloads/Laras_DX_Superpowers.md` (BEKU · DX 1.0). **T06–T09 stay deferred** until the user resumes them.

## Global Constraints

- **Declarative-first:** Never introduce dedicated syntax/grammar when a typed constructor or pure function (`Project(...)`, `Package(...)`) expresses the intent cleanly (`Laras_Register.csv` P995, P1013, P1029).
- **One semantic authority:** Document only what `laras_to_tac.laras` actually parses; mark unimplemented forms `proposed` or `deferred` — never claim unverified support.
- **No silent breakage:** Keep `tac_verify` always on (`-O0`–`-O3`); preserve Linux x64, Windows x64, and freestanding paths; do not touch `bootstrap/C/pair_pin.txt`, `bootstrap/C/pair_verify.c`, `bootstrap/C/snapshot.c`, or `bootstrap/E1/`.
- **D04 GPMDI-only:** New/migrated `compiler/std/` and `library/` code uses `gpmdi` (`open_store`, `acquire_region`, `borrow_region`, `bytes`, `release_region`, `close_store`); direct `linux.alloc(` is only allowed in allocator internals or explicit `allow: raw_alloc` consent.
- **No mass regex renames:** Rename public symbols only with scope-aware updates covering all callers; preserve external JSON/ABI/protocol names verbatim.
- Work on `main`; do not push without explicit user authorization.

## Review Focus

1. **Doc-vs-parser drift (G1):** A production in `Laras_Language_Specification.md` that accepts syntax `laras_to_tac.laras` rejects (or omits syntax it accepts such as `f"..."`, Swift-style `\(expr)`, shorthand after label, `parallel`, `destructure_pattern`) misleads every user and agent.
2. **Precedence & short-circuit interaction (G2):** `false and (1 / 0)` or `x as u64 + 1` or `a.b(ticket: mark(2), owner)` must preserve exact precedence, left-to-right effect order, and zero trap on skipped RHS.
3. **Control-flow × match × early-return × cleanup (G2):** Returning or `break`/`continue` inside `match`, `if`, `for`, or `while` with live owned values must never skip release or emit trailing unreachable statements.
4. **Inconsistent stdlib naming / return contracts (G3/G4):** Public functions in `compiler/std/` and `library/` mixing `len`/`idx`/`rem`/`buf` or mixing sentinel `0` vs `Result` without clear contract comments break discoverability.
5. **Direct `linux.alloc(` bypasses in `compiler/std/*_verify.laras` (G5):** At least 25 `*_verify.laras` files currently call `linux.alloc(...)` directly; migrating production modules first and explicitly separating allocator-internal tests keeps D04 honest.

---

### Task G1: Formal EBNF Grammar Synced to `laras_to_tac.laras`

**Files:**
- Modify: `docs/spec/Laras_Language_Specification.md` (add formal EBNF section covering all 18 `parse_*` entry points)
- Read (ground truth): `compiler/ir/laras_to_tac.laras` (`parse_swift_interp_text:895`, `parse_fstring:956`, `parse_call:1041`, `parse_service:1161`, `parse_list_method:1314`, `parse_expr:1372`, `parse_result_match:2030`, `parse_block:2179`, `parse_enum_match:2401`, `parse_parallel:2599`, `parse_destructure_pattern:2881`, `parse_match_statement:2929`, `parse_print_statement:2942`, `parse_return_statement:3035`, `parse_if_statement:3066`, `parse_for_statement:3139`, `parse_while_statement:3222`, `parse_statements:3257`)

**Interfaces:**
- Produces: One authoritative EBNF table where every rule carries:
  - Status tag: `implemented (G2/HEAD)`, `proposed`, or `deferred`
  - Parser anchor: exact `fn parse_*` name in `compiler/ir/laras_to_tac.laras`
  - Declarative preference note (e.g. `Project(...)` uses constructor syntax, not a dedicated manifest grammar).

- [ ] **Step 1: Audit each of the 18 `parse_*` functions and record exact accepted tokens, delimiters, and error codes (`LARAS_*`)**
- [ ] **Step 2: Write formal EBNF productions in `docs/spec/Laras_Language_Specification.md`**
  - Cover: Module/Imports, Declarations (`fn`, `pub fn`, `const`, `struct`, `enum`), Statements (`binding`, `assign`, `if/elif/else`, `while`, `for`, `match` result/enum, `return`, `break`, `continue`, `print`, `parallel`, `destructure`), Expressions (precedence 1–9, calls with positional/labeled/shorthand A02, `as`, indexing, field/method calls, `f"..."` and `\(...)`).
- [ ] **Step 3: Cross-check every EBNF rule against `compiler/frontend/tokens.laras` and `laras_to_tac.laras` (zero undocumented productions, zero phantom keywords)**
- [ ] **Step 4: Commit `docs(spec): add formal EBNF grammar synced to laras_to_tac parser (G1)`**

---

### Task G2: Syntax Interaction Test Matrix (Positive & Negative)

**Files:**
- Create: `compiler/laras_native/syntax_matrix_verify.laras` (positive interactions compiled & executed on `-O0` and `-O2`)
- Create: `tools/verify/syntax_matrix_negative.sh` (small runner checking exact `LARAS_*` error codes on invalid combinations)

**Interfaces:**
- Consumes: G1 EBNF productions and A02 `parse_call` from T03 (`8a9d6db`).
- Produces: Executable proof across key pairwise syntax combinations.

- [ ] **Step 1: Write positive matrix in `compiler/laras_native/syntax_matrix_verify.laras`**
  - `call × labeled × shorthand × effect`: `pack(ticket: mark(2), owner)` evaluates left-to-right and binds correctly.
  - `precedence × short-circuit × trap guard`: `false and (1 / 0 == 0)` does not trap; `true or (1 / 0 == 0)` does not trap.
  - `as cast × arithmetic × comparison`: `(x as u64) + 1 == 6`.
  - `match (Result/enum) × early return × loop`: `return` inside `match` inside `while`/`for` returns exact value and preserves state.
  - `f-string / \(expr) × call × arithmetic`: interpolation with nested expression matches expected string.
  - `nested blocks × shadowing × mut assignment`: inner binding does not corrupt outer binding.
  - `destructure × tuple/record × expression`.
- [ ] **Step 2: Run positive matrix on both `-O0` and `-O2` and assert identical output + exit 0**
- [ ] **Step 3: Write and run negative matrix checking exact rejection codes**
  - Bare non-matching expression after label → `LARAS_81`
  - Duplicate label → `LARAS_81`
  - Unknown label → `LARAS_81`
  - Trailing statement after `break`/`continue`/`return` → rejected
  - Assign to immutable binding → `LARAS_49`
  - Invalid `Project(...)` with I/O call → rejected by `manifest_value`
- [ ] **Step 4: Commit `test(syntax): add pairwise syntax interaction positive and negative matrix (G2)`**

---

### Task G3: Inventory & Audit `compiler/std/` (97 files) and `library/` (96 files)

**Files:**
- Create: `docs/reference/STDLIB_ERGONOMICS_AUDIT.md` (single compact audit table — no duplicated matrices)
- Inspect: `compiler/std/*.laras` (97 files) and `library/**/*.laras` (96 files)

**Interfaces:**
- Consumes: `docs/spec/Laras_API_Guidelines.md` (A09 rules) and `compiler/driver/policy_check.laras` (T02 `170d528`).
- Produces: Categorized findings list:
  - Category A: naming violations (`NAME_ABBR`, inconsistent verbs `get`/`lookup`/`find`/`is_`/`has_`)
  - Category B: inconsistent error/return contracts (sentinel `0` vs `Result`)
  - Category C: direct `linux.alloc(` / `pace.` outside allocator internals (D04 inventory)
  - Category D: missing/stale `##` / `#!` doc comments or unit suffixes (`_ms`, `_bytes`, `_rem`)

- [ ] **Step 1: Run read-only scan across `compiler/std/` and `library/` using `git grep` and `policy_check` rules**
- [ ] **Step 2: Group results by module family (collections, alloc/gpmdi, text/encoding, io/fs/net, crypto/hash, math/decimal, web/ui, verify tests)**
- [ ] **Step 3: Mark each finding as `safe non-breaking`, `needs caller migration`, or `external/ABI exempt`**
- [ ] **Step 4: Commit `docs(stdlib): record ergonomics and D04 audit across compiler/std and library (G3)`**

---

### Task G4: Align High-Value Ergonomics in `library/` & `compiler/std/` (Non-Breaking First)

**Files:**
- Modify: prioritized production modules identified by G3 (starting with `library/` public APIs and `compiler/std/` core utilities; one module family per sub-step)
- Test: existing `*_verify.laras` tests for every touched module family + `tools/lsp/naming_parity_verify.laras`

**Interfaces:**
- Consumes: G3 prioritized list.
- Produces: Consistent `##` docs, full-word parameter names, explicit units (`_bytes`, `_ms`, `_count`), and zero broken callers.

- [ ] **Step 1: Fix Category A/D issues in `library/alloc/` and core collections first (preserve all public behavior)**
- [ ] **Step 2: Fix Category A/D issues in `compiler/std/` production modules (skip ABI/external names)**
- [ ] **Step 3: Re-run affected `*_verify.laras` tests + `G2 == G3` compiler check if any imported compiler module changed**
- [ ] **Step 4: Commit per clean module family (no unrelated bulk diffs)**

---

### Task G5: Enforce D04 (`gpmdi`-Only) Gate on `compiler/std/` & `library/`

**Files:**
- Modify: any non-exempt production module in `library/` or `compiler/std/` calling `linux.alloc(` or `pace.` directly (start with `library/alloc/owned.laras` and `compiler/std/fmt_verify.laras` cited in DX 1.0)
- Test: affected `*_verify.laras` + negative check ensuring `git grep -n "linux\.alloc(" library/` returns only allocator internals / `allow: raw_alloc`

- [ ] **Step 1: Migrate `library/alloc/owned.laras` from direct `pace.` to `gpmdi`**
- [ ] **Step 2: Migrate `compiler/std/fmt_verify.laras` (and next batch of `*_verify.laras` in dependency order) from `linux.alloc(` to `gpmdi`**
- [ ] **Step 3: Run each migrated `*_verify.laras` on `laras-native` and confirm `PASS` + clean store release**
- [ ] **Step 4: Verify `G2 == G3` byte identity for `/tmp/laras-v3-dir/laras-native`**
- [ ] **Step 5: Commit `refactor(alloc): migrate direct pace/linux.alloc consumers in std and library to gpmdi (G5)`**

---

## Execution Order & Gate

Run in order **G1 → G2 → G3 → G4 → G5**. Keep **T06–T09** parked until the user explicitly resumes them. Before closing, run `git diff --check`, confirm zero leftover `.laras-cache/` or temp files, and confirm `G2 == G3` parity if compiler code was touched.
