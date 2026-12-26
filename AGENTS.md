# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Reviewed product `97075b1` on `laras-independent` plus current local verified changes (design docs, `reference/`, `compiler/e2/selfhost/main.laras`, `compiler/laras_lsp/main.laras`, `compiler/proof_checker/main.laras`, `extensions/zed-laras/`, `tools/verify_e2.py`). **Production remains HOLD.** No cumulative level (`AUD.F01–F08`, `S00.F01–07`, `L0–L6`) is self-certified `DONE` by this note; independent replay remains pending.
- **Named narrowing propagation & hardlink alias guard in self-hosted `G3` (verified Win x64 & Linux x64)**:
  - `compiler/e2/selfhost/main.laras`: added `eval_u8_const_opt` + `cv_sts`/`cv_lns`/`cv_vals` constant tracking for immutable bindings (`count := 256; mut limit: u8 := count` now rejected with **`E2_ERR 40 5:5`**, `rc=1`; valid `255` passes `rc=0`) and cross-platform `l_same_file_path` (`GetFileInformationByHandle` on Windows, `stat` dev/ino on POSIX) rejecting hardlink/alias outputs with **`E2_ERR 96 0:0`**, `rc=4`, preserving input intact.
  - Verified **`G3.c == G4.c` = `108714 bytes`**, SHA-256 **`5326c9c72d1afefd2b5892cd96df42050ebb463269b227dea55d5d382d135b39`** byte-identical across **Windows x64** and **Linux x64** (`CROSS_PLAT_G3_EQ_G4: PASS`), and **`tools/verify_e2.py`: `E2_VERIFY: PASS (passed=47 failed=0)`** on **both** hosts (auto-detecting `uncompressed/baseline/authority`).
  - Rebuilt & installed all 4 Windows binaries (`%LOCALAPPDATA%\Laras\bin\{e2,laras,laras-lsp,laras-proof-check}.exe`) and Linux x64 binaries: **`tools/verify_std.py`: `ALL_CHECKS: PASS`** on **both** hosts (`LARAS_E1`/`LARAS_E2`/`LARAS_SYSROOT` unset).
- **Design deliverables (`DESIGN COMPLETE` for `97075b1` kit)**:
  - Created `reference/` (12 compiler slices + 5 consumer scenarios + 3 runnable/counterexample programs + `reference/README.md` traceability table; proposed syntax isolated from release builds), `Laras_Language_Specification.md`, `Laras_API_Guidelines.md`, and `Laras_Compiler_Architecture.md` (with dependency graph and `formal/` migration table).
- **Track E (`EDITOR.md`, `E-INSTALL: READY FOR GUI`)**:
  - Installed `rustup` (`stable-x86_64-pc-windows-gnullvm`, `rustc 1.101.0`, `cargo 1.101.0`, `wasm32-wasip2`, zero MSVC), `tree-sitter 0.27.3`, and portable `node v22.14.0` under `%LOCALAPPDATA%\Laras\tools`.
  - Created dedicated Laras Tree-sitter grammar (`extensions/zed-laras/grammars/laras/grammar.js` -> `src/parser.c`, `tree_sitter_laras.dll` `64512 bytes`, valid `TSLanguage` export verified) and updated `languages/laras/{config.toml,highlights.scm}`.
  - Built minimal Rust/Wasm Zed host adapter (`extensions/zed-laras/extension.wasm` `228065 bytes`, pure host glue with zero compiler logic) alongside `extension.toml` (`https://github.com/dzul-x64/laras`), `README.md`, staged binaries in `%LOCALAPPDATA%\Laras\bin\`, and merged `settings.json` for Zed `1.33.0`.
  - Upgraded `compiler/laras_lsp/main.laras` with buffer-backed `hover`, `definition`, `completion`, `references`, `rename` (collision rejected `-32602`), `signatureHelp`, `codeAction`, and idempotent `formatting` (alongside `didOpen`/`didChange`/`didClose` publishing `E2_ERR 40` on `named_narrowing.laras`). Verified **`LSP_FULL_E2E: PASS`** (`101376 bytes` Win x64, `shutdown rc=0`, clean stderr).
  - Remaining external step for `E-INSTALL`: one-time interactive Zed GUI action (`zed: install dev extension` selecting `extensions/zed-laras/`).
- **Track V (`LEAN.md`, `V-INDEPENDENT: PASS (Opsi A)`, `V-REMOVED: DONE`)**:
  - Verified private archive of `formal/` (`68/68` files, `0` mismatches, SHA-256 `04a04ed072f369faf8ca1832e320e414074037f34610b3d7cecfdbae72dd7b43`).
  - Expanded native Lean-free `compiler/proof_checker/main.laras` (`72704 bytes` Win x64) verifying all `13/13` live checks: `p16` (`rc=0`), `n09` (`rc=11`), `n10` (`rc=12`), `n14` (`rc=13`), `named_narrowing` (`rc=10`), `named_narrowing_valid` (`rc=0`), `larger` (`rc=0`), `source_tab` (`rc=15`), `memory_div0` (`rc=16`), `ext_avx512` (`rc=17`), `unknown_honest` (`rc=20`), `CERT_MATCH` (`rc=0`), `CERT_MISMATCH` (`rc=14`).
  - Per owner-approved **Opsi A** and `LEAN.md` V3, removed `formal/` (`tracked .lean = 0`, `tracked .olean = 0`), documented HOVA-only modules as retired in `Laras_Compiler_Architecture.md`, and verified clean Lean-free replay (`verify_e2.py 47/47`, `verify_std.py ALL_CHECKS: PASS`, `laras-proof-check`).
- **Previous milestones retained**: `AUD.F08` readable source migration (`fc8db3f`..`dd1916e`), full `G2` toolchain cutover zero sealed E1 / zero `wire_host_linkage` (`0d3ff48`..`d514b23`), `AUD.F01`–`F06` implementation, and `97075b1` historical script cleanup.
- **Next exact action**: External/independent replay of `AUD.F01–F08`, `S00.F01–07`, and `L0–L6`, plus interactive Zed dev-extension install once `rustc`/`wasm32-wasip2`/`tree-sitter` are available.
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
