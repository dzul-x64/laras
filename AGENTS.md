# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Reviewed product `e459696` + verified **S01 modular E2 (`tokens`/`consts`/`preamble`/`main`), S11 proof checker (>256 KiB + `invariant`/`decreases` fail-closed `UNKNOWN`), and S15 LSP `\u0061` escape/reopen isolation** on `laras-independent`. **Production remains HOLD.** Local self-run evidence only; no independent reviewer promotion or blanket compiler correctness claim.
- **Closed & verified locally (Windows x64 & Linux x64 / WSL Debian)**:
  - **S01 modular E2 selfhost (this batch)**: extracted `compiler/e2/selfhost/consts.laras` and `compiler/e2/selfhost/preamble.laras` alongside `tokens.laras` imported by `main.laras`. Cross-platform fixpoint `G1.c == G2.c` = **`127752 bytes`**, SHA-256 **`b1418ef6368ad3a736395186b48406c46d5b279327e6af96df2e4d8737ec59cb`** (Windows & Linux). **`tools/verify_e2.py`**: **`PASS (passed=47 failed=0)`** on both hosts; **`tools/verify_stage04.py`**: **`STAGE04_VERIFY: PASS`**; **`tools/verify_std.py`**: **`ALL_CHECKS: PASS`**. Installed `%LOCALAPPDATA%\Laras\bin\e2.exe` updated.
  - **S11 proof checker hardening (this batch)**: raised `SRC_CAP` `65535 -> 262144` (`ARENA_SIZE` `131072 -> 327680`) and rejected unrecognized `invariant`/`decreases` with `PROOF_STATUS: UNKNOWN` (`rc=20`). Verified **Windows `9/9`** and **Linux `4/4`** (including `valid_over64k` `rc=0`, `false_over64k` `rc=13`, `bad_inv`/`bad_dec`/`val_vs_zero`/`lit_arith`/`miss_ret` `rc=20`, `dyn_narrow` `rc=10`, `over256k` `rc=3`).
  - **S15 LSP escape/reopen isolation (this batch)**: strict assertions verified JSON `\u0061.laras` (`17`) stays distinct from literal `u0061.laras` (`29`) and reopened `u0061.laras` (`53`), `shutdown_rc=0`, `stderr_len=0`.
  - **S00 E1 atomic generation publication (`e459696`)**: `compiler/sysroot/linux/linux.laras` (`SYS_SYMLINKAT=266`, `make_dir_path`, `symlink_at`) + `bootstrap/E1/src/app/main.laras` (`MAXLBL=4096`, `MEM_CAP=98304`, `gen_publish_commit` atomic `<out>.current` symlink swap via one `rename_at`). E1 self-hosted fixpoint `G1 == G2 == G3` SHA-256 **`4ca736426565bd46d3525c0689aefb545384f84f6d7505d0a10c6d55c03620db`**. `test_s00_pair.py`: **`PASS (8/8)`**; full `g0..g9` dir fails closed (`rc=94`, prior pair & symlink preserved).
  - **LSP containment (`b0e5815`)**: `OP_RUN_CAPTURE` (`415`) timeout (`5000 ms`, `rc=124`), `startup_publish_count 122 -> 0`, 50-edit burst `88 -> 1` publish, `didClose` clears diagnostics with 0 spawns, UTF-16/CRLF features verified.
  - **E2 safety & correctness (`e5430b3`, `a534a4e`)**: `helium_corpus/negative/` **6/6** rejected on Windows & Linux; Windows UTF-8/wide paths **`B_FILE_SAFETY: 9/9`**; Linux `ulimit -f 2`: `rc=4`, `mode=640`, `leaked=0`.
  - **M3–M5 local evidence**: `S09` `native_x64` ELF64 **`6/6`** + Linux-cross-PE32+ on Windows **`6/6`**; `S19` `native_arm64` QEMU **`6/6`**; `HTTP_VERIFY`, `SQLITE_VERIFY` (3.55.0), `WASM_VERIFY`, `BUSINESS_SIM_12STEP_E2E` all **`PASS`**; `97075b1` `formal/` recovered to private scratch (`64` files, `239` theorems); `clean_root2` offline install/uninstall verified; `laras repl` pipe `:quit` verified (`rc=0`, `42`).
- **Remaining open items (honest boundaries)**:
  - Deeper long-term architectural work: decomposing `compile_unit` itself beyond the extracted modules, unified Typed IR (`S05`–`S08`), pure-Laras `S10` rebuild without C11/Python (`L2`/`L4`/`L5`), typed-IR kernel proof replay (`S11`), in-memory LSP frontend (`S15`), live Zed desktop UI capture (`ZED` — external GUI required), and independent 78-row promotion (`L6` — external reviewer required).
  - Preserved uncommitted user work in `extensions/zed-laras/` and untracked `uncompressed/`.
- **Next exact action**: Commit `compiler/e2/selfhost/`, `compiler/proof_checker/main.laras`, and `AGENTS.md`; external boundaries remain `ZED` (live desktop UI) and `L6` (independent reviewer promotion).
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
