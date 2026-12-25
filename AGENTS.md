# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Last reviewed baseline: `db1babf` on `laras-independent` (all 9 native Windows verifiers PASS; self-hosted `laras-lsp` + Zed extension; embedded `-Os` 24 KB demo + HTML5 GUI dashboard; ARM64 PE cross-compile `0xAA64`; 12 pure `compiler/std/*.laras` modules; REPL `:vars`/`:type`/`:save`/`:load`/`:history`/`:complete`), 2026-12-25.
- **Stage 00 substantially implemented and verified across native Windows x64 (LLVM-MinGW UCRT clang 23.1.8) and WSL Debian (gcc 14.2.0 + x86_64-w64-mingw32-gcc).** Production remains **HOLD**.
- **Verified modules & targets**:
  - **Stage 04 (E1 typed `u64` sequences, `67d232e`, `6eec51b`)**: `[u64; N]` (tag `4`) and `slice<[mut] u64>` (tag `7`) lowered in both `emit-c` and native x86-64 ELF; `tools/verify_stage04.py` reports `STAGE04_VERIFY: PASS` (`pos_u64` `rc=42`, `[i64; 4]` -> `E1 24`, `slice<bool>` -> `E1 25`, `--target bogus` rejected). Regenerated `bootstrap/C` snapshot pair (`c_sha256=66135ddc...`, `2408572` B; `PAIR: PASS`, `CHAIN: PASS`, `C_BOOTSTRAP: PASS`, `G1_PE == G2_PE == seed == 8ab1d992...`, `G1_ELF == native1 == native2 == 85ec0af4...`, `HELLO_PE_RUN=PASS`).
  - **Stage 07 (Self-hosted `laras-lsp` + Zed extension, `6b88fc3`)**: `compiler/laras_lsp/main.laras` compiled natively (`laras-lsp.exe` `216576` B, zero Python/Rust); JSON-RPC `initialize` -> `shutdown` -> `exit` `rc=0`, `exit` without `shutdown` `rc=1`. `extensions/zed-laras/{extension.toml,languages/laras/{config.toml,highlights.scm}}` TOML validated.
  - **Stage 14 (WASM + ARM64, `e9ec224`, `760581a`)**: `compiler/std/wasm.laras` + `tools/verify_wasm.py` (`90` B `.wasm`, `WASMTIME: PASS`, `NODE_WASM: PASS`). `tools/verify_arm64.py` links `aarch64-w64-mingw32` PE (`business_sim` `71168` B, `embedded_blink` `68608` B, `machine=0xAA64`); runtime execution = **WAIT** (host `amd64`, no `qemu-aarch64`).
  - **Stage 15 (Embedded + GUI demos, `7d94576`, `db1babf`)**: `examples/embedded_blink/main.laras` + `tools/verify_embed.py` (`EMBED_BLINK: PASS`, `24064` B, `has_float=False`, `rc=0`); `examples/gui_sim/index.html` (`GUI_SIM_JS_CHECK: PASS`).
  - **Stage 04 `Result` match note (`db1babf`)**: `match linux.alloc(64): ok(hm) / err(e)` passes (`STAGE04_POS_RESULT_MATCH: PASS (rc=42)`); user-defined `ok()`/`err()` constructors (`fn f() -> Result<u64, u64>: return err(7)`) remain open (E1 `MAXLBL = 3072` ceiling).
  - **Full 9-verifier suite**: `verify_std`, `verify_stage04`, `verify_sqlite`, `verify_wasm`, `verify_http`, `verify_business_sim_e2e`, `bench_laras`, `verify_embed`, `verify_arm64` — `ALL_9_VERIFIERS: PASS` on native Windows.
  - **Stages 01–03, 05 (`:vars`/`:type`/`:save`/`:load`/`:history`/`:complete`), 06 (`os.laras`), 07 (LSP adaptor + Zed tasks), 08, 09 (core), 13 (LLDB + bench), 15 (numeric + ML baseline + `-Os` 26 KB footprint), 16 (ref `business_sim`)**: `tools/verify_std.py` reports `ALL_CHECKS: PASS` across `business_sim`, all 12 `compiler/std/*.laras` modules (`business`, `collections`, `conc`, `core`, `data`, `http`, `ml`, `money`, `numeric`, `os`, `sql`, `wasm`), and `repl_smoke`. REPL `:save`/`:reset`/`:load`/`:vars` (`c5231e9`), `:history` (`5fd1407`), and `:complete` (`923c598`) all verified. `os.laras` verified (`d4c64ac`, `OS_FMT_RC=0`, `OS_WIN_RUN_RC=0`).
  - **Stage 10 (HTTP/1.1, `f422f34`)**: `compiler/std/http.laras` (`HTTP_FMT_RC=0`, `HTTP_WIN_RUN_RC=0`, `HTTP_LIN_RUN_RC=0`) + `tools/verify_http.py` (`HTTP_SIM: PASS`, `HTTP_TRAVERSAL_GUARD: PASS (400)`, `HTTP_VERIFY: PASS`).
  - **Stage 12 (Structured concurrency, `e1244c3`)**: `compiler/std/conc.laras` (`CONC_FMT_RC=0`, `CONC_WIN_RUN_RC=0`, `CONC_LIN_RUN_RC=0`).
  - **Stage 11 (SQLite transactions, `3fffe8f`)**: `compiler/std/sql.laras` (`SQL_FMT_RC=0`, `SQL_WIN_RUN_RC=0`, `SQL_LIN_RUN_RC=0`) + `tools/verify_sqlite.py` passing on both **Windows `sqlite3` 3.55.0** and **WSL Debian `sqlite3` 3.46.1** (`MAIN_RECONCILE: PASS`, `ROLLBACK_CHECK: PASS`, `CONCURRENT_RACE: PASS (rcs=[0, 1])`).
  - **Stage 14 (WASM, `e9ec224`)**: `compiler/std/wasm.laras` (`WASM_FMT_RC=0`, `check=0`) + `tools/verify_wasm.py` (`90` B `.wasm`) executed in **both** `wasmtime 52.0.1` (`WASMTIME: PASS`) and `node v26.15.1` (`NODE_WASM: PASS`).
  - **Stage 13 (Bench/profiler)**: `tools/bench_laras.py` native Windows (`laras.exe` `188928` B, `--version` `6.37 ms`, `fmt --check` `6.99 ms`, `check` `18.65 ms`, `build` cold `1486.82 ms`, `business_sim.exe` `203776` B, run `9.83 ms`, `BENCH_LARAS: PASS`).
  - **Stage 16 (12-step E2E verifier, `90367cd`)**: `tools/verify_business_sim_e2e.py` passing on native Windows (`E2E_MAIN_REOPEN: PASS (0|shipped|45000|45000)`, `E2E_ROLLBACK: PASS (stock=3, debit=credit=0)`, `E2E_CONCURRENT_RACE: PASS (codes=[201, 409], debit=credit=15000)`, `BUSINESS_SIM_12STEP_E2E: PASS`). WSL run stopped at user request due to hung VM.
  - **Host tools available**: Windows: `sqlite3` (3.55.0), `wasmtime` (52.0.1), `node` (v26.15.1), `go` (1.27.5), `rustc`/`cargo` (1.101.0), `lldb.exe`, `zed.exe`. WSL Debian (currently stopped/hung at `WslService` level): `sqlite3` (3.46.1), `libsqlite3-dev`, `aarch64-linux-gnu-gcc`; `qemu-user` unpack failed.
  - **Remaining open roadmap work**: full generics/lambdas/match/`Result` ergonomics (Stage 04), REPL `:load`/`:save`/history/completion (Stage 05), cross-OS stdlib (Stage 06), self-hosted `laras-lsp` + Zed UI extension (Stage 07), HTTP/WebSocket networking (Stage 10), structured concurrency (Stage 12), profiler (Stage 13), Linux ARM64 execution once `qemu-user` works + macOS/Android (Stage 14), GUI/embedded (Stage 15), full 12-step multi-client Simulator (Stage 16).

