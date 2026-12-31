# Enterprise Domains Progress Tracker (D01–D37)

Dokumen ini melacak progres pengembangan 37 domain Laras di [`examples/`](../examples/) dalam **5 lapisan enterprise (`L1–L5`)** sekaligus **4 gelombang (`10 + 10 + 10 + 7`)**. Nama folder di `examples/` sudah dinormalisasi memakai nama bersih `snake_case` tanpa suffix `_dXX`; kode `D01`–`D37` tetap dipertahankan di sini untuk traceability roadmap.

> **Catatan:** Eksperimen `gpmdi_pace` tetap opt-in di bawah `PACE` / `D03`.

## Standar Siap Enterprise (per domain)
- [x] **Skenario nyata** (input & output bermakna, bukan sekadar smoke angka)
- [x] **Adverse case** (error, batas overflow, rollback, atau penolakan input tidak valid)
- [x] **Biaya & cleanup eksplisit** (bounded memory/buffer, cleanup deterministik H9)
- [x] **Verifikasi aktual** (`laras run tools/harness/run_layers.laras` exit `0` + marker stdout per domain)

---

## Peta Pengelompokan Berdasarkan Lapisan (*Layered Enterprise Architecture*)

| Lapisan | Nama | Folder Lapisan | Software Utuh Acuan | Dokumen |
|---|---|---|---|---|
| **L1** | Bahasa, Compiler & Dev Tooling | `examples/l1_toolchain/` | `laras` CLI + `laras-lsp` + `tools/editor_spec` + `terse_cli` | [L1_TOOLCHAIN.md](layers/L1_TOOLCHAIN.md) |
| **L2** | OS, Hardware & Runtime Inti | `examples/l2_runtime_os/` | `os_kernel/native_kernel/`, `embedded_blink/`, `simd_parallel/` | [L2_RUNTIME_OS.md](layers/L2_RUNTIME_OS.md) |
| **L3** | Data, Storage & Infrastruktur | `examples/l3_data_infra/` | `inventory/` + `business_sim/` (Order & Inventory Service) | [L3_DATA_INFRA.md](layers/L3_DATA_INFRA.md) |
| **L4** | Komputasi, Sains, Spasial & Formal | `examples/l4_numeric_formal/` | `cvn_mean/` (Numeric & Formal Verification Engine) | [L4_NUMERIC_FORMAL.md](layers/L4_NUMERIC_FORMAL.md) |
| **L5** | Aplikasi Pengguna, UX & Workflow | `examples/l5_app_ux/` | `gui_sim/` + Workflow Approval & i18n/A11y Console | [L5_APP_UX.md](layers/L5_APP_UX.md) |

- Indeks lapisan: [docs/layers/README.md](layers/README.md)
- Harness orkestrasi (pure Laras): [`tools/harness/run_layers.laras`](../tools/harness/run_layers.laras)

---

## Gelombang 1 — Fondasi Sistem, Data & Infrastruktur Inti (D01–D10)
| # | Domain | Folder | Status |
|---|---|---|---|
| 01 | Compute | `examples/l2_runtime_os/compute` | `DONE` (4/4) |
| 02 | ML / Inference | `examples/l4_numeric_formal/ml` | `DONE` (3/3) |
| 03 | Database | `examples/l3_data_infra/database` | `DONE` (4/4) |
| 04 | Networking | `examples/l3_data_infra/networking` | `DONE` (3/3) |
| 05 | Distributed | `examples/l3_data_infra/distributed` | `DONE` (4/4) |
| 06 | Security | `examples/l3_data_infra/security` | `DONE` (6/6) |
| 07 | Multimedia | `examples/l2_runtime_os/multimedia` | `DONE` (4/4) |
| 08 | GameDev | `examples/l2_runtime_os/gamedev` | `DONE` (4/4) |
| 09 | OS / Kernel | `examples/l2_runtime_os/os_kernel` | `DONE` (3/3, **SIM**) |
| 10 | Embedded | `examples/l2_runtime_os/embedded` | `DONE` (4/4, **SIM**) |

