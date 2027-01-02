# Laras Native Debugger, Profiler & Inspector — Reconciliation Status

> Single tracking table for `Laras_Debugger_Profiler_Requirements.md` (FROZEN, 117 IDs, 7 domains, 34 findings `[01]`–`[34]`, 10 Harmony mechanisms, 5 acceptance dimensions).
> Baseline HEAD: `53fd6c9` on `main` (Linux x86-64, kernel `6.18.68_1`, `perf_event_paranoid=2`, `ptrace_scope=1`, `nproc=4`).
> Note: `gdb` and `perf` exist on host as **optional external comparators only**, never product dependencies.

## Status Legend
- `VERIFIED_LIVE`: executed live on real Linux x86-64 target with observed kernel/hardware data.
- `VERIFIED_OFFLINE`: verified against real recorded artifact from actual execution.
- `FIXTURE`: isolated model/logic verifier passed (`tools/debug/session_verify.laras`, `tools/profile/*_verify.laras`, `tools/inspect/inspect_verify.laras`).
- `BLOCKED`: blocked by host permission/environment (`EACCES`, `perf_event_paranoid=2`, missing PMU hardware).
- `UNSUPPORTED`: target or subsystem does not yet expose the required primitive.
- `UNTESTED`: not yet executed/implemented.

## Tahap 0 Live Host Capability Probe
Compiled and executed natively via `laras-native` (`/tmp/laras-final7/probe_perf_live.laras`, `perf_event_paranoid=2`):
- `hw.cycles(all, exclude_kernel=0)` → `ERRNO=-13` (`EACCES`)
- `hw.cycles(user, exclude_kernel=1, exclude_hv=1)` → `VALUE=275698` (live hardware counter)
- `hw.instructions(user, exclude_kernel=1, exclude_hv=1)` → `VALUE=460066` (live hardware counter)
- `sw.cpu_clock(user)` → `VALUE=151051` ns
- `sw.task_clock(user)` → `VALUE=131355` ns
- `sw.page_faults(user)` → `VALUE=0`
- `sw.ctx_switches(user)` → `VALUE=0`
- `sw.cpu_migrations(user)` → `VALUE=0`

## Summary by Priority
- **P0 (35 IDs):**
  - **`VERIFIED_LIVE` (28 IDs):** `S03`, `S04`, `S06`, `S07`, `S08` (untrusted inputs + paired overhead `[04]`), `D01`, `D02`, `D03`, `D05`, `D06` (step-out/finish), `D07`, `D08`, `I02`, `I03`, `I04`, `P01`–`P09` (all 9/9!), `R01`, `R02`, `R04`, `R05`.
  - **`VERIFIED_OFFLINE` (2 IDs):** `S01` (`inspect_cli elf`), `R03` (`sample_cli --out/--read` LRPS v1 with truncation & bad version/magic rejection).
  - **`FIXTURE` (5 IDs):** `S02`, `S05`, `S09`, `D04`, `I01`.
- **P1 (42 IDs):**
  - **`VERIFIED_LIVE` (4 IDs):** `D09` (`hit_count` + `ignore_count` re-arm loop verified on `loop_bp`), `I11` (`dap_cli` stdio `Content-Length` handshake verified — real Zed UI run still external), `P13` (`stat_cli --repeat <N>` min/max/mean/spread), `P14` (`hw.cache_references`, `hw.cache_misses`, `cache_miss_milli`).
  - **`VERIFIED_OFFLINE` (2 IDs):** `R12` (`sample_cli --diff` delta & `target_mismatch` warning), `R13` (`sample_cli --export-json` valid JSON).
  - **`UNTESTED` (36 IDs):** remaining P1 capabilities (watchpoints, multi-thread/fork, expression eval, core dump, REPL, flamegraph UI, kernel trace/sched/off-CPU/IO/lock, DWARF interoperability).
- **P2 (24 IDs):**
  - **`UNSUPPORTED` (1 ID):** `S14` (ARM64 prototype only; Linux x86-64 primary).
  - **`UNTESTED` (23 IDs):** D18–D20, I13–I19, P16–P17, R15–R17, K07–K14.
- **X (16 IDs):**
  - **`VERIFIED_LIVE` (4 IDs):** `X01`, `X02`, `X09`, `X10`.
  - **`VERIFIED_OFFLINE` (1 ID):** `X06` (zero `mmap`/`munmap` on `Result<u64, u64>` pair ABI).
  - **`FIXTURE` (7 IDs):** `X03`, `X04`, `X05`, `X07`, `X11`, `X12`, `X16`.
  - **`UNTESTED` (4 IDs):** `X08`, `X13`, `X14`, `X15`.

