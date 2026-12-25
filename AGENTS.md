# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Last reviewed baseline: `8de87b8` on `laras-independent` (S0 core hardening `e9dcead`, pure-Laras E2 compiler `tools/verify_e2.py` **29/29 PASS** on native Windows x64), 2026-12-25. Production remains **HOLD**.
- **S0 core hardening (`e9dcead`, verified)**: `bootstrap/C/bootstrap.ps1` now reads `source_revision` strictly from `bootstrap/C/pair_pin.txt` (never `git HEAD`) and fails closed on `REGEN_IDENTICAL=DIFF`. Verified `PAIR: PASS`, `G1_PE == G2_PE == seed == 8ab1d992...`, `G1_ELF == G2_ELF == 85ec0af4...`, `REGEN_IDENTICAL=PASS`, `HELLO_PE_RUN=PASS`, `BOOT_PS1_RC=0`. `product.py` Windows native & Linux target both `rc=0` (all 5 aliases `MATCH`, `native-exit-42 MATCH`, `stable artifact MATCH`, `unknown flag MATCH`, `pipe`/`state`/`short-and`/`short-or MATCH`). Git ref inventory recorded outside repo (`laras-independent`, `main` worktree, `stash@{0}` preserved, no tags).
- **E2 pure-Laras compiler (`compiler/e2/main.laras`, `8de87b8`, compiled by E1 + clang, zero Python/Rust)**: `tools/verify_e2.py` reports **`E2_VERIFY: PASS (passed=29 failed=0)`** on native Windows x64:
  - **15 / 21 frozen programs PASS**: `p00`–`p10`, `p16`, `p18`–`p20` (UTF-8 `"Halo, 雪"`, arrays, named+default args, `struct`, `enum` + exhaustive `match`, `requires`/`ensures` contracts, `slice`).
  - **Deterministic DIV_ZERO trap**: flipped `p03` and `p18` lower to `l_div`/`l_mod` and exit `136` (`TRAP flip_p03: PASS`, `TRAP flip_p18: PASS`).
  - **12 / 14 frozen negatives PASS** (all non-zero with exact `line:col` span and no emitted artifact): `n01`–`n05`, `n07`–`n10`, `n12`–`n14`.
  - Variations verified: `p00` (`48`), `p01` (`22`), `p02` (`28`), `p04` (`43`), `p05` (`"Halo, 雨"->1`), `p06` (`'B'->1`), `p07` (`12`), `p08` (`total(price=14)->14`), `p09` (`id=4->56`), `p10` (`Pending->0`), `p19` (`1`), `n14` (`ensures 1==1 -> 0`).
- **WSL Debian (Linux x64 / ARM64 QEMU)**: `WAIT` (`wsl.exe` returned `Wsl/Service/E_UNEXPECTED`).
- **Remaining open**: `imports/main` (E2.06), `p11` (E2.08 generics), `p12`/`p13`/`n06` (`List<T>`), `p14` (`Set`/`Map`), `p15`/`n11` (closures/iterators), `p17` (`std.fs`), E2 self-host G1->G2 (E2.12), and remaining Stage 00–16 solid-rectangle items per `ORDER.tsv`.
- **Next exact action**: Implement `imports/main` (E2.06 real module import + `pub` check) and `p11` (E2.08 generic `identity<T>`), then E2 G1 collections (`p12`–`p14`, `n06`), closures (`p15`, `n11`), and `p17` (`std.fs`).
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
