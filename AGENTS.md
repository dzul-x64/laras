# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Reviewed product `29b01e9` on `laras-independent` (fixes `9f937d1`, `d610cbb`, `1bebe71`, `f78efb7`, `f196894`, `d1f7307`, `c8ec562`, `fdac4a6`, `a81b9cf`, `4a138d6`, `697c771`, `6f05ca4`, `29b01e9` on top of `cce0833`). **Production remains HOLD.** L6 is the goal; no cumulative level is self-certified DONE by this note.
- **AUD.F01 (`29b01e9`, verified 3 platforms, pending independent replay)**: Expanded `compiler/e2/selfhost/{tokens.laras,main.laras}` so `G2` parity reached **`22/22` positives** (`p00`–`p20` + `imports/main`, exact rc & stdout incl. `p15` closures `.filter().map().sum()`) and **`14/14` real negative rejections** (`n01`–`n14`, all `art=False` — incl. `n05`/`n07` undefined ident, `n08` non-exhaustive match, `n09` `ensures`, `n10` `requires`, `n11` uncaptured closure var, `n13` local slice escape, `n14` false `ensures`). Added `const`, `slice<T>` params, bitwise ops (`<<`, `>>`, `&`, `|`, `^`), `as u64` widening, `[u8; N]` arrays, standalone fn call statements, and `fn_slice`, enabling self-hosted `G2` to compile and execute **`examples/business_sim/main.laras`** and **`12/12` `compiler/std/*.laras` modules** (renamed local `ok` -> `is_ok` in `sql.laras`) directly to C11 (`run_rc=0`). Raised `compiler/e2/main.laras` arena to 768 KB (`SRC_CAP=98304`, `TOK_MAX=20480`, `SYM_MAX=512`, `l_fs_buf[131072]`, `E2_VERIFY: PASS 47/47`). Verified 6-gen × 3-platform byte-identical `G2 == G3` SHA-256 `db878068d409b8725a0f2f2366639a10a975bc8a15b6933b568ac0ff530eb378` (62563 bytes) on Windows x64, Linux x64, and Linux AArch64 (`qemu-aarch64`).
- **AUD.F02 (partial, `a81b9cf` + `4a138d6`, verified Win x64 clean cwd)**: Bound `compiler/laras_cli/laras.laras` `check`/`build`/`run` directly to `LARAS_E2` / sibling `e2(.exe)` without requiring `LARAS_E1` or `LARAS_SYSROOT`, and updated `tools/laras_lsp.py` to parse `E2_ERR <code> <line>:<col>` diagnostics (0-indexed LSP range). Verified with `LARAS_E1`/`LARAS_SYSROOT` unset: CLI `check p12.laras` (`CHECK: OK`), `check n03.laras` (`E2_ERR 41 3:5`), `run p12.laras` (`10000/some(0)/some(9999)/49995000`), `run n03.laras` (`E2_ERR 41 3:5`); LSP `didOpen p12.laras` (`diagnostics: []`) & `n03.laras` (`code: "E2_ERR 41"`, `range: 2:4..2:5`); disposable diagnostic mutation test (`41` -> `49` -> `41` rollback) propagated identically across `e2`, CLI, and LSP (`F02_DISPOSABLE_PROPAGATION: PASS`). REPL rejects `x := 1; x = 2` via its own evaluator (`ERROR [IMMUT_ASSIGN]`, not yet delegating to E2).
- **AUD.F03 (diagnostic classification, `9f937d1`, verified Win x64 & Linux x64)**: `compiler/e2/main.laras` emits explicit non-colliding IO error diagnostics (`E2_ERR 95 0:0` missing/unreadable input `rc=3`, `E2_ERR 96 0:0` output write failure `rc=4`, `E2_ERR 97 0:0` overlong input `rc=3`). `tools/verify_e2.py` strictly enforces exact `rc`, `artifact=False`, exact `E2_ERR <code> <line>:<col>`, crash/timeout separation, and `missing_input` IO control -> **`47/47 PASS`** on native Windows x64 and Linux x64 (`fd 3` closed).
- **AUD.F04 (typed constant width checks, `9f937d1`, verified Win x64 & Linux x64)**: Constant folding for `+`, `-`, `*`, `/`, `%`, `<<`, `>>`, `|`, `&` in `parse_mul`/`parse_add` and `u8` range checking on bindings & assignments. Verified `0`, `255`, `254+1` valid and `255+1`, `128*2`, `x = 256`, `0-1` rejected with `E2_ERR 40` at exact span on both hosts.
- **AUD.F05 (path handling / fd 3, `9f937d1`, verified Win x64 & Linux x64)**: `read_src` and `read_mod_append` use `linux.open_path` (`AT_FDCWD`) + overlong-source guard (`E2_ERR 97`). Verified `47/47 PASS` on Linux x64 with `fd 3` explicitly closed, including nested spaced directory with sibling `import prices` from an unrelated cwd.
- **AUD.F08 (partial, `d610cbb`, verified 3 platforms)**: Replaced all byte-encoded keyword comparisons in `compiler/e2/selfhost/tokens.laras` with readable `word_eq(src, start, length, "...")` string literals.
- **Open (not self-certified)**: `AUD.F02` (removing `build_cli.py` C injection via explicit platform linkage, binding REPL and native `laras-lsp` `didOpen`/`didChange` diagnostics to E2, and disposable-diagnostic propagation test), `AUD.F06` (reusable generic `List`/`Set`/`Map` with user types in Laras), `AUD.F07` (replacing operational Python consumers with standalone Laras binaries), `AUD.F08` (migrating packed ASCII constants in `compiler/e2/main.laras`), plus `AUD.F01` / `S00.F01–07` / `L0–L6` independent replay.
- **Next exact action**: Wire `AUD.F02` remaining pieces (`laras-lsp` `didOpen`/`didChange` diagnostics via `e2 check`, REPL E2 check, and removing `build_cli.py` C injection once E2 emits CLI directly) or migrate packed ASCII constants (`AUD.F08`).
<!-- progress:end -->