## External Environment Limits (Honest Boundaries — Never Bypassed)
- **Kernel `perf_event_paranoid=2`:** `exclude_kernel=0` (`--all-mode`) returns `-13 EACCES` on all 10 events. User-scope HW+SW events (`exclude_kernel=1, exclude_hv=1`) work at full fidelity (`10/10` live events).
- **Hardware/OS not present:** ARM64 host & TAC backend (`S14`), real Zed editor live session (`I11` protocol handshake verified separately from editor UI), kernel BPF/ftrace/LBR/PEBS/Intel-PT (`K07`–`K13`, `R17`).

## Domain S — Shared Foundation (14 IDs)
| ID | Stage | Implementation | Dependency | Evidence | Status |
|---|---|---|---|---|---|
| S01 | P0 | `tools/inspect/inspect_cli.laras` + `source_loc.laras` | — | `elf busy_wl` (`ET_EXEC`, `fnv=3034781613`), `elf /bin/true` (`ET_DYN_PIE`, `fnv=3089758895`) | VERIFIED_OFFLINE |
| S02 | P0 | `source_loc.laras` (`lookup_pc`, line lookup) | S01 | `e2e_dx_verify` | FIXTURE |
| S03 | P0 | `tools/inspect/inspect_cli.laras maps <pid>` | S01 | live `/proc/<pid>/maps` (6 regions: bin, vvar, vdso, stack) | VERIFIED_LIVE |
| S04 | P0 | `tools/inspect/inspect_cli.laras` + `debugger_cli.laras` unwind | S01 | ELF64 PT_LOAD headers + 4-frame live `[rbp]` unwind | VERIFIED_LIVE |
| S05 | P0 | compiler metadata emission (`O0`/`O2`, cache invalidation `[02]`) | S01 | `native_cc.laras` `compiler_fingerprint` | FIXTURE |
| S06 | P0 | monotonic clock (`native_image.clock_ns`), PID/TID/gen `[01]` | — | `stat_cli /bin/true` (`wall_ns=1046188`) | VERIFIED_LIVE |
| S07 | P0 | capability probe (`perf_event_open` errno, `ptrace_scope`) `[05]` | — | `probe_perf_live` (`hw.cycles(all)=-13`, `user=275698`) | VERIFIED_LIVE |
| S08 | P0 | bounded buffers, untrusted input rejects, paired overhead `[03][04]` | GPMDI | `busy_wl` base `9.71ms` vs `stat_cli` `13.41ms`; `bad_elf_magic`/`bad_version`/trunc rejected | VERIFIED_LIVE |
| S09 | P0 | native CLI/harness shared engine | — | `stat_cli`, `tools/profile/*_verify.laras` | FIXTURE |
| S10 | P1 | DWARF subset / path remap | S01–S05 | — | UNTESTED |
| S11 | P1 | optimized inline/tail/location ranges | S05 | — | UNTESTED |
| S12 | P1 | symbol distribution / verified cache | S01, S08 | — | UNTESTED |
| S13 | P1 | reproducible archive & version check | S01, S06 | — | UNTESTED |
| S14 | P2 | multi-OS/arch portability matrix | S07 | ARM64 prototype only; x64 Linux primary | UNSUPPORTED |

## Domain D — Debugger Control (20 IDs)
| ID | Stage | Implementation | Dependency | Evidence | Status |
|---|---|---|---|---|---|
| D01 | P0 | `tools/debug/debugger_cli.laras` + `linux.spawn_traced` | S06, S07 | `STOP entry pid=13189 sig=5 rip=0x400078` | VERIFIED_LIVE |
| D02 | P0 | `tools/debug/debugger_cli.laras` (`PTRACE_DETACH`) | D01 | `busy_wl`, `/bin/true`, `bt_target` exit `0` | VERIFIED_LIVE |
| D03 | P0 | stop status classification (`wait_pid_status`) | D01 | `sig=5` SIGTRAP distinguished from exit `0` | VERIFIED_LIVE |
| D04 | P0 | source breakpoint resolution | S02, S05 | `tools/debug/main.laras` (`resolve_line_breakpoints`) | FIXTURE |
| D05 | P0 | `0xCC` (`int3`) arm/hit/restore/rewind | D02, D04 | `BP_HIT orig_byte=85/232/72 matched=1` | VERIFIED_LIVE |
| D06 | P0 | `debugger_cli.laras` step-out/finish via `[rbp+8]` `0xCC` `[06]` | D05, S02 | `bt_target` `STEP_OUT target=4194599 ret_rax=27 matched=1` | VERIFIED_LIVE |
| D07 | P0 | `PTRACE_SINGLESTEP` machine step | D02 | `STEP_INSN 4194424 -> 4194450` (`busy_wl`), `+3` (`/bin/true`) | VERIFIED_LIVE |
| D08 | P0 | real `[rbp]` stack backtrace `[14]` | D02, S04 | `bt_target` 4 frames: `inner -> outer -> main -> _start` (`partial=0`) | VERIFIED_LIVE |
| D09 | P1 | `debugger_cli` `hit_count` & `ignore_count` re-arm loop `[07][08]` | D05 | `loop_bp ignore=2` → `hits=3 matched=1 STEP_OUT ret_rax=3 exit_code=0` | VERIFIED_LIVE |
| D10–D17 | P1 | pending, hw bp, watch, catch, sig, threads, forks, logpoints | P0 D | — | UNTESTED |
| D18–D20 | P2 | non-stop, tracepoints, flow mod | P1 D | — | UNTESTED |

