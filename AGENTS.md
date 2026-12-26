# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Reviewed product `39a94d4` + local uncommitted containment/slice fixes on `laras-independent`. **Production remains HOLD.** Local self-run evidence only; no independent reviewer promotion or blanket compiler correctness claim.
- **M1 (S00–S04) — LSP containment, file safety, E2 slice typing & fixpoint**:
  - `compiler/laras_cli/laras_host.c`: bounded timeout (`5000 ms` default, `rc=124` on kill+reap) in `OP_RUN_CAPTURE` (`415`) on Windows (`CREATE_NO_WINDOW`) and POSIX, plus `OP_STDIN_READY` (`416`). Verified `300 ms` hung-child kill returned `124` on both Windows x64 and Linux x64 (WSL Debian).
  - `compiler/laras_lsp/main.laras`: removed recursive workspace scan / eager compile fan-out on `initialized`, added `200 ms` debounce coalescing (`LSP_MAX_COALESCE=80`), cancelled pending checks and cleared diagnostics on `didClose` without spawning, and surfaced `E2_TIMEOUT` on child timeout.
  - Installed `laras-lsp.exe` before/after benchmark: `startup_publish_count` **`122 -> 0`**, 50-edit burst `publishDiagnostics` **`88 -> 1`** (`2994.5 ms -> 2019.4 ms`), `idle_3s_publish_count=0`, `close_publish_count=1` (`[]`), `shutdown_rc=0`, `stderr_len=0`. Alpha/Beta isolation (`17,17,29,29`, closed `[]`, reopen recycled v1 `53`) and `\u0061` vs `u0061` (`11` vs `22`) passed. Linux `laras-lsp` built cleanly (`gcc`).
  - `compiler/e2/selfhost/main.laras`: rejected unsupported `slice<T>` element types (neither `u8` nor `u64`) with `E2_ERR 25` in both forward declarations and parameter definitions.
  - **Cross-platform fixpoint**: `G1.c == G2.c` = **`119894 bytes`**, SHA-256 **`a09234c3236787735edebe5e502a250fef8bc984f638e537a34737583f42c8e2`** byte-identical on **Windows x64** and **Linux x64 (WSL Debian)**.
  - **`tools/verify_e2.py`**: **`E2_VERIFY: PASS (passed=47 failed=0)`** on both Windows x64 and Linux x64.
  - **`tools/verify_stage04.py`**: **`STAGE04_VERIFY: PASS`** (updated assertions to accept E2 error codes alongside E1).
  - **File safety**: Linux `ulimit -f 2` rejected with `rc=4 (E2_ERR 96 0:0)`, preserving bytes & mode `0640` with `0` leaked temps and rewrite `rc=0 mode=640`; Windows hardlink rejected with `rc=4 (E2_ERR 96 0:0)` with unchanged hash.
  - **Proof checker (`S00/S11`)**: `p16=0`, `dyn=10`, `wrong=20`, `value+1 vs 0+1=20`, `1+1==2=20`, `missing return=20`, `>65535=3` on Windows x64; Linux `p16=0`, `dyn=10`, `wrong=20`.
- **M3–M5 local suite verification**:
  - `S09` (`native_x64`): Linux ELF64 **`6/6`** and Linux-cross-emitted PE32+ executed natively on Windows x64 **`6/6`** (`add/sub/mul/div rc=42`, `div0/underflow rc=136`).
  - `S19` (`native_arm64` under `qemu-aarch64`): **`6/6`** (emulated, not physical ARM64 hardware).
  - `verify_std.py`: **`ALL_CHECKS: PASS`** (`business_sim`, 12/12 `std/*.laras`, `repl_smoke`).
  - `verify_http.py`: **`HTTP_VERIFY: PASS`**; `verify_sqlite.py`: **`SQLITE_VERIFY: PASS`** (SQLite 3.55.0); `verify_wasm.py`: **`WASM_VERIFY: PASS`** (wasmtime/node/bun); `verify_business_sim_e2e.py`: **`BUSINESS_SIM_12STEP_E2E: PASS`**.
- **Open items / honest trust boundaries**:
  - Full pure-Laras compiler self-host without C11 host compiler/E2 bridge (`S10` zero-C-backend native rebuild), typed IR-level kernel proof checking replacing pattern-based `verify_source` (`S11`), live Zed UI session capture, and independent `S00–S20` 78-row promotion remain open.
  - Preserved uncommitted user work in `bootstrap/E1/src/app/main.laras`, `extensions/zed-laras/`, and untracked `uncompressed/`.
- **Next exact action**: Commit the reviewed `laras_host.c`, `laras_lsp/main.laras`, `e2/selfhost/main.laras`, `tools/verify_stage04.py`, and `AGENTS.md` changes when authorized; run a live Zed UI capture with the newly installed `laras-lsp.exe`; continue migrating `compile_unit` and `verify_source` onto the shared typed IR pipeline.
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
