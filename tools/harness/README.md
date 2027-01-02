# Native architecture checks

Build the runner from the repository root with the production compiler.
The E1 subset compiler cannot compile this module graph.

```
laras build tools/harness/run_layers.laras runner
./runner --architecture
./runner --architecture --unit tools/harness/run_layers.laras
./runner --architecture --compare old.laras current.laras
./runner --architecture --compare - added.laras
./runner --strict
```

Use the corresponding executable path on Windows. The architecture modes run
inside the native binary. No shell or CI script selects the policies. The layer runner
uses the native environment service to find laras or laras.exe on PATH.
Rebuild the compiler before targeting Windows so list_dir uses the new PE imports.

## Scope

- The default full run and strict run check the resolver and web schema for
  literal references to the moved examples, then lower the web demo, web
  verification, inventory verification, inventory server and proof kernel verification to typed TAC. Web tests also run
  as manifest obligations. An impact trace is scoped and cannot replace this.
- Unit mode takes one repository-relative executable entry point. It uses
  the production source graph, import names, parser and typed TAC verifier.
  It checks named examples dependencies and requires a direct schema import
  from the web verification entry point. These checks cannot prove coverage
  or catch every alias. Public _OFFSET declarations and qualified _OFFSET references in the resolved closure
  fail unit mode. This naming rule does not detect hard-coded byte arithmetic. The import check relies on canonical path spelling.
- Compare mode takes two files. Use a dash for a new file. It scans the
  production lexer's declarations and indentation tokens. The reported
  metrics are largest body in newline tokens, total const declarations and
  constant names ending in _OFFSET and qualified access to those names.
  Growth beyond 60, 10, 0 and 0 respectively
  returns 3 for review. A non-growing legacy file can pass. Smaller functions
  can grow unnoticed when another function dominates the file maximum.
  Compare each changed file with its own prior version, including renames.
  Compare mode neither discovers Git changes nor runs unit mode.
- Unsupported syntax, unreadable input, empty source and reads at the
  1,048,575-byte ceiling return 2 in compare mode. Keep negative lexer
  fixtures and proposed syntax separate from executable source.
- Strict runs bypass cache and reject simulations and unavailable obligations.
  Incremental reuse depends on declared inputs and is for development only.

## Verification boundaries

The compiler lowers directly to typed instructions. This checker does not
construct a separate full AST. Keep compiler token definitions and the
measurement logic aligned when the lexer changes. The comparison budgets
are review triggers, not a semantic proof of readability or performance.

## Native change detection

Run from the repository root. Only the layer checks need Laras on PATH.

```
./runner --affected
./runner --changed
```

The first command walks regular .laras files directly, skips .git and symbolic links, then
fingerprints each Laras root with its resolved sources. The first run lists
all roots. Later runs compare against the previous scan and advance that
snapshot independently of test results. Removed paths are listed separately
in the count. Unresolved roots always appear and never qualify for reuse.
The exit code reports scan completion, not correctness. Check the unresolved
count. The inventory requires a NUL-terminated path list under 61,440 bytes
and 128 KiB of cache space. Paths containing tabs or newlines are rejected.
Dotted paths use a standalone reader only for small import-free sources.

The second command runs incremental manifest checks. It recomputes imported
sources for each runnable obligation and its declared dependency. Unknown
closures are rerun. Both web checks always run. Use a full uncached run for
external data, toolchain or environment changes. These fingerprints are
development hints, not collision-free proofs. Neither command discovers
arbitrary runtime file reads or dependencies outside Laras module resolution.


The runner stores .laras-cache.layers and .laras-cache.layers.sources in the
working directory. It scans untracked and ignored source files too. Keep
build copies outside this tree. The walker supports 32 directory levels,
paths shorter than 512 bytes and directory records with known file types.
The Windows adapter accepts ASCII names under the current CreateFileA ABI.
Unsupported records and overflows abort the scan before the snapshot advances.
See [offset ownership](OFFSET_AUDIT.md) for the reviewed boundaries.

## Native benchmarks

Run from the repository root after rebuilding the runner. The benchmark is
opt-in and independent of the correctness cache. Only run trusted, deterministic
programs that need no arguments or standard input and have no external side effects.
The harness executes each candidate eight times. The capture service limits each
child to roughly five seconds. Status 124 can also be a deliberate program exit.
An unstable capture fails closed with status 2, including when a different
optimization level diverges from the O0 output.