## Domain I — Inspection & Debugger Environment (19 IDs)
| ID | Stage | Implementation | Dependency | Evidence | Status |
|---|---|---|---|---|---|
| I01 | P0 | variable inspection & liveness | D08, S05 | `tools/debug/main.laras` (`variable_value_status`) | FIXTURE |
| I02 | P0 | `PTRACE_GETREGS`/`SETREGS` (`user_regs_struct` 216B) | D02 | `rip`, `rsp`, `rbp`, `eflags` live on `busy_wl` & `/bin/true` | VERIFIED_LIVE |
| I03 | P0 | `PTRACE_PEEKDATA` (8B buffer, `-1`-safe) `[11][13]` | D02 | reads instruction bytes & `[rbp]` frames live | VERIFIED_LIVE |
| I04 | P0 | `debugger_cli.laras` `DISASM` (orig bytes + x86-64 mnemonics) | S02, I03 | `push rbp` (`85,72,137`), `sub rsp, imm32` (`72,129,236`) | VERIFIED_LIVE |
| I11 | P1 | `tools/debug/dap_cli.laras` stdio `Content-Length` DAP server | D02 | `initialize`/`configurationDone`/`threads`/`bogus`/`disconnect` live handshake (Zed UI external) | VERIFIED_LIVE |
| I05–I10, I12 | P1 | eval, typed view `[15]`, display, sys state, edit `[12]`, core, REPL | P0 I | — | UNTESTED |
| I13–I19 | P2 | TUI, remote `[09]`, MI, ext, mixed stack, reverse `[16]`, deterministic replay | P1 I | — | UNTESTED |

## Domain P — `perf stat` Equivalent Measurement (17 IDs)
| ID | Stage | Implementation | Dependency | Evidence | Status |
|---|---|---|---|---|---|
| P01 | P0 | `tools/profile/stat_cli.laras` | S06 | `/bin/true` & `busy_wl` live | VERIFIED_LIVE |
| P02 | P0 | monotonic elapsed + `sw.task_clock_ns` | P01 | `busy_wl`: `wall_ns=10588139`, `task_clock_ns=9732212` | VERIFIED_LIVE |
| P03 | P0 | event inventory (`stat_cli --list`) | S07 | 10 HW/SW events listed live | VERIFIED_LIVE |
| P04 | P0 | basic HW counters (`cycles`, `inst`, `branches`, `branch_misses`) | S07 | `busy_wl`: `18836840`, `56000053`, `8000018`, `3` (vs `perf stat` `18880638`, `56000059`, `8000024`, `4`) | VERIFIED_LIVE |
| P05 | P0 | OS counters (`ctx_switches`, `cpu_migrations`, `page_faults`) | S07 | `/bin/true` `page_faults=48`, `busy_wl` `page_faults=1` | VERIFIED_LIVE |
| P06 | P0 | atomic counter group (`group_fd=fd_cycles`) `[20]` | P04 | `linux.perf_event_open_ext` live | VERIFIED_LIVE |
| P07 | P0 | multiplexing (`PERF_FORMAT_TOTAL_TIME_ENABLED/RUNNING`) | P06 | `enabled=9732212 running=9732212` + `stat.scale_counter` | VERIFIED_LIVE |
| P08 | P0 | IPC ratio (`stat.compute_ipc_milli`) | P04, P07 | `busy_wl`: `ipc_milli=2972` (matches `perf stat` `2.97`) | VERIFIED_LIVE |
| P09 | P0 | truthful fallback on denied PMU (`--all-mode`) | S07 | all 8 events `status=denied errno=-13 reason=EACCES`, `wall_ns` preserved | VERIFIED_LIVE |
| P13 | P1 | `stat_cli --repeat <N>` min/max/mean/spread `[19]` | P01 | `busy_wl` `runs=5 min=8.38ms max=11.18ms mean=9.71ms spread=2.81ms` | VERIFIED_LIVE |
| P14 | P1 | `hw.cache_references`, `hw.cache_misses`, `cache_miss_milli` | P04 | `busy_wl` `241/50` (`207`‰), `/bin/true` `3439/2157` (`627`‰) | VERIFIED_LIVE |
| P10–P12, P15 | P1 | scope, interval `[17][18]`, aggr, event defs | P0 P | — | UNTESTED |
| P16–P17 | P2 | special PMU, derived metrics `[21]` | P1 P | — | UNTESTED |

