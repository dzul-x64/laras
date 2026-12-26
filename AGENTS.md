# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Reviewed product `a534a4e` + verified **S00 E1 single-point atomic generation publication** on `laras-independent`. **Production remains HOLD.** Local self-run evidence only; no independent reviewer promotion or blanket compiler correctness claim.
- **Closed & verified locally (Windows x64 & Linux x64 / WSL Debian)**:
  - **S00 E1 atomic generation publication (this batch)**:
    - `compiler/sysroot/linux/linux.laras`: added `SYS_SYMLINKAT` (`266`), `make_dir_path`, and `symlink_at`.
    - `bootstrap/E1/src/app/main.laras`: raised `MAXLBL` `3072 -> 4096` (`MEM_CAP` `94208 -> 98304`); added `gen_write_file`, `gen_copy_base`, and `gen_publish_commit` committing immutable `<out>.gens/g<k>/{out.c,meta.json}` and atomically swapping relative symlink `<out>.current` via **one** `rename_at` syscall before `pair_publish` (fails closed on error, preserving prior generation and `out.c`/`out.c.meta.json`).
    - **E1 self-hosted fixpoint (Linux x64 / WSL Debian)**: `G1 == G2 == G3` byte-identical, SHA-256 **`4ca736426565bd46d3525c0689aefb545384f84f6d7505d0a10c6d55c03620db`**.
    - **`test_s00_pair.py`**: **`S00_PAIR_ACTIVATE_VERIFY: PASS (8/8)`** (v1 commit, idempotent re-emit, v2 preserves g0, directory move preserves relative link, orphan partial `g2` skipped, symlink/hardlink attacks rejected, concurrent dirfd reader `reads=369 mixed=0`); full `g0..g9` dir fails closed (`rc=94`, `PROJECT_ERR E1 42`, prior pair & symlink preserved).
  - **LSP containment (`b0e5815`)**: `OP_RUN_CAPTURE` (`415`) bounded timeout (`5000 ms` default, `rc=124` on kill+reap) + `CREATE_NO_WINDOW` + `OP_STDIN_READY` (`416`); removed startup recursive workspace scan (`startup_publish_count 122 -> 0`); 50-edit burst coalescing (`88 -> 1` publish, `2994.5 -> 2019.4 ms`); `didClose` clears diagnostics with 0 spawns; UTF-16/CRLF + hover/def/completion(13)/refs(2)/rename/format isolation verified (`shutdown_rc=0`, `stderr_len=0`).
  - **E2 safety & correctness (`e5430b3`, `a534a4e`)**:
    - **`helium_corpus/negative/` 6/6 real code defects rejected** on both Windows & Linux (`01_wrong_type_add` `E2_ERR 40`, `02_non_bool_branch_cond` `E2_ERR 41`, `03_use_before_init` `E2_ERR 41`, `04_branch_join_uninit` `E2_ERR 41`, `05_invalid_branch_target` `rc=7`, `06_break_outside_loop` `E2_ERR 46`).
    - Windows UTF-8/wide-path support in E2 preamble: **`B_FILE_SAFETY: 9/9`** (including **`e2_emit_c_space_unicode rc=0`** with `αβ`).
    - **Cross-platform E2 fixpoint**: `G1.c == G2.c` (Windows & Linux) = **`127752 bytes`**, SHA-256 **`4f6c8e3325e27d1855613d3a998f5c02823f95c0fbf959de6e3716815c9ef310`**.
    - **`tools/verify_e2.py`**: **`E2_VERIFY: PASS (passed=47 failed=0)`** on Windows x64 & Linux x64; **`tools/verify_stage04.py`**: **`STAGE04_VERIFY: PASS`**; **`tools/verify_std.py`**: **`ALL_CHECKS: PASS`**.
    - **Linux `ulimit -f 2`**: `rc=4`, `mode=640`, `leaked=0`, bytes preserved.
  - **M3–M5 local evidence**: `S09` `native_x64` ELF64 **`6/6`** + Linux-cross-PE32+ on Windows **`6/6`**; `S19` `native_arm64` QEMU **`6/6`**; `HTTP_VERIFY`, `SQLITE_VERIFY` (3.55.0), `WASM_VERIFY`, `BUSINESS_SIM_12STEP_E2E` all **`PASS`**; `laras-proof-check` `PC_MATRIX: 7/7`; `97075b1` `formal/` recovered to private scratch (`64` files, `239` theorems); `clean_root2` offline install/uninstall verified (`post_uninstall_rc=42`); `laras repl` pipe `:quit` verified (`rc=0`, `42`).
- **Remaining open items (honest boundaries)**:
  - Remaining architectural work: modularizing `compile_unit` (`S01`/`S03`/`S04`), shared Typed IR (`S05`–`S08`), pure-Laras `S10` rebuild without C11/Python (`L2`/`L4`/`L5`), typed-IR kernel proof checker (`S11`), in-memory LSP frontend (`S15`), live Zed UI capture (`ZED`), and independent 78-row promotion (`L6`).
  - Preserved uncommitted user work in `extensions/zed-laras/` and untracked `uncompressed/`.
- **Next exact action**: Move to **`S01` — readable modular frontend** (connect source → parser → resolver → typed program → lowering → emission, and evaluate decomposing `compile_unit` or making `reference/compiler/main.laras` compile directly under E2).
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
