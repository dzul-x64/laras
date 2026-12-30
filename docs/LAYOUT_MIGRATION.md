# B09 Layout Migration Map

The left column records the original layout. Follow the target path for completed moves.

## Compiler (`compiler/`)

| Current path | Target path | Consumer / Producer | Status |
|---|---|---|---|
| `compiler/frontend/main.laras` | `compiler/frontend/main.laras` | Future unified frontend | KEEP (target slot) |
| `compiler/e2/selfhost/tokens.laras` | `compiler/frontend/tokens.laras` | `bootstrap/native/stage-compiler.sh` | DONE |
| `compiler/e2/selfhost/lexer.laras` | `compiler/frontend/lexer.laras` | `bootstrap/native/stage-compiler.sh` | DONE |
| `compiler/e2/selfhost/consts.laras` | `compiler/frontend/consts.laras` | `bootstrap/native/stage-compiler.sh` | DONE |
| `compiler/e2/selfhost/diag.laras` | `compiler/diagnostics/diag.laras` | `bootstrap/native/stage-compiler.sh` | DONE |
| `compiler/typed_ir/rules.laras` | `compiler/semantic/rules.laras` | `stage-compiler.sh`, `proof_checker` | DONE |
| `compiler/typed_ir/effects.laras` | `compiler/semantic/effects.laras` | `typed_ir/main.laras` | DONE |
| `compiler/typed_ir/traits.laras` | `compiler/semantic/traits.laras` | `typed_ir/main.laras` | DONE |
| `compiler/typed_ir/const_eval.laras` | `compiler/semantic/const_eval.laras` | `typed_ir/main.laras` | DONE |
| `compiler/typed_ir/target_select.laras` | `compiler/semantic/target_select.laras` | `typed_ir/main.laras` | DONE |
| `compiler/typed_ir/source_graph.laras` | `compiler/semantic/source_graph.laras` | `stage-compiler.sh`, `install-linux.sh` | DONE |
| `compiler/typed_ir/diagnostics.laras` | `compiler/diagnostics/diagnostics.laras` | `stage-compiler.sh`, `install-linux.sh` | DONE |
| `compiler/typed_ir/tac.laras` | `compiler/ir/tac.laras` | `stage-compiler.sh`, `install-linux.sh` | DONE |
| `compiler/laras_native/laras_to_tac.laras` | `compiler/ir/laras_to_tac.laras` | `stage-compiler.sh`, `install-linux.sh` | DONE |
| `compiler/laras_native/tac_x64.laras` | `compiler/backend/tac_x64.laras` | `stage-compiler.sh` | DONE |
| `compiler/laras_native/host_x64.laras` | `compiler/backend/host_x64.laras` | `stage-compiler.sh` | DONE |
| `compiler/laras_native/native_image.laras` | `compiler/backend/native_image.laras` | `stage-compiler.sh` | DONE |
| `compiler/laras_native/native_cc.laras` | `compiler/driver/native_cc.laras` | `stage-compiler.sh` | DONE |
| `compiler/laras_cli/laras.laras` | `compiler/driver/laras.laras` | `install-linux.sh`, `recover-linux.sh` | DONE |

## Library (`library/`)

| Current path | Target path | Status / Notes |
|---|---|---|
| `compiler/std/core.laras` | `library/core/core.laras` | DONE — Pure core primitives |
| `compiler/std/pace.laras`, `pace_coord.laras`, `owned.laras` | `library/alloc/` | DONE — PACE allocator and owned buffers |
| Remaining public `compiler/std/*.laras` modules | `library/std/` | DONE — Keep `tls.laras` optional per `docs/B08_FEATURE_STATUS.md`; `*_verify.laras` fixtures stay in `compiler/std/` |

## Tooling (`tooling/`)

| Current path | Target path | Status / Notes |
|---|---|---|
| `compiler/laras_lsp/main.laras`, `editor.laras` | `tooling/lsp/` | DONE — Active LSP server |
| `compiler/proof_checker/kernel.laras`, `main.laras` | `tooling/verify/` | DONE — Native proof checker |
| `tools/verify_std.py` | `laras verify std` (native CLI) | DONE — Retired after `PATH=/nonexistent laras verify std` (55 checks, `rc=0`) |
| `tools/bench_laras.py` | `laras bench` (native CLI) | DONE — Retired after `PATH=/nonexistent laras bench examples/business_sim/main.laras` (`runs=5`, `rc=0`) |
| `tools/verify_http.py` | `playground/inventory` HTTP + `compiler/std/http_verify.laras` | DONE — Retired after live loopback HTTP parity + 14 parser cases PASS |
| `tools/verify_stage04.py` | `tooling/verify/stage04_verify.laras` | DONE — Retired after native build/run (`rc=0`) + 3 negative compile checks PASS |
| `tools/verify_wasm.py` | `tooling/verify/wasm_emit.laras` (+ external `node`/`bun`) | DONE — Retired after byte-for-byte 90 B match, `node` & `bun` `(45000,42)` PASS |
| `tools/verify_e2.py` | `tooling/verify/main.laras` (`proof_checker`) | DONE — Retired after valid (`rc=0`), false hash (`rc=14`), tab indent (`rc=15`) PASS & arch doc updated |
| `tools/verify_sqlite.py`, `tools/verify_business_sim_e2e.py` | External `sqlite3` CLI (3.55.0) + HTTP E2E | KEEP (verified PASS: ACID, rollback, concurrent race `[201, 409]`) |
| `tools/verify_arm64.py` | `clang -target aarch64-w64-mingw32` | KEEP (cross-compile only; WAIT on non-ARM64 host) |
| `tools/verify_corpus_inventory.py` | Pinned historical references | KEEP (referenced by frozen HOVA/reaudit specs) |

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
