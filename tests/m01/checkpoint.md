# M01 / PO-01 Checkpoint

**Date:** 2026-12-19  
**Base HEAD:** `8a578/8a5a96cedf1925fbfa2cbfce4b637042c8612c7c` (`8a5a96cedf1925fbfa2cbfce4b637042c8612c7c`)  
**Status:** **PASS** (bounded M01 core grammar subset)  
**Assurance label:** experimental (PO-01 stage only; not yet composed into M08 end-to-end certificate)  
**Next milestone:** **M02 / PO-02** (typed source evaluator, unique binding identities, contextual inference, definite initialisation, effect order)

## Roles Actually Executed
- **Neon Medium** (orchestrator / implementer): `formal/` Lean 4.37.1 PO-01 spec & proofs, `compiler/` Rust 1.100.1 `no_std`+`alloc` frontend + CLI, `tools/replay_m01.sh`, `docs/ledger.md`.
- **Helium Medium** (`Gemini Helium (Medium)` subagent):
  - Independent Oracle Author (`89dc5625-8d28-4db8-a128-3fc2739a84d4`): froze 28 acceptance fixtures (8 positive, 20 negative) with exact SHA-256 digests in `tests/m01/helium_fixtures/manifest.md`.
  - Independent Reviewer (`58b16530-14c9-4abf-84b2-5cdd01d66c26`): **Overall Verdict: PASS**, zero blockers, 3/3 mutation controls caught, 4 non-blocking residual risks documented below.

## Verification Evidence
- `./tools/replay_m01.sh` → `M01 replay OK (positive=8 negative=20)`
  - `fixtures_verified=28` (exact SHA-256 match against `manifest.md`)
  - Lean `formal/`: `Build completed successfully (22 jobs)`, `lean_hygiene=OK` (zero `sorry`/`admit`/`axiom`/`partial`/`unsafe`/`native_decide`)
  - `#print axioms` on 10 root theorems: `[propext, Classical.choice, Quot.sound]` only
  - Rust `compiler/`: `cargo test --locked` → `5 passed; 0 failed`; `cargo tree --locked` → `rust_external_deps=0`
  - Differential Lean vs Rust on all 8 positive fixtures: identical canonical AST fingerprints, formatter round-trip, and idempotence (`fmt(fmt(x)) == fmt(x)`)
  - Differential Lean vs Rust on all 20 negative fixtures: all rejected with matching failure classes (`LEX_INDENT`, `LEX_LITERAL`, `PARSE_BLOCK`, `PARSE_AMBIG`, `PARSE_SYNTAX`)
- Helium Medium mutation controls in `/tmp/m01-review/`:
  1. Break tab-indent rejection (`lexer.rs`) → caught by `negative/01_tab_indent.laras`
  2. Break label vs uninit-decl (`parser.rs`) → caught by `positive/04_labels_and_jumps.laras`
  3. Break formatter indent (`formatter.rs`, `4 -> 2`) → caught by `positive/01_decls_and_consts.laras`

## Self-Assessment (Contract Section 6)
- **Strongest plausible counterexample**: Universal `format_roundtrip` for all `wfModule m = true` is not yet proved inductively in Lean (only conditionally in `format_idempotent_of_roundtrip`, dynamically verified on all fixtures, and witnessed on `smallWitnessTokens`).
- **Untested assumption**: Formatter currently drops `#` comments (lexer preserves them in `LexOutput.comments` with exact spans, but `format_module` does not re-emit them yet).
- **Alternative explanation for passing result**: Shared design between Lean and Rust parsers could share an unexamined edge case; mitigated by Helium's independent fixtures authored before implementation.
- **Impact on callers**: `laras` CLI exposes `check-syntax`, `ast`, and `fmt [--check]`.
- **Refuting command**: `./tools/replay_m01.sh`.

## Non-Blocking Residual Risks (from Helium Medium Review)
1. `Source.format_idempotent_of_roundtrip` assumes `parseSource (formatModule m) = .ok m`.
2. `neg_*_rejected` and `label_vs_uninit_decl_distinct` verify concrete inputs rather than universally quantified grammars.
3. Formatter does not yet re-emit comments collected by the lexer.
4. Lean parser uses finite fuel (`ts.length * 16 + 64`) for structural termination.

## Next Executable Action
Proceed to **M02 / PO-02**: typed source evaluator, unique binding identities, contextual inference, lossless common types, checked conversions, control flow, definite initialisation, and effect order.
