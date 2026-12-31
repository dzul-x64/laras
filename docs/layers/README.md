# Dokumentasi Lapisan Enterprise Laras (`L1–L5`)

Folder ini memecah 37 domain (`D01–D35` + flagship `D36 CVN`, `D37 TERSE`) ke dalam **5 lapisan sistem** yang masing-masing mewakili 1 software enterprise utuh, sambil tetap menjaga setiap file atomik di `examples/*_dxx/` sebagai spesifikasi kebutuhan.

- Pelacak progres global: [ENTERPRISE_DOMAINS_PROGRESS.md](../ENTERPRISE_DOMAINS_PROGRESS.md)
- Harness orkestrasi (pure Laras): [`tools/harness/run_layers.laras`](../../tools/harness/run_layers.laras)

## Peta Lapisan

| Lapisan | Dokumen | Software Utuh Flagship | Cakupan Domain |
|---|---|---|---|
| **L1** | [L1_TOOLCHAIN.md](L1_TOOLCHAIN.md) | Laras Toolchain & Editor Suite | `D15`, `D17`, `D19`, `D20`, `D25`, `D26`, `D31`, `D35`, `D37` |
| **L2** | [L2_RUNTIME_OS.md](L2_RUNTIME_OS.md) | Deterministik Device & Runtime Controller | `D01`, `D07`, `D08`, `D09`, `D10`, `D18`, `D23` |
| **L3** | [L3_DATA_INFRA.md](L3_DATA_INFRA.md) | Enterprise Order & Inventory Service | `D03`, `D04`, `D05`, `D06`, `D11`, `D12`, `D14`, `D21`, `D24`, `D32` |
| **L4** | [L4_NUMERIC_FORMAL.md](L4_NUMERIC_FORMAL.md) | CVN Numeric & Formal Verification Engine | `D02`, `D13`, `D29`, `D33`, `D34`, `D36` |
| **L5** | [L5_APP_UX.md](L5_APP_UX.md) | Enterprise Workflow & Client Console | `D16`, `D22`, `D27`, `D28`, `D30` |

## Cara Menjalankan Harness
```bash
laras run tools/harness/run_layers.laras         # sweep seluruh L1–L5
```
Hasil harness selalu memisahkan 4 status jujur:
- `PASS` — exit code `0` **dan** marker stdout wajib cocok.
- `PASS (SIM)` — lulus sebagai simulasi deterministik (bukan bukti hardware/bare-metal fisik).
- `FAIL` — exit code non-zero atau marker stdout tidak ditemukan.
- `BLOCKED` — butuh OS/hardware/browser/UI editor yang belum dijalankan di host ini.
