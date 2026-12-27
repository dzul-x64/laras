# Laras | Goal and current progress

## Mission

Build Laras into a self-hosted general-purpose language for interactive exploration, native systems and business applications. Deliver one consistent language across files, REPL, verification and editor tooling. Optimize developer experience within correctness and safety constraints. Finish stages 00–16 with one working retail Business Simulator.

## Current focus

<!-- progress:start -->
- Reviewed product `f113657` + verified cross-platform (`Windows x64` & `Linux x64 / WSL Debian`). **Production remains HOLD.** Local self-run evidence only; no independent reviewer promotion or blanket compiler correctness claim.
- **Closed & verified locally (Windows x64 & Linux x64 / WSL Debian)**:
  - **S05–S08/S11 `i64` shift bounds & binop coverage in Typed IR (`f113657`)**: extended `ir_check_binop` in `compiler/typed_ir/rules.laras` so `i64` shares the `< 64` shift bound with `u64`, and added `i64` shift, `mod` by zero, and `bool` binop tests in `compiler/typed_ir/main.laras`. Verified **`TYPED_IR_VERIFY: PASS (33/33)`** (Win+Lin), **`S11_PROOF_CHECK_WIN: PASS (9/9)`**, and **`PC_S11_LIN: PASS (4/4)`**.
  - **S09/S10 `native_x64` exit-stub & header deduplication (`f8218e3`, `a74bcee`)**: deduplicated all 5 ELF64/PE32+ header emitters via `write_elf64_hdr`/`write_pe32plus_hdr` (`-231` net lines) and all 5 x86-64 exit stubs via `emit_x64_exit` (`-39` net lines) in `compiler/laras_native/native_x64.laras`. Verified **`NATIVE_X64_ELF64: PASS (57/57)`** (Linux x64) and **`NATIVE_X64_PE32PLUS: PASS (57/57)`** (Windows x64), including callee overflow traps (`136`).
  - **S09/S10 `native_x64` full 10-op `call2` (`9a9db66`, `44e7b2d`)**: completed `/`, `%` (div/mod-by-zero trap `136`), `&`, `|`, `^`, `<<`, and `>>` (shift `>= 32` trap `136`) inside `emit_x64_call2` (SysV `edi,esi` / Win64 `ecx,edx`). Verified **`NATIVE_X64_ELF64: PASS (53/53)`** (Linux x64) and **`NATIVE_X64_PE32PLUS: PASS (53/53)`** (Windows x64).
  - **S01/E2.12 `emit_c.emit_c_arith` (`286f8b2`)**: added `emit_c_arith` to `compiler/e2/selfhost/emit_c.laras` and reused it in struct constructor emission in `main.laras`. Fixpoint `G2.c == G3.c` = **`129542 bytes`**, SHA-256 **`e4b93ceb4c0b76923aead841c6332b2e14fc6df5c4d5e74a107fd3d2ce65a0db`** (Win+Lin). **`tools/verify_e2.py`**: **`PASS (passed=47 failed=0)`** (Win+Lin). Installed `%LOCALAPPDATA%\Laras\bin\e2.exe` updated.
  - **S05–S08/S11 checked shift bounds in Typed IR (`8455fc1`)**: extended `ir_check_binop` (`u8 < 8`, `u64 < 64`) in `compiler/typed_ir/rules.laras` and `compiler/typed_ir/main.laras`. Verified **`TYPED_IR_VERIFY: PASS (29/29)`** (Win+Lin) and **`S11_PROOF_CHECK_WIN: PASS (9/9)`**.
  - **S09/S10 `native_x64` 2-arg ABI calls & shared ELF/PE headers (`07db2c8`)**: added `write_elf64_hdr`, `write_pe32plus_hdr`, `emit_x64_call2` (SysV `edi,esi` on Linux ELF64, Win64 `ecx,edx` on Windows PE32+, checked `+`/`-`/`*` trap `136`), and 2-arg helper parsing in `compiler/laras_native/native_x64.laras`. Verified **`NATIVE_X64_ELF64: PASS (42/42)`** (Linux x64) and **`NATIVE_X64_PE32PLUS: PASS (42/42)`** (Windows x64).
  - **S09/S10 `native_x64` real x86-64 subroutine `call`/`ret` (`54a8822`)**: added `emit_x64_call1` (SysV `edi` on Linux ELF64, Win64 `ecx` on Windows PE32+, `call rel32`, checked callee `+`/`-`/`*` overflow trap `136`, `ret`), `emit_elf64_x64_call1`, `emit_pe32plus_x64_call1`, and single-helper parsing in `compiler/laras_native/native_x64.laras`. Verified **`NATIVE_X64_ELF64: PASS (38/38)`** (Linux x64) and **`NATIVE_X64_PE32PLUS: PASS (38/38)`** (Windows x64).
  - **S09/S10 `native_x64` bitwise & checked shift ops (`1c103af`)**: added `&`, `|`, `^`, `<<`, `>>` (checked shift `>= 32` trap `136`), `parse_binop_at`, and `binop_width` in `compiler/laras_native/native_x64.laras`. Verified **`NATIVE_X64_ELF64: PASS (33/33)`** (Linux x64) and **`NATIVE_X64_PE32PLUS: PASS (33/33)`** (Windows x64).
  - **S09/S10 `native_x64` real x86-64 `while` loops (`d5b6239`)**: added `emit_x64_while` (`cmp ecx, r8d; jae +7; add eax, reg; add ecx, r9d; jmp -12`), `emit_elf64_x64_while`, `emit_pe32plus_x64_while`, `mut` bindings, and `while <ctr> < <limit>:` parsing in `compiler/laras_native/native_x64.laras`. Verified **`NATIVE_X64_ELF64: PASS (26/26)`** (Linux x64) and **`NATIVE_X64_PE32PLUS: PASS (26/26)`** (Windows x64) (incl. `while_sum_10=45`, `while_step_3=15`, `while_zero_iters=7`, `while_inc_2=20`).
  - **S01/E2.12 C11 operator emitter extraction (`89c0fa1`)**: created `compiler/e2/selfhost/emit_c.laras` (`emit_c_op`) and wired `main.laras` to it. Cross-platform fixpoint `G2.c == G3.c` = **`129336 bytes`**, SHA-256 **`ebe17992fe6363b1641e6907a6ec9480d3c27f5637352e757fbad1f293875bb6`** (Windows & Linux). **`tools/verify_e2.py`**: **`PASS (passed=47 failed=0)`** (Win+Lin); **`STAGE04_VERIFY: PASS`**; **`ALL_CHECKS: PASS`** (`verify_std.py`). Installed `%LOCALAPPDATA%\Laras\bin\e2.exe` updated.
  - **S09/S10 `native_x64` real x86-64 conditional branches (`d0ffb4e`)**: added `inv_jcc_opcode`, `emit_x64_branch` (`cmp eax, ecx; jcc +7; mov eax, then_v; jmp +5; mov eax, else_v`), `emit_elf64_x64_branch`, `emit_pe32plus_x64_branch`, and `if <lhs> <==|!=|<|<=|>|>=> <rhs>: return ...` parsing in `compiler/laras_native/native_x64.laras`. Verified **`NATIVE_X64_ELF64: PASS (22/22)`** (Linux x64) and **`NATIVE_X64_PE32PLUS: PASS (22/22)`** (Windows x64).
  - **S09/S10 `native_x64` modulo & checked binary bindings (`4c8efc1`)**: added `%` (`op=5`) with checked div/mod-by-zero trap (`136`), `parse_op_byte`, `eval_u32_checked`, and binary/copy expressions in `:=` bindings. Verified `10/10` on both hosts prior to branch expansion.
  - **S05–S08/S11 shared Typed IR single semantic authority (`d419f1c`)**: extracted `compiler/typed_ir/rules.laras`; wired both `compiler/typed_ir/main.laras` and `compiler/proof_checker/main.laras` to `import rules`; added `--mod-dir` support to `e2 emit-c` in `compiler/e2/selfhost/preamble.laras`. Cross-platform fixpoint `G2.c == G3.c` = **`128940 bytes`**, SHA-256 **`7031c77384e7904802c9ccfd985bba0fb3d2696f3963cd527d53813dd7b1bc2f`** (Windows & Linux). **`TYPED_IR_VERIFY: PASS (25/25)`** (Win+Lin); **`S11_PROOF_CHECK_WIN: PASS (9/9)`**; **`PC_S11_LIN: PASS (4/4)`**. Installed `%LOCALAPPDATA%\Laras\bin\{e2.exe,laras-proof-check.exe}` updated.
  - **S01/E2.12 runtime emitter extraction (`2ec352c`)**: moved `emit_linux_rt` and `emit_main_stub` from `main.laras` into `compiler/e2/selfhost/preamble.laras`. Cross-platform fixpoint `G2.c == G3.c` = **`128480 bytes`**, SHA-256 **`3dab37678abbd1a22915e80e6a9fb831daf34302a19a69b364c4f55d21f0015d`**. **`tools/verify_e2.py`**: **`PASS (passed=47 failed=0)`** (Win+Lin); **`STAGE04_VERIFY: PASS`**; **`ALL_CHECKS: PASS`** (`verify_std.py`).
  - **S15 zero-temp-file stdin LSP frontend (`92deca8`)**: `e2 check -` (`OP_RUN_STDIN_CAPTURE=417`, `OP_READ_CAPTURE=418`), **0 temp files** on Windows (`3/3, rc=0`) & Linux (`rc=0`), strict escape/reopen isolation (`\u0061.laras` `17`, `u0061.laras` `29`, reopen `53`, `stderr_len=0`).
  - **Prior S00–S11 verified milestones (`e459696`, `2a9e7b3`, `8d6fe62`, `e5430b3`, `a534a4e`)**: E1 atomic generation symlink swap `G1 == G2 == G3` (`4ca736426565bd46d3525c0689aefb545384f84f6d7505d0a10c6d55c03620db`, `test_s00_pair.py 8/8`, full `g0..g9` `rc=94`); `tokens.laras`/`consts.laras`/`preamble.laras` split; `helium_corpus/negative/` `6/6`; `B_FILE_SAFETY: 9/9`; Linux `ulimit -f 2`: `rc=4, mode=640, leaked=0`; `S19` `native_arm64` QEMU `6/6`; `HTTP_VERIFY`/`SQLITE_VERIFY`/`WASM_VERIFY`/`BUSINESS_SIM_12STEP_E2E` all `PASS`; `formal/` recovered to private scratch (`64` files, `239` theorems).
- **Remaining multi-session architectural work (honest boundaries)**:
  - Full `compile_unit` statement/expression decomposition into separate lowering/codegen modules (`S01`/`E2.12`).
  - Wiring `compiler/typed_ir/rules.laras` directly into E2, REPL, and LSP lowering (`S05`–`S08`).
  - Pure-Laras `S10` rebuild of the full compiler via `compiler/laras_native/` without C11/Python (`L2`/`L4`/`L5`).
  - External boundaries: live Zed desktop UI capture (`ZED`) and independent 78-row promotion (`L6`).
  - Preserved uncommitted user work in `extensions/zed-laras/` and untracked `uncompressed/`.
- **Next exact action**: Continue `S01`/`E2.12` `compile_unit` decomposition or extend `native_x64.laras` with `while` loops and real multi-register x86-64 codegen (`S09`/`S10`).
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
