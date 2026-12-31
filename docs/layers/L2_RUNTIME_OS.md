# L2 — OS, Hardware & Runtime Inti

## 1. Software Utuh Flagship
**Deterministik Device & Runtime Controller**: utilitas sistem/kernel simulasi (`examples/l2_runtime_os/os_kernel/native_kernel/`), firmware loop zero-heap (`examples/l2_runtime_os/embedded_blink/`), dan eksekusi vektor/paralel bounded (`examples/l2_runtime_os/simd_parallel/`).

## 2. Peta Domain (`Dxx`) & Kebutuhan Spesifik
| Domain | Folder | Kontrak Utama | Status |
|---|---|---|---|
| D01 Compute | `examples/l2_runtime_os/compute` | Batch/CPU worker, dispatch guard, budget memori | `DONE` (4/4) |
| D07 Multimedia | `examples/l2_runtime_os/multimedia` | Trim keyframe-aligned & pool buffer frame bounded | `DONE` (4/4) |
| D08 GameDev | `examples/l2_runtime_os/gamedev` | Fixed-timestep loop, cap spiral-of-death, arena per frame | `DONE` (4/4) |
| D09 OS / Kernel | `examples/l2_runtime_os/os_kernel` | Typed phys/virt mapping, alignment 4 KiB, MMIO cap | `DONE` (3/3, **SIM**) |
| D10 Embedded | `examples/l2_runtime_os/embedded` | Ownership pin/DMA, watchdog deadline, ring buffer zero-heap | `DONE` (4/4, **SIM**) |
| D18 Real-time | `examples/l2_runtime_os/realtime` | Scheduler deadline keras dengan bounded latency | `DONE` (3/3) |
| D23 Concurrency | `examples/l2_runtime_os/concurrency` | Worker pool & race guard (skenario kontensi B12) | `DONE` (3/3) |

## 3. Batas Arsitektur & Invariant
- Zero implicit heap pada jalur OS/Embedded; seluruh buffer memiliki batas eksplisit.
- Ownership tunggal untuk pin/DMA/page mapping; cleanup deterministik (H9).
- D09 & D10 selalu diberi label **`PASS (SIM)`** sampai ada bukti boot/board fisik.

## 4. Adverse Cases Wajib
- Shape/empty mismatch, melebihi budget memori, unaligned copy/trim, duplicate page mapping, pin/DMA double ownership, watchdog trip, ring buffer penuh.

## 5. Cara Verifikasi & Status Bukti
- `laras run tools/harness/run_layers.laras` (cakupan `L2`)
- `BLOCKED`: pengujian board embedded fisik & bare-metal boot pada hardware nyata.
