# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Last reviewed baseline: `e122f99` on `laras-independent` (uncommitted Stage 15 pure `compiler/std/ml.laras`, Stage 13 `lldb` launch verification, and binary footprint checks), 2026-12-25.
- **Stage 00 substantially implemented and verified across native Windows x64 (LLVM-MinGW UCRT clang 23.1.8) and WSL Debian (gcc 14.2.0 + x86_64-w64-mingw32-gcc).** Production remains **HOLD**.
- **Stages 01–03, 05 (core), 07 (LSP adaptor), 08, 09 (core), 13 (LLDB smoke), 15 (numeric + ML baseline) & 11/16 core modules verified**: Stage 01 parity (`7/7 PASS`), Stage 02 `core.laras` (`core64: build=0 run=0`), Stage 03 `collections.laras` (`col64: build=0 run=0`), Stage 05 REPL `:vars` + `:type <expr>` (`REPL_S05_RC=0`, `product.py WIN->WIN` exit `0`), Stage 07 isolated JSON-RPC stdio adaptor `tools/laras_lsp.py` (`DIAG_BAD: E1 24 {'line': 0, 'character': 12}`, `DIAG_GOOD: cleared`, `FMT_EDITS: 0`, `LSP_LIFECYCLE: PASS rc=0`; Zed UI extension still open), Stage 08 `money.laras` + `data.laras` (`DATA_WIN: build=0 run=0`, `DATA_LIN_RC=0`), Stage 09 `new`/`lock`/`check`/`build`/`run` (`LOCK_STABLE_HASH=True`, `LOCK_STABLE_MTIME=True`, traversal rejected), Stage 13 `lldb.exe` batch run (`LLDB_RC=0`), Stage 15 `numeric.laras` (`[1,2,3].[4,5,6]==32`) + `ml.laras` (`ML_WIN: build=0 run=0`, `ML_LIN: build=0 run=0`, train/holdout MAE baseline `600` vs linear `0`, `x=6->1400`, zero GUI/GPU bloat: `business_sim.exe` `203776` B, `.elf` `77213` B), Stage 11/16 runnable `examples/business_sim/` (`SIM_CHECK_RC=0`, `SIM_FMT_RC=0`, `SIM_WIN: build=0 run=0`, `SIM_LIN: build=0 run=0`). Host tools available: `zed.exe`, `lldb.exe`; missing on host: `sqlite3`, `qemu-aarch64`, `wasmtime`, `node`, `go`, `rustc`. Remaining full-roadmap work (full typed `slice<u64>`/`[T; N]` element-width lowering, generics/lambdas, REPL `:load`/`:save`/history/completion, cross-OS stdlib, self-hosted `laras-lsp` + Zed UI extension, SQL driver, networking, concurrency, ARM64/macOS/Android/WASM, GUI/embedded, full 12-step Simulator) remains OPEN.
- **E1 silent truncation bug closed fail-closed**: E1 `parse_type` previously discarded the element type of `[T; N]` and `slice<T>`, silently lowering `u64` elements to `u8` (e.g. `45000 -> 200`, REPL `double(300) -> 88`). `bootstrap/E1/src/app/main.laras` now rejects non-`u8` array/slice element types at compile time (`E1 24` / `E1 25`), `compiler/laras_cli/laras.laras` REPL uses explicit scalar `u64` arg slots (`double(300)=600`, `double(15000)=30000`, `double(45000)=90000`), and `bootstrap/C` snapshot pair is regenerated (`G1_C==G2_C==5f9050de...`, `G1_PE==G2_PE==52e80db8...`, `G1_ELF==native1==native2==9952a0be...`, `PAIR: PASS`, `CHAIN: PASS`, `C_BOOTSTRAP: PASS`, `product.py WIN->WIN` exit `0`). Full typed multi-byte array/slice lowering remains future E1/backend work.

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
