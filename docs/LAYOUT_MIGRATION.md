# B09 Layout Migration Map

Authoritative source-to-target mapping before executing any directory move (`tested replacement before removal`). No existing path has been removed yet.

## Compiler (`compiler/`)

| Current path | Target path | Consumer / Producer | Status |
|---|---|---|---|
| `compiler/frontend/main.laras` | `compiler/frontend/main.laras` | Future unified frontend | KEEP (target slot) |
| `compiler/e2/selfhost/tokens.laras` | `compiler/frontend/tokens.laras` | `bootstrap/native/stage-compiler.sh` | DONE |
| `compiler/e2/selfhost/lexer.laras` | `compiler/frontend/lexer.laras` | `bootstrap/native/stage-compiler.sh` | DONE |
| `compiler/e2/selfhost/consts.laras` | `compiler/frontend/consts.laras` | `bootstrap/native/stage-compiler.sh` | DONE |
| `compiler/e2/selfhost/diag.laras` | `compiler/diagnostics/diag.laras` | `bootstrap/native/stage-compiler.sh` | DONE |
| `compiler/typed_ir/rules.laras` | `compiler/semantic/rules.laras` | `stage-compiler.sh`, `proof_checker` | PLANNED (kept for sibling imports) |
| `compiler/typed_ir/effects.laras` | `compiler/semantic/effects.laras` | `typed_ir/main.laras` | PLANNED |
| `compiler/typed_ir/traits.laras` | `compiler/semantic/traits.laras` | `typed_ir/main.laras` | PLANNED |
| `compiler/typed_ir/const_eval.laras` | `compiler/semantic/const_eval.laras` | `typed_ir/main.laras` | PLANNED |
| `compiler/typed_ir/target_select.laras` | `compiler/semantic/target_select.laras` | `typed_ir/main.laras` | PLANNED |
| `compiler/typed_ir/source_graph.laras` | `compiler/semantic/source_graph.laras` | `stage-compiler.sh`, `install-linux.sh` | DONE |
| `compiler/typed_ir/diagnostics.laras` | `compiler/diagnostics/diagnostics.laras` | `stage-compiler.sh`, `install-linux.sh` | DONE |
| `compiler/typed_ir/tac.laras` | `compiler/ir/tac.laras` | `stage-compiler.sh`, `install-linux.sh` | PLANNED (kept for sibling imports) |
| `compiler/laras_native/laras_to_tac.laras` | `compiler/ir/laras_to_tac.laras` | `stage-compiler.sh`, `install-linux.sh` | DONE |
| `compiler/laras_native/tac_x64.laras` | `compiler/backend/tac_x64.laras` | `stage-compiler.sh` | DONE |
| `compiler/laras_native/host_x64.laras` | `compiler/backend/host_x64.laras` | `stage-compiler.sh` | DONE |
| `compiler/laras_native/native_image.laras` | `compiler/backend/native_image.laras` | `stage-compiler.sh` | DONE |
| `compiler/laras_native/native_cc.laras` | `compiler/driver/native_cc.laras` | `stage-compiler.sh` | DONE |
| `compiler/laras_cli/laras.laras` | `compiler/driver/laras.laras` | `install-linux.sh`, `recover-linux.sh` | PLANNED |

## Library (`library/`)

| Current path | Target path | Notes |
|---|---|---|
| `compiler/std/core.laras` | `library/core/core.laras` | Pure core primitives |
| `compiler/std/pace.laras`, `pace_coord.laras`, `owned.laras` | `library/alloc/` | PACE allocator and owned buffers |
| Remaining 44 public `compiler/std/*.laras` modules | `library/std/` | Keep `tls.laras` optional per `docs/B08_FEATURE_STATUS.md` |

## Tooling (`tooling/`)

| Current path | Target path | Notes |
|---|---|---|
| `compiler/laras_lsp/main.laras`, `editor.laras` | `tooling/lsp/` | Active LSP server |
| `compiler/proof_checker/kernel.laras`, `main.laras` | `tooling/verify/` | Native proof checker (`fnv1a_64` fixed) |
| `tools/*.py` | `tooling/verify/` (native replacements) | Retire only after parity + replay |

## Retained directories

- `bootstrap/` (recovery & install scripts)
- `extensions/zed-laras/` (Zed editor adapter; interactive UI test deferred)
- `examples/` (including `examples/cvn_mean/`)
- `playground/inventory/`
- `docs/`

## Preconditions before moving files

1. Complete `B06` active source migration & `B07` `cmd_vcgen` migration to frontend obligation identity.
2. Update `bootstrap/native/stage-compiler.sh`, `install-linux.sh`, `recover-linux.sh` (note line 18 wildcard `cp "$src"/e2/selfhost/*.laras`), and `regenerate.sh` atomically with each move.
3. Verify G2==G3 fixed point, `verify std`, `verify lsp`, `packaging.py`, and `examples/cvn_mean/` after each move before removing old paths.
