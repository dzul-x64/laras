# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Reviewed product `f78efb7` on `laras-independent` (fixes `9f937d1`, `d610cbb`, `1bebe71`, `f78efb7` on top of `cce0833`). **Production remains HOLD.** L6 is the goal; no cumulative level is self-certified DONE by this note.
- **AUD.F01 (partial, `f78efb7`, verified 3 platforms)**: Expanded `compiler/e2/selfhost/{tokens.laras,main.laras}` so `G2` parity jumped from `6/22` to **`16/22` positives** (`p00`–`p07`, `p12`, `p14`, `p16`–`p20`, `imports/main` — exact rc & stdout incl. `p12` `10000/some(0)/some(9999)/49995000`, `p14` `3/some(2)/none`, `p17` `Halo`, `p20` `42`) and **`9/14` negatives** (`7` real semantic rejections: `n01`, `n02`, `n03`, `n04`, `n06`, `n12`, `n14`, all `art=False`). Raised `SYM_MAX=256` (`SYM_OFF=290000`) in `compiler/e2/main.laras` (640 KB arena, `E2_VERIFY: PASS 47/47`). Verified 6-gen × 3-platform byte-identical `G2 == G3` SHA-256 `a3abe37ed1b248a5867c1a3b01b09a12936b120ab377edc8e15feb9a2d2963ab` (38244 bytes) on Windows x64, Linux x64, and Linux AArch64 (`qemu-aarch64`).
- **AUD.F03 (diagnostic classification, `9f937d1`, verified Win x64 & Linux x64)**: `compiler/e2/main.laras` emits explicit non-colliding IO error diagnostics (`E2_ERR 95 0:0` missing/unreadable input `rc=3`, `E2_ERR 96 0:0` output write failure `rc=4`, `E2_ERR 97 0:0` overlong input `rc=3`). `tools/verify_e2.py` strictly enforces exact `rc`, `artifact=False`, exact `E2_ERR <code> <line>:<col>`, crash/timeout separation, and `missing_input` IO control -> **`47/47 PASS`** on native Windows x64 and Linux x64 (`fd 3` closed).
- **AUD.F04 (typed constant width checks, `9f937d1`, verified Win x64 & Linux x64)**: Constant folding for `+`, `-`, `*`, `/`, `%`, `<<`, `>>`, `|`, `&` in `parse_mul`/`parse_add` and `u8` range checking on bindings & assignments. Verified `0`, `255`, `254+1` valid and `255+1`, `128*2`, `x = 256`, `0-1` rejected with `E2_ERR 40` at exact span on both hosts.
- **AUD.F05 (path handling / fd 3, `9f937d1`, verified Win x64 & Linux x64)**: `read_src` and `read_mod_append` use `linux.open_path` (`AT_FDCWD`) + overlong-source guard (`E2_ERR 97`). Verified `47/47 PASS` on Linux x64 with `fd 3` explicitly closed, including nested spaced directory with sibling `import prices` from an unrelated cwd.
- **AUD.F08 (partial, `d610cbb`, verified 3 platforms)**: Replaced all byte-encoded keyword comparisons in `compiler/e2/selfhost/tokens.laras` with readable `word_eq(src, start, length, "...")` string literals.
- **Open (not self-certified)**: `AUD.F01` (remaining 6 `G2` positives: `p08`, `p09`, `p10`, `p11`, `p13`, `p15` and 5 negatives: `n05`, `n07`, `n09`, `n10`, `n11`, plus `n08`/`n13` semantic checks), `AUD.F02` (removing `build_cli.py` C injection and binding CLI/REPL/LSP directly to E2), `AUD.F06` (reusable generic `List`/`Set`/`Map` with user types in Laras), `AUD.F07` (replacing operational Python consumers with standalone Laras binaries), `AUD.F08` (migrating packed ASCII constants in `compiler/e2/main.laras`), plus `S00.F01–07` and `L0–L6` independent replay.
- **Next exact action**: Add the final 6 `G2` positives (`p08` named/default args, `p09` struct, `p10` enum/match, `p11` generic identity, `p13` `List<string>`/`List<Product>`, `p15` closures `.filter().map().sum()`) and remaining semantic checks (`n05`, `n07`–`n11`, `n13`) to `compiler/e2/selfhost/`.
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