## Gelombang 2 — Cloud, Observability, Ekosistem & Reaktivitas (D11–D20)
| # | Domain | Folder | Status |
|---|---|---|---|
| 11 | Cloud | `examples/l3_data_infra/cloud` | `DONE` (3/3) |
| 12 | Observability | `examples/l3_data_infra/observability` | `DONE` (4/4) |
| 13 | Scientific Computing | `examples/l4_numeric_formal/scientific` | `DONE` (3/3) |
| 14 | Data Engineering | `examples/l3_data_infra/data_eng` | `DONE` (3/3) |
| 15 | Ecosystem | `examples/l1_toolchain/ecosystem` | `DONE` (4/4) |
| 16 | Automation | `examples/l5_app_ux/automation` | `DONE` (3/3) |
| 17 | Doc Infrastructure | `examples/l1_toolchain/docs` | `DONE` (3/3) |
| 18 | Real-time | `examples/l2_runtime_os/realtime` | `DONE` (3/3) |
| 19 | Interop | `examples/l1_toolchain/interop` | `DONE` (4/4) |
| 20 | Package Management | `examples/l1_toolchain/packages` | `DONE` (4/4) |

## Gelombang 3 — Abstraksi Enterprise, Kolaborasi & Kualitas UX (D21–D30)
| # | Domain | Folder | Status |
|---|---|---|---|
| 21 | DB Abstraction | `examples/l3_data_infra/db_abstraction` | `DONE` (3/3) |
| 22 | Reactive | `examples/l5_app_ux/reactive` | `DONE` (3/3) |
| 23 | Concurrency | `examples/l2_runtime_os/concurrency` | `DONE` (3/3) |
| 24 | Search | `examples/l3_data_infra/search` | `DONE` (3/3) |
| 25 | Plugin | `examples/l1_toolchain/plugins` | `DONE` (4/4) |
| 26 | Dev Intelligence | `examples/l1_toolchain/dev_intel` | `DONE` (3/3) |
| 27 | i18n | `examples/l5_app_ux/i18n` | `DONE` (3/3) |
| 28 | Accessibility | `examples/l5_app_ux/accessibility` | `DONE` (3/3) |
| 29 | Simulation | `examples/l4_numeric_formal/simulation` | `DONE` (2/2) |
| 30 | Workflow | `examples/l5_app_ux/workflow` | `DONE` (3/3) |

## Gelombang 4 — Kontrak Formal, Bahasa & Produk Flagship (D31–D37)
| # | Domain | Folder | Status |
|---|---|---|---|
| 31 | Versioning | `examples/l1_toolchain/versioning` | `DONE` (5/5) |
| 32 | Serialization | `examples/l3_data_infra/serialization` | `DONE` (5/5) |
| 33 | Spatial | `examples/l4_numeric_formal/spatial` | `DONE` (3/3) |
| 34 | Formal Math | `examples/l4_numeric_formal/formal_math` | `DONE` (3/3) |
| 35 | Syntax | `examples/l1_toolchain/syntax` | `DONE` (2/2) |
| 36 | **CVN** *(flagship)* | `examples/l4_numeric_formal/cvn_mean` | `KEEP` |
| 37 | **TERSE** *(flagship)* | `examples/l1_toolchain/terse_cli` | `KEEP` |

---

## Ringkasan Progres
| Gelombang | Rentang | Jumlah | Selesai (`DONE`) | Status |
|---|---|---|---|---|
| 1 | D01–D10 | 10 | 10 | `DONE` |
| 2 | D11–D20 | 10 | 10 | `DONE` |
| 3 | D21–D30 | 10 | 10 | `DONE` |
| 4 | D31–D37 | 7 | 5 | `IN PROGRESS` (`D36`/`D37` flagship terpisah) |
| **Total** | **D01–D37** | **37** | **35** | **`D01–D35 DONE`** |
