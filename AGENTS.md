# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Reviewed product `bff47a4` on `laras-independent` (above `9c8af84`). **Production remains HOLD.** Independent verification (`Controller.ps1` `S00–S20` receipts) is explicitly deferred by owner policy; no stage or cumulative level is self-certified `DONE` by this note.
- **S00–S03 verified locally (Windows x64 & Linux x64 / WSL Debian)**:
  - `9aeaf7e`: added `#define _POSIX_C_SOURCE 200809L` in E2 non-Windows C preamble (fixes Linux `gcc -std=c11` builds for `lstat`/`mkstemp`/`fdopen`/`fchmod`/`fileno`), added `//` line comments in E2 lexer, fixed `compiler/proof_checker/main.laras` regressions (`dyn.laras` `rc=10 COUNTEREXAMPLE`, `find_in_line(..., ceq + 4, ": u8")` so `named_narrowing.laras` returns `rc=10` and `named_narrowing_valid.laras` returns `rc=0`), and updated `tools/verify_e2.py` to auto-detect `uncompressed/contract/baseline/authority`.
  - `1b51816`: added `elif` keyword (`66`) and `else if(` lowering in `compiler/e2/selfhost/{tokens,main}.laras` (`dx08/branch/input.laras` compiles and runs to `rc=42`).
  - `bff47a4`: added `union` keyword alias (`59`) and bare variant match arms in `compiler/e2/selfhost/{tokens,main}.laras` (`dx/value/gold.laras` compiles and runs to `rc=42`; `dx/generic/gold.laras` and `dx/nested/gold.laras` pass `rc=0`).
  - **Cross-platform fixpoint**: `G4.c == G5.c` = **`118741 bytes`**, SHA-256 **`e44216dc79404c8a569a67eeb786e32d4dc4ad90e95ae7041a558ef14afd29b4`** byte-identical on **Windows x64** and **Linux x64**.
  - **`tools/verify_e2.py`**: **`E2_VERIFY: PASS (passed=47 failed=0)`** on **both** Windows x64 and Linux x64 (`gcc -std=c11`).
  - **`tools/verify_std.py`**: **`ALL_CHECKS: PASS`** (Windows x64: `business_sim: build=0 run=0`, 12/12 `std/*.laras`, `repl_smoke: rc=0`).
  - **File safety & LSP**: Linux `ulimit -f 2` 1 KiB file limit rejected with `rc=4 (E2_ERR 96 0:0)`, preserving bytes & mode `0640` with 0 leaked temps and next rewrite `rc=0 mode=640`; Windows hardlink rejected with `rc=4 (E2_ERR 96 0:0)`; Windows `laras-lsp.exe` Alpha/Beta (`17,17,29,29`, closed `[]`, reopen `53`) and `\u0061` vs `u0061` (`11` vs `22`) isolation passed (`shutdown rc=0`, clean stderr).
  - **Portable links (S01)**: 0 machine-local `file:///C:/Users` or `C:\Users\` links remain in `*.md` outside the external kit.
  - **Bootstrap (S02)**: `bootstrap/C/bootstrap.sh` from clean pin `9c8af84` passed (`C_BOOTSTRAP: PASS`, `native1 == native2`).
- **S09–S20 local suite verification**:
  - `S09` (`native_x64` Linux & Windows-built ELF64): 12/12 passed (`add`/`sub`/`mul`/`div` `rc=42`, `div0`/`underflow` `rc=136`).
  - `S11` (`laras-proof-check` rebuilt with `bff47a4` on Linux x64 & Windows x64): `p16=0`, `dyn=10`, `wrong=20`, `named_narrowing=10`, `named_narrowing_valid=0`.
  - `S18–S20`: `verify_http.py` (`HTTP_VERIFY: PASS`), `verify_sqlite.py` (`SQLITE_VERIFY: PASS`, SQLite 3.55.0), `verify_wasm.py` (`WASM_VERIFY: PASS`, wasmtime/node/bun), `verify_business_sim_e2e.py` (`BUSINESS_SIM_12STEP_E2E: PASS`).
  - `S19` (`native_arm64` under `qemu-aarch64` with `+x`): 6/6 passed (`add`/`sub`/`mul`/`div` `rc=42`, `div0`/`underflow` `rc=136`).
- **Open items / deferred**:
  - `verify_stage04.py` targets E1 (`slice<mut u64>` emitted `uint8_t*` in self-hosted E2); typed slice element lowering in E2 remains open for S04.
  - Independent `Controller.ps1` `S00–S20` run deferred (note: prior `PLAN`-generated `windows.ps1` had a pipe-buffer deadlock calling `WaitForExit()` before async `stdout`/`stderr` reads).
  - `verify_embed.py` requires an E1 seed argument (`<e1-seed> <sysroot-dir>`).
- **Next exact action**: Fix typed `slice<mut u64>` parameter lowering in E2 (S04), regenerate clean `PLAN` for `Controller.ps1` when independent replay resumes, and push `63a1462..HEAD` when authorized.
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