```sh
./runner --bench
./runner --bench compiler/laras_native/enum_aggregate_verify.laras
./runner --bench compiler/laras_native/sccp_mem_verify.laras
./runner --bench compiler/laras_native/sroa_multi_verify.laras
./runner --bench compiler/laras_native/sroa_safety_verify.laras
./runner --bench compiler/laras_native/simd_matrix_verify.laras
./runner --bench compiler/laras_native/pgo_hot_sites_verify.laras
./runner --bench compiler/laras_native/pgo_overflow_sites_verify.laras
./runner --bench compiler/laras_native/lto_verify.laras
./runner --bench compiler/laras_native/incremental_key_verify.laras
./runner --bench tools/harness/benchmark_workload.laras tuned
./runner --bench tools/harness/benchmark_workload.laras --compare ./previous
```

The default entry checks both paths through a join, constant array fields,
a borrowed write, an odd-length in-place XOR and empty through full reductions.
Each native x64 candidate gets one warm-up and seven timed runs. A nonzero exit, changed captured output or capture
of 4096 bytes or more fails the comparison. O0 supplies the reference output.
The runner needs room to exclusively create .laras-bench.exe in the current
directory. Its scratch arena allows images up to 394368 bytes.

| Domain | Measurement |
| --- | --- |
| Compilation | Source graph read through packed image, including timed passes |
| Optimization | TAC transform time and instruction counts (`tac_in`, `tac_out`, `tac_saved`) |
| Frame | `FRAME O3` static stack pressure (`fns`, `max_frame_bytes`, `vreg_slots`, `stack_ops`) from verified TAC via `native_image.frame_metrics` |
| Runtime | `min_ns`, median, lower and upper quartiles (`q1_ns`, `q3_ns`) and `p95_ns` including process launch and capture |
| Memory | Logical output TAC payload, five 64-bit words per instruction, excluding capacity and allocator overhead. Linux x64 also reports peak child RSS in KiB and total minor faults over seven runs |
| Verification | Separate structural TAC check before machine emission |
| Artifact | Packed executable bytes before publication |
| Tooling | Source read, tokenization and architecture scan of the entry |

Times are nanoseconds. Do not add subphase times to compilation time.
The optional second path requests the measured executable with the lowest median.
The runner refuses publication when its upper quartile overlaps any rival's lower
quartile (INCONCLUSIVE, exit 2 when publication was requested). This is a local
selection heuristic. Matching observed outputs cannot establish equivalence for other inputs.
Do not use single build timings as regression thresholds.

Compare mode runs an existing trusted binary from the same workload as a baseline
before compiling the candidates. Use a path without spaces, backslashes or quotes.
Output must match the baseline. A candidate median winner whose lower quartile
exceeds the historical upper quartile triggers REGRESSION and exit 1. Overlapping
intervals remain inconclusive. No binary is published in compare mode.

The Linux capture backend reads wait4 resource usage for the child. RSS includes
process overhead and can reflect the forked parent. Minor faults are OS events,
not CPU cache misses. The compact result stores 24 bits of minor faults per run.
The --affected command reports incremental_scan_ns for dependency discovery and
cache update, separately from compilation.

### Profile and incremental measurements

Linux x64 O3 first emits a training image. It counts visits and fall-throughs
at the first 63 conditional sites in emission order. The runner checks the
training output against the reference and consumes the 1024-byte trailer.
It then reuses the same verified TAC to align hot fused fall-throughs with
at least 128 visits and a majority of fall-throughs. Later sites retain the
ordinary layout. The timed image contains no counters. Direct compiler builds
and Windows use the ordinary layout.

The training process tries Linux perf_event_open for user cycles and retired
instructions. These counts include instrumentation. PERF unavailable means
at least one event could not be opened or read. No estimate is substituted.

- O3 compile_ns includes both emissions and excludes the training run.
  incremental_codegen_ns isolates re-emission after changing the profile.
- --incremental measures transitive input checks, selected builds and execution
  through saving the layer cache. Compare rebuilt and reused counts alongside
  incremental_layers_ns. Web integration entries always run. A changed source
  rebuilds its selected entry as a unit. There is no persistent per-function cache.
