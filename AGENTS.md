# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Last reviewed baseline: `f93b444` on `laras-independent` (S0 core hardening `e9dcead`, pure-Laras E2 compiler `tools/verify_e2.py` **38/38 PASS** on native Windows x64, cross-host **10/10 PASS** on Linux x64 and Linux AArch64 via `qemu-aarch64` in WSL Debian), 2026-12-25. Production remains **HOLD**.
- **S0 core hardening (`e9dcead`, verified)**: `bootstrap/C/bootstrap.ps1` reads `source_revision` strictly from `bootstrap/C/pair_pin.txt` (never `git HEAD`) and fails closed on `REGEN_IDENTICAL=DIFF`. Verified `PAIR: PASS`, `G1_PE == G2_PE == seed == 8ab1d992...`, `G1_ELF == G2_ELF == 85ec0af4...`, `REGEN_IDENTICAL=PASS`, `HELLO_PE_RUN=PASS`, `BOOT_PS1_RC=0`. `product.py` Windows native & Linux target both `rc=0`. Git ref inventory recorded outside repo (`laras-independent`, `main` worktree, `stash@{0}` preserved, no tags).
- **E2 pure-Laras compiler (`compiler/e2/main.laras`, `f93b444`, compiled by E1 + clang, zero Python/Rust)**: `tools/verify_e2.py` reports **`E2_VERIFY: PASS (passed=38 failed=0)`** on native Windows x64:
  - **22 / 22 frozen positive programs PASS**: `p00`–`p20` + `imports/main` (UTF-8 `"Halo, 雪"`, arrays, named+default args, `struct`, `enum` + exhaustive `match`, `imports/main` with `pub` check, generic `identity<T>`, `List<u64>`/`List<string>`/`List<Product>`, `Set<u64>`, `Map<u64, u64>`, `for..in`, `Option` `println`, closures `fn[cap](x) => ...` with `.filter().map().sum()`, `requires`/`ensures` contracts, `std.fs.read_text`, `slice`).
  - **Deterministic DIV_ZERO trap**: flipped `p03` and `p18` lower to `l_div`/`l_mod` and exit `136` (`TRAP flip_p03: PASS`, `TRAP flip_p18: PASS`).
  - **14 / 14 frozen negatives PASS** (all non-zero with exact `line:col` span and no emitted artifact): `n01`–`n14` (incl. `n06` `List<u64>` type mismatch `E2_ERR 50` and `n11` missing closure capture `E2_ERR 51`).
- **Cross-host verification in WSL Debian (2026-12-25)**: `p00`, `p05`, `p09`, `p10`, `p11`, `p12`, `p13`, `p14`, `p15`, `p17` compiled and executed identically on:
  - Linux x64 ELF64 (`gcc -std=c11 -O2`): **10 / 10 PASS**
  - Linux AArch64 ELF64 (`aarch64-linux-gnu-gcc -std=c11 -O2 -static` + `/usr/local/bin/qemu-aarch64`): **10 / 10 PASS**
- **Remaining open**: E2 self-host G1->G2 (`E2.12`), combined Stage 00–16 solid-rectangle integration items per `ORDER.tsv` (`C04`, `CLI`, `REPL`, `STD`, `IO`, `SHIP`, `JSON`, `LSP`, `ZED`, `DATA`, `PKG`, `NET`, `DB`, `TASK`, `DX`, `ARM`, `SPEC`, `FINAL`).
- **Next exact action**: Begin `E2.12` (readable E2 self-host G1->G2 and canonical seed) and audit remaining `ORDER.tsv` Stage 00–16 deliverables.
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
