# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Reviewed product `8d6fe62` + verified **zero-temp-file in-memory stdin LSP frontend (`e2 check -` + `OP_RUN_STDIN_CAPTURE=417` + `OP_READ_CAPTURE=418`)** on both Windows x64 & Linux x64. **Production remains HOLD.** Local self-run evidence only; no independent reviewer promotion or blanket compiler correctness claim.
- **Closed & verified locally (Windows x64 & Linux x64 / WSL Debian)**:
  - **S15 zero-temp-file stdin LSP frontend (this batch)**:
    - `compiler/e2/selfhost/preamble.laras`: `l_fs_read` accepts `"-"` to read source from `stdin` (bounded `262143` bytes, `E2_ERR 97` on overflow). Cross-platform fixpoint `G2.c == G3.c` = **`128223 bytes`**, SHA-256 **`ab281852bc2f39b325d3d8004add7d41d0073e0dc217fccf60bf6721cbde5927`** (Windows & Linux). **`tools/verify_e2.py`**: **`PASS (passed=47 failed=0)`** on both hosts. `e2 check -`: pos `0`, neg `1 (E2_ERR 40)`, overflow `3 (E2_ERR 97)` on both hosts.
    - `compiler/laras_cli/laras_host.c`: added `OP_RUN_STDIN_CAPTURE` (`417`) and `OP_READ_CAPTURE` (`418`) on both Windows (`CreatePipe`/`CreateProcessW`/`CREATE_NO_WINDOW`) and POSIX (`pipe`/`fork`/`dup2`/`O_NONBLOCK`), `5000 ms` timeout (`rc=124`).
    - `compiler/laras_lsp/main.laras`: `check_and_publish` pipes document buffer straight to `e2 check -` and captures diagnostics in memory (**0 temp files**). Verified **Windows (`3/3, new_tmp_files=0, rc=0`)**, **Linux (`0 temp files, rc=0`)**, and strict escape/reopen isolation (`\u0061.laras` `17`, `u0061.laras` `29`, reopen `53`, `stderr_len=0`). Installed `%LOCALAPPDATA%\Laras\bin\{e2.exe,laras-lsp.exe}` updated.
  - **E2 lexer/token decomposition (`8d6fe62`)**: moved `op2_code`/`op1_code` into `compiler/e2/selfhost/tokens.laras`; `verify_stage04.py`: `PASS`; `verify_std.py`: `ALL_CHECKS: PASS`.
  - **Executable Typed IR & obligation core (`8d6fe62`)**: `compiler/typed_ir/main.laras` verified **`TYPED_IR_VERIFY: PASS (25/25)`** on Windows x64 & Linux x64.
  - **S01 modular E2 selfhost (`2a9e7b3`)**: `tokens.laras`, `consts.laras`, `preamble.laras` imported by `main.laras`.
  - **S11 proof checker hardening (`2a9e7b3`)**: `SRC_CAP` `65535 -> 262144`, `invariant`/`decreases` rejected with `PROOF_STATUS: UNKNOWN` (`rc=20`). Verified **Windows `9/9`** and **Linux `4/4`**.
  - **S00 E1 atomic generation publication (`e459696`)**: `SYS_SYMLINKAT=266`, `make_dir_path`, `symlink_at`, `MAXLBL=4096`, `MEM_CAP=98304`, `gen_publish_commit` atomic `<out>.current` symlink swap via one `rename_at`. Fixpoint `G1 == G2 == G3` SHA-256 **`4ca736426565bd46d3525c0689aefb545384f84f6d7505d0a10c6d55c03620db`**. `test_s00_pair.py`: **`PASS (8/8)`**; full `g0..g9` dir fails closed (`rc=94`).
  - **E2 safety & correctness (`e5430b3`, `a534a4e`)**: `helium_corpus/negative/` **6/6** rejected; Windows UTF-8/wide paths **`B_FILE_SAFETY: 9/9`**; Linux `ulimit -f 2`: `rc=4`, `mode=640`, `leaked=0`.
  - **M3–M5 local evidence**: `S09` `native_x64` ELF64 **`6/6`** + Linux-cross-PE32+ on Windows **`6/6`**; `S19` `native_arm64` QEMU **`6/6`**; `HTTP_VERIFY`, `SQLITE_VERIFY` (3.55.0), `WASM_VERIFY`, `BUSINESS_SIM_12STEP_E2E` all **`PASS`**; `97075b1` `formal/` recovered to private scratch (`64` files, `239` theorems); `clean_root2` offline install/uninstall verified; `laras repl` pipe `:quit` verified (`rc=0`, `42`).
- **Remaining multi-session architectural work (honest boundaries)**:
  - Full `compile_unit` statement/expression decomposition into separate lowering/codegen modules (`S01`/`E2.12`).
  - Wiring `compiler/typed_ir/` directly as the lowering authority for E2, REPL, LSP, and `proof_checker` (`S05`–`S08`/`S11`).
  - Pure-Laras `S10` rebuild of the full compiler via `compiler/laras_native/` without C11/Python (`L2`/`L4`/`L5`).
  - External boundaries: live Zed desktop UI capture (`ZED`) and independent 78-row promotion (`L6`).
  - Preserved uncommitted user work in `extensions/zed-laras/` and untracked `uncompressed/`.
- **Next exact action**: Commit `compiler/e2/selfhost/preamble.laras`, `compiler/laras_cli/laras_host.c`, `compiler/laras_lsp/main.laras`, and `AGENTS.md`.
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