### Verified Stage 00 progress

| Priority | Finding | Status & concrete evidence |
|---|---|---|
| 1 | F01 | **FIXED & VERIFIED (core)**: Handle/identity alias guard (`OP_CHECK_ALIAS`, Win32 volume+fileID & POSIX `st_dev`+`st_ino`), unique per-run staging (`OP_UNIQUE_ID`) in TEMP for `.c`/`.meta.json` and in dest dir for `.tmp`, `OP_REPLACE_IF_DIFF` atomic publication, `cmd_run` unique temp exe. `product.py` all 5 alias checks `MATCH` on both Windows native and Linux native. Case-alias, dir-dest, space+Unicode path build, clean sibling dir, and edit-rebuild (exit 7) passed. |
| 2 | F02 | **FIXED & VERIFIED (false-proof stop)**: `cmd_vcgen` now runs real `E1 check` first, uses exact keyword+delimiter matching, evaluates only proven closed integer/bool literals, marks symbolic/unsupported obligations as `UNSUPPORTED` and exits non-zero. `contra.laras` rejected consistently with `check` (`E1 16 00036`/`00035`); `ensures 1 == 2` rejected; clean `main()` passes. Full symbolic/loop VC discharge remains future work. |
| 3 | F03 | **FIXED & VERIFIED (pipe + PTY Ctrl+C)**: `repl_eval_and`/`repl_eval_or` short-circuit via `G_REPL_NO_EXEC` (skips traps and function-body execution while still parsing & typechecking RHS); `repl_eval_cmp` checks type compatibility. Added `OP_READ_BYTE` (`414`) without `EINTR` retry so Ctrl+C cancels immediately without dropping the next character. Real PTY Ctrl+C test passed (`PTY_CTRL_C: PASS`: `input cancelled\r\n>>> `, `6 * 7` -> `42`, `keep + 2` -> `42`, exit `0`). |
| 4 | F06 | **FIXED (CLI/manifest/map)**: All 54 historical Rust paths hashed from `c2be7387` (`MISSING=0`, `RS_FILES_IN_HEAD=0`). `run_cli` rejects unknown flags, extra positional args, and non-exact `--target` strings. `cmd_explain` exits 1 on unknown codes. `manifest_discover_and_parse` rejects `..` traversal. `cmd_fmt` handles escaped quotes and passes idempotent `--check`. |
| 5 | F04 | **FIXED & VERIFIED (4 host/target paths)**: `bootstrap.ps1` now runs a real native Windows PE chain `seed.exe -> G1.exe -> G2.exe` (`G1_C == G2_C == 04ff18e2...`, `G1_PE == G2_PE == b70e84af...`, `G1_ELF == G2_ELF == 4b81103d...`, `hello.exe` runs `Hello, LARAS!`). Windows->Linux ELF (`f799c395...`) executed exit 42 in WSL Debian. Linux native `bootstrap.sh` passed (`4b81103d...`) and `product.py linux-x64` exit 0. Linux->Windows PE (`67e454c6...`) executed exit 42 on native Windows. |
| 6 | F05 | **FIXED (determinism & no-rewrite)**: Staging PE `.c` in a unique private dir with constant basename `module.c` eliminated MinGW COFF `.file` UID non-determinism. `product.py` now reports `stable artifact MATCH` and exit `0` across ALL three probe runs (`WIN->WIN`, `LIN->LIN`, `LIN->WIN`). Cold PE determinism across two dirs and identical `laras lock` mtime preservation passed. Full I/O syscall trace measurement still pending. |
| 7 | F07 | **FIXED & VERIFIED (backup + refreshed dual archives)**: Full git ref bundle verified outside repo (`laras-all-refs-d2ec192.bundle`, 31 refs incl. stash). Rebuilt and clean-extract verified both archives with E1 `parse_type` guard, REPL `double(300)=600`, `:vars`, `:type 1 / 0 -> u64`, and `compiler/std/` in space+Unicode paths with zero checkout/env overrides: `laras-0.9.0-alpha.1-windows-x64.zip` (`217162` B, `WIN_CLEAN_EXTRACT: PASS`) and `laras-0.9.0-alpha.1-linux-x64.tar.gz` (`LIN_CLEAN_EXTRACT: PASS`, `laras` `97192` B), with refreshed `SHA256SUMS.txt`. Authorized redundant-ref cleanup not executed (no deletion authorization). |

### Next exact actions
1. Optional hardening for Stage 00: run full `strace`/ETW I/O syscall trace once installed (F05), and clean up redundant remote/local refs only after explicit authorization (F07).
2. Continue sequentially from Stage 04 (language ergonomics: generics/lambdas/exhaustive match/Result propagation) through Stages 05–15 and Stage 16 Business Simulator.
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