## Delivery sequence

| Stages | Outcome |
|---|---|
| 00 | Resolve all seven findings under the frozen contracts. |
| 01–04 | Shared semantics, core and allocation, collections, language ergonomics. |
| 05–08 | Advanced REPL, standard library, laras-lsp and Zed integration, application data. |
| 09–12 | Packages, networking, transactional applications and structured concurrency. |
| 13–15 | Developer tools, additional targets, GUI, scientific computing, ML and embedded demonstrations. |
| 16 | One Business Simulator from initial stock to reconciled ledger across clients. |

## Operating rules

1. Gemini Helium Medium works alone. Use the external execution kit. Read START.md, authority/Laras_Philosophy.md v10 and authority/Laras_Roadmap.md v5. Follow 00.md, 01-15.md, 16.md and REPORT.md as applicable. Those paths are relative to the extracted kit. This summary cannot waive any criterion.
2. Preserve one semantic authority, explicit costs, deterministic resource cleanup, no mandatory GC, no Rust dependency in the product, and no MSVC or WSL requirement on native Windows. WSL Debian may exercise Linux only. Prefer the smallest implementation that satisfies the contract.
3. Implement through real product entry points. Require relevant positive and negative observations. Never count a missing tool, unexpected error, cached binary, skipped case, README assertion, or exit zero by itself as success. A format header does not establish execution. Unknown evidence never permits removal of a safety guard.
4. Continue through recoverable failures. When a prerequisite is unavailable, record WAIT and advance independent work. Keep one private ledger and NEXT.md outside the repository. Resume from the last relevant evidence. No recursive verification, evaluator project or full audit after unrelated changes.
5. Protect user changes and existing instructions. Never reset, force-push, publish, or delete remote work without applicable authorization and required safeguards. Keep production qualification separate.
6. In the repository copy only, refresh the marked progress block at durable handoffs or stage transitions when status changes. Record the reviewed product SHA, closed items with concise evidence, remaining risks and one exact next action. Do not point to the commit containing this update as its own evidence. Keep local paths, secrets and logs private. Never rewrite this file on ordinary builds or use it as a substitute for proof.
7. If the checkout is newer, reconcile only changed claims. Never overwrite newer progress with this template. If the kit is missing, preserve this focus, recover the exact contracts from the authorized workspace and leave unverifiable claims open.
