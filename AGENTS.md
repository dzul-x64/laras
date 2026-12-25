# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Reviewed product `d610cbb` on `laras-independent` (fixes `9f937d1`, `d610cbb` on top of `cce0833`). **Production remains HOLD.** L6 is the goal; no cumulative level is self-certified DONE by this note.
- **AUD.F03 (diagnostic classification, `9f937d1`, verified Win x64 & Linux x64)**: `compiler/e2/main.laras` emits explicit non-colliding IO error diagnostics (`E2_ERR 95 0:0` missing/unreadable input `rc=3`, `E2_ERR 96 0:0` output write failure `rc=4`, `E2_ERR 97 0:0` overlong input `rc=3`). `tools/verify_e2.py` now strictly enforces exact `rc`, `artifact=False`, exact `E2_ERR <code> <line>:<col>`, crash/timeout separation, and `missing_input` IO control -> **`E2_VERIFY: PASS (passed=47 failed=0)`** on both native Windows x64 and native Linux x64 (`fd 3` closed).
- **AUD.F04 (typed constant width checks, `9f937d1`, verified Win x64 & Linux x64)**: Added constant folding for `+`, `-`, `*`, `/`, `%`, `<<`, `>>`, `|`, `&` in `parse_mul`/`parse_add` and `u8` range checking on both bindings and assignments. Verified `0`, `255`, `254+1` valid and `255+1`, `128*2`, `x = 256`, `0-1` rejected with `E2_ERR 40` at exact span on both hosts.
- **AUD.F05 (path handling / fd 3, `9f937d1`, verified Win x64 & Linux x64)**: Switched `read_src` and `read_mod_append` in `compiler/e2/main.laras` from `linux.open_read` (`DIR_FD_SANDBOX=3`) to `linux.open_path` (`AT_FDCWD`) and added overlong-source detection (`E2_ERR 97`). Verified `47/47 PASS` on Linux x64 with `fd 3` explicitly closed, including nested spaced directory with sibling `import prices` from an unrelated cwd.
- **AUD.F08 (partial, `d610cbb`, verified 3 platforms)**: Replaced byte-encoded keyword comparisons in `compiler/e2/selfhost/tokens.laras` with readable `word_eq(src, start, length, "...")` string literals. Verified 6-gen × 3-platform byte-identical `G2 == G3` SHA-256 `44406062eb68714d5d1d9f038dc9dcfe27a27eeef1211ee8dd9653b544e354f1` (23720 bytes) on Windows x64, Linux x64, and Linux AArch64 (`qemu-aarch64`), with 4/4 pos and 8/8 neg (`artifact=False`).
- **Open (not self-certified)**: `AUD.F01` (full `G2` parity with `G0`'s 22 positives / 14 negatives — `selfhost/` currently handles a modular subset), `AUD.F02` (removing `build_cli.py` C injection and binding CLI/REPL/LSP directly to E2), `AUD.F06` (reusable generic `List`/`Set`/`Map` with user types in Laras), `AUD.F07` (replacing operational Python consumers with standalone Laras binaries), `AUD.F08` (migrating packed ASCII constants in `compiler/e2/main.laras`), plus `S00.F01–07` and `L0–L6` independent replay.
- **Next exact action**: Expand `compiler/e2/selfhost/` (or consolidate under one readable source) to close `AUD.F01` full `G2` parity on all 22 frozen positives, 14 negatives, and both flipped division traps.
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
