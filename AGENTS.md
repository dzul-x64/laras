# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Last reviewed baseline: `89ff67a` on `laras-independent` (S0 core hardening `e9dcead`, pure-Laras E2 compiler `tools/verify_e2.py` **38/38 PASS**, E2 bitwise/cast/break/continue `f298947`, readable `C04` demo `89ff67a` identical on 3 platforms, Stage 04–16 verifiers PASS incl. Bun WASM & `sqlite3.exe` & `qemu-aarch64` & Business Simulator E2E), 2026-12-25. Production remains **HOLD**.
- **S0 core hardening (`e9dcead`, `114671e`, verified)**: `bootstrap/C/bootstrap.ps1` reads `source_revision` strictly from `bootstrap/C/pair_pin.txt` (never `git HEAD`) and fails closed on `REGEN_IDENTICAL=DIFF`. `tools/test_bootstrap_ps1.py` updated for PE32+ outputs -> **`PASS bootstrap.ps1`**.
- **E2 pure-Laras compiler (`compiler/e2/main.laras`, `f93b444`, `f298947`)**:
  - `tools/verify_e2.py`: **`E2_VERIFY: PASS (passed=38 failed=0)`** on native Windows x64 (**22/22** frozen programs `p00`–`p20` + `imports/main`, **2/2** `DIV_ZERO` traps `rc=136`, **14/14** frozen negatives `n01`–`n14`).
  - Bitwise (`|`, `&`, `<<`, `>>`), `as <type>`, `break`, `continue`: `BIT_CTRL_RC=42 (want 42)`.
  - `compiler/e2/c04_demo.laras` (`89ff67a`): `42|100|4950|3|some(2)|none|42|42| RC=0` identically on Windows x64, Linux x64 (`gcc`), and Linux AArch64 (`qemu-aarch64`).
  - Cross-host WSL Debian: **10/10 Linux x64 PASS** + **10/10 Linux AArch64 (`qemu-aarch64`) PASS**.
- **Stage 04–16 verifiers (all PASS on `89ff67a`)**: `verify_stage04.py`, `verify_std.py` (incl. `repl_smoke`), `verify_http.py`, `verify_sqlite.py` (`sqlite3.exe` 3.55.0), `verify_wasm.py` (Bun, `114671e`, `BUN_WASM: PASS (45000,42)`), `verify_arm64.py` (`qemu-aarch64`), `verify_embed.py` (`bytes=24064, has_float=False`), `verify_business_sim_e2e.py`, and `laras_lsp.py` stdio smoke test (`LSP_RC=0`).
- **Remaining open**: `E2.12` full readable E2 self-host G1->G2 cutover (modular E2 compiler compiling itself to identical snapshot C/metadata), plus legacy Rust tests (`test_canonical_lf.py`, `test_cgen_portable_casts.py`) referencing removed `compiler/crates/cgen/src/lib.rs`.
- **Next exact action**: Build readable modular E2 self-host G1->G2 (`E2.12`) and cut over from E1 once canonical snapshot identity is proven.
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
