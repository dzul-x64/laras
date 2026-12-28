# Laras | Build software people can read and ship

One native general-purpose language. Make the compiler a readable example. Keep safety, truthful diagnostics, explicit costs, deterministic cleanup, fast feedback, standalone operation and discoverable APIs.

## Active contract

Use laras-independent only. Preserve the complete B01–B12 scope in the root roadmap. Use lazy iterator methods without a comprehension grammar. Require a real caller, adverse observation and affected consumer replay per change. Keep one writer per interface. Record artifacts outside the source tree. Never promote a flattened probe to a distribution result.

<!-- progress:start -->
Upstream baseline e2749edfd989c6848031dcc9997f48dd35d12f30. Branch laras-independent. Integrated full laras/ tree plus Windows UTF-8 wide-path fix in compiler/e2/selfhost/preamble.laras (l_wo/l_w1/MoveFileExW/_wstat64, keeping g0 output under OUT_CAP=262144).

- B01 Shared semantics: IN_PROGRESS — 17/17 E2 vs native check parity passed (literal, cast, wrong_return=40, bad_if=41, integer_set=43, byte_narrow=43, use_after_free=53, immutable=49, undef=83, missing_return=95, uninitialized=87, bool_add=40, bad_not=41, overflow=43, branch_scope=83, bad_call=81, list_arithmetic=40). Trailing tokens on break/continue rejected (LARAS_81). Remaining: full IR/certificate/REPL/doc parity across all features.
- B02 Language: IN_PROGRESS — Core/control/borrow/list/iter subset verified. Remaining: full payload enums, exhaustive match, generics, trait defaults, constraints, closures, named/default args, interpolation, multiline strings, embed.
- B03 Core and PACE: IN_PROGRESS — core_verify (13), pace_verify (29), pace_coord_verify (14), owned_verify, array_verify pass on Linux x64. Remaining: multi-owner reuse, full alignment/rollback/exhaustion coverage.
- B04 Std: IN_PROGRESS — collections_verify (7), iter_verify, os_verify (9), data_verify (10), business_verify (11), conc_verify (10), pkg_verify (10), money_numeric_verify (8), sql_verify (9), url_verify, http_verify (14), ml_wasm_verify (8) pass on Linux x64. Remaining: full OS/lazy-iterator/invalid-path coverage.
- B05 Self-hosting: IN_PROGRESS — Linux x64 recover-linux.sh and seed-based install-linux.sh (PATH=/nonexistent) produce byte-identical laras-native (7727999d566269897f0cd58fe25a3ccf1eb79e406c30b4eaaf72bb7610489352), laras (1d2210aeda25f215deb89784cb430e0d6dd2dd8844e9f54f2c8a2d173fbb4167), laras-lsp (3371e37ea5a1d0416bba146d2ec0cdd4c40fe0382eb21039ca3a28b48036af3c). Cross-compiled ret42.exe (rc=42) and hello.exe (rc=7) execute natively on Windows PE32+. Cold recovery still requires GCC; native_cc windows-x64 returns LARAS_70; bootstrap/C seed.exe emit-c hits unimplemented symlink_at on _WIN32.
- B06 Compiler decomposition: IN_PROGRESS — Active tree integrated; full compile_unit/parse_block phase-state decomposition remains open.
- B07 Tooling: IN_PROGRESS — Linux laras doctor passes (rc=0, LSP 11/11). Windows laras.exe verify lsp passes (11/11); Node LSP matrix passes 15/15 (CRLF+emoji, hover/completion/definition/references/signatureHelp, formatting idempotence, 20-version burst, clean exit 0). Remaining: full larasdoc cross-links/examples, REPL persistence, LSP cancellation.
- B08 Extended libraries: IN_PROGRESS — Local HTTP/TCP, JSON/CSV, SQLite/WASM/ML verifier subsets pass on Linux. Remaining: UDP, TLS, regex, concurrency, FFI, SIMD.
- B09 Repository layout: IN_PROGRESS — Active tree integrated; Python-to-Laras migration and target layout normalization remain open.
- B10 Linux x64 (WSL Debian): VERIFIED (subset) — Cold recovery + seed install identical, 23/23 verify executables pass, Unicode+spaced path build/run pass with PATH=/nonexistent, repeated build byte-identical and skipped rewrite (same mtime), failed build preserved valid artifact, hardlink alias rejected (rc=1), repl=9, doc/lint/fmt/clean rc=0. Remaining: cross-target cache rejection.
- B11 Windows x64 and Zed: IN_PROGRESS — Fresh clang-built e2.exe (9215e076...), laras.exe (1c91167f...), laras-lsp.exe (985bf1f2...) pass new/check/fmt/doc/build/run on Unicode+spaced path (Win Laras Ω Test/Hello Ω App). Repeated build byte-identical (bb74e154...) and skipped rewrite (same UTC ticks), PE machine=0x8664, failed build preserved valid artifact (bad_rc=40), hardlink alias rejected (rc=1). LSP idle 3s CPU=0, WS=3.93MB->4.05MB after 30 edits, 0 children, exit=0. Known Windows diffs: `laras.exe repl` returns SYNTAX_ERROR on `1 + 2 * 4`; `laras.exe lint` reports SYSROOT_NOT_FOUND even with LARAS_SYSROOT set. Zed 1.33.0 installed with laras extension; live GUI interaction checklist remains open (BLOCKED in headless run).
- B12 Playground inventory: IN_PROGRESS — Linux x64 passes init, two concurrent buyers (0,2 -> stock=1, sales=1, revenue=60000), idempotent retry, conflict (rc=4), JSON/CSV match, local HTTP round-trip, truncation (rc=65). Windows build of playground/inventory fails at link (undefined l_host_op without laras_host.c).

Next action: link laras_host.c / Win32 net for Windows inventory build, close remaining B02–B09 items, and complete live Zed GUI checklist.
<!-- progress:end -->

## Execution

Use root Laras_Philosophy.md and Laras_Roadmap.md including H1–H16 and B01–B12. Read HELIUM.md for Windows and Zed. Read one ready task and its technical anchors at a time. Preserve M1–M5, S00–S20 and inherited evidence. Work in small vertical changes, one writer per shared interface. No new evaluator service, CI, mandatory second session or recurring audit. Keep optional experiments separate from required work.

- Freeze expected behavior before edits. Trace the real caller. Implement a readable consumer, adverse case and impact check. Reuse only evidence with unchanged relevant assumptions. Follow dependent consumers after a contract change. No fixture shortcuts, silent skipping, invented proofs, self-approval or exit-code-only success.
- Keep typed phase state, one semantic authority and guarded lowering. Infer effects, declare intentional constraints linearly, include cleanup. UNKNOWN preserves dynamic checks or blocks mandatory safety. Evidence rejection never proves a program wrong.
- Use English API docs. Keep history in Git. No stage logs in source. Use one model for CLI, docs, REPL and editor. Preserve native Linux and Windows x64. WSL may exercise Linux. Label emulation. No mandatory MSVC, foreign runtime or GC.
- Continue until all ready work is exhausted. Fix recoverable failures. Change the hypothesis or observation before retrying. Keep evidence and one resume point outside the tree. State FAIL for a reproduced mismatch and BLOCKED for missing evidence. Never claim real editor behavior from a protocol replay.
- Update only the progress block at durable handoffs with tested SHA, decisive observation, remaining risk and next action. Preserve newer instructions and user edits. No remote publication, force push, destructive cleanup, trust-pin changes or killing editor processes without authority.
