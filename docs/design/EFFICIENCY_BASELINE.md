# Efficiency & Memory-First Baseline (Domain 03)

> **Host:** Void Linux x86-64 (measured via Python `time.perf_counter()` and `resource.getrusage(RUSAGE_CHILDREN).ru_maxrss`; `/usr/bin/time` and `strace` are not installed on this host).

## Compile & Run Measurements

| Workload | Exit Code | Wall Time | Output / Notes |
|---|---:|---:|---|
| `cold_check` (`bench.laras`) | `0` | `6.41 ms` | `CHECK: OK` |
| `warm_check` (`bench.laras`) | `0` | `7.47 ms` | `CHECK: OK` |
| `cold_build` (`bench.laras`) | `0` | `9.22 ms` | `186 bytes` native ELF |
| `small_edit_build` (`bench.laras`) | `0` | `3.94 ms` | `242 bytes` native ELF |
| `run_exe` (`./bench`) | `42` | `0.55 ms` | Direct native execution |
| Peak child RSS (compile suite) | — | — | **`14088 KB`** (~13.8 MB) |

## Harness & Spec Check Measurements

| Workload | Exit Code | Wall Time | Output / Notes |
|---|---:|---:|---|
| `run_layers.laras --incremental` (cold) | `0` | `580.5 ms` | `PASS=33 PASS_SIM=2 REUSED=0 FAIL=0 BLOCKED=4` (`PASS_SCOPED`) |
| `run_layers.laras --incremental` (warm) | `0` | **`97.3 ms`** | ~6.0× faster, `REUSED=35` (transitive hash + manifest hash) |
| `run_layers.laras --impact workflow` | `0` | `115.0 ms` | `selected=1 pass=1 fail=0` |
| `run_layers.laras --impact l3_data_infra` | `0` | `256.6 ms` | `selected=10 pass=10 fail=0` |
| `run_layers.laras --strict` | `1` | `97.6 ms` | `FAIL_STRICT (blocked=4)` |
| `spec_check/laras_check.laras -- --check` | `0` | `~143.6 ms` (core) | `SPEC_CHECK_DRIFT: PASS (markdown=3/3, csv=1/1)`, `12/12` |
| Peak child RSS (harness suite) | — | — | **`11956 KB`** (~11.7 MB) |

## `memfd_create` Evaluation (Linux)

- Probe result: **`MEMFD_CREATE: True`** (`os.memfd_create("laras_probe", 0)` succeeded).
- Decision: Keep **AOT on-disk native executables** as the default for user programs (preserves OS execution policy, reproducible hashing, and post-mortem inspection). `memfd_create` is suitable only as an optional scratch/IPC buffer where tmpfs swap behavior is acceptable; it does **not** guarantee zero physical writes (swap & host writes remain outside language guarantees).

## Open Measurement Limits

- Logical write bytes per syscall and exact temporary file counts require `strace` or kernel eBPF counters (not installed on this host). Do not claim zero NAND write amplification.