## Domain R — Sampling & Analysis (17 IDs)
| ID | Stage | Implementation | Dependency | Evidence | Status |
|---|---|---|---|---|---|
| R01 | P0 | `tools/profile/sample_cli.laras` (real `rip` via `SIGSTOP`+`PTRACE_GETREGS`) | S07, S01 | `hot_a`: `accepted=43`, `hot_b`: `accepted=49` | VERIFIED_LIVE |
| R02 | P0 | bounded GPMDI bucket table + `lost_overflow` accounting | R01 | `lost_overflow=0`, `exit_code=0` | VERIFIED_LIVE |
| R03 | P0 | `sample_cli.laras` `--out` / `--read` LRPS v1 `[25]` | R01 | round-trip `accepted=43`, trunc `partial=1 buckets=2`, bad ver/magic `rc=5` | VERIFIED_OFFLINE |
| R04 | P0 | report grouping (`self`, `unknown`, `lost`) | R01, S02 | `sample_cli` + `sample_verify` (`5/5`) | VERIFIED_LIVE |
| R05 | P0 | real hotspot validation (`hot_a` vs `hot_b`) | R01, R04 | `hot_a` 90.7%/9.3% vs `hot_b` 4.1%/95.9% (expected 92.3%/7.7%) | VERIFIED_LIVE |
| R12 | P1 | `sample_cli --diff <base.lrps> <new.lrps>` | R03 | `hot_a` vs `hot_b`: `target_mismatch=1`, `work_a` `-3/-1`, `work_b` `+9/+6/+8/+14` | VERIFIED_OFFLINE |
| R13 | P1 | `sample_cli --export-json <file.lrps>` | R03 | valid JSON preserving version, hash, accepted, lost, partial, buckets | VERIFIED_OFFLINE |
| R06–R11, R14 | P1 | call chain, attribution `[22][23]`, nav, top, annotate, flamegraph, archive | P0 R | — | UNTESTED |
| R15–R17 | P2 | `perf.data`, advanced rec `[26]`, LBR/PEBS/PT `[24]` | P1 R | — | UNTESTED |

## Domain K — System & Kernel Analysis (14 IDs)
| ID | Stage | Implementation | Dependency | Evidence | Status |
|---|---|---|---|---|---|
| K01–K06 | P1 | trace, sched, off-CPU, I/O `[28]`, lock, mem `[29]` | P0 S, P | — | UNTESTED |
| K07–K14 | P2 | probe, ftrace/BPF, kmem, mem, c2c, kvm, sys-wide `[27][30]`, perf utils | P1 K | — | UNTESTED |

## Domain X — Laras-Specific Advantages (16 IDs)
| ID | Stage | Implementation | Dependency | Evidence | Status |
|---|---|---|---|---|---|
| X01 | X | semantic `Result`/`Option`/`Unit` inspection | ABI | `result_abi_match_verify` (`19/19` O0–O3, `pair_call=15`, `pair_ret=12`) | VERIFIED_LIVE |
| X02 | X | error propagation trace (`?`, LIFO cleanup) | X01 | `qmark_operator_verify` (`18/18`), `gpmdi_h9_cleanup_verify` (`7/7`) | VERIFIED_LIVE |
| X03 | X | ownership/borrow/lifetime `[31]` | GPMDI | static checks only | FIXTURE |
| X04 | X | GPMDI accounting | GPMDI | `stat.gpmdi_stat_alloc/release` | FIXTURE |
| X05 | X | leak & double-release detection | X04 | `gpmdi_h9_cleanup_verify` | FIXTURE |
| X06 | X | D04 zero-allocation verification | X04 | `cp_final_*` `mmap_09=0 munmap_0b=0` (machine-code check) | VERIFIED_OFFLINE |
| X07 | X | source → IR → machine navigation | S02, T09 | `tools/inspect/main.laras` + `e2e_dx_verify` | FIXTURE |
| X08 | X | optimizer pass explanation `[33]` | compiler | — | UNTESTED |
| X09 | X | differential O0 vs O2 | compiler | `result_abi_match_verify` O0–O3 parity | VERIFIED_LIVE |
| X10 | X | compiler profiling & LRT3 `[34]` | `native_cc` | `--timing` phase breakdown in `native_cc.laras` | VERIFIED_LIVE |
| X11 | X | PGO profile binding | `pgo_profile` | existing PGO pipeline | FIXTURE |
| X12 | X | profile-to-debug | R01, D04 | `e2e_dx_verify` model | FIXTURE |
| X13–X15 | X | logical tasks `[10][32]`, reactivity, formal | runtime | — | UNTESTED |
| X16 | X | automated regression harness | harness | `tools/harness/` | FIXTURE |
