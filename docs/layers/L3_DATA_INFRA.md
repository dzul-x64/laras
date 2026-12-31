# L3 — Data, Storage & Infrastruktur Terdistribusi

## 1. Software Utuh Flagship
**Enterprise Order & Inventory Service**: menyatukan pondasi dari `examples/l3_data_infra/inventory/`, `examples/l3_data_infra/business_sim/`, dan eksperimen opt-in `examples/l3_data_infra/gpmdi_pace/` (di atas `PACE`).

## 2. Peta Domain (`Dxx`) & Kebutuhan Spesifik
| Domain | Folder | Kontrak Utama | Status |
|---|---|---|---|
| D03 Database | `examples/l3_data_infra/database` | `Map` stok SKU, idempotensi `tx_id`, WAL counter, rollback migrasi | `DONE` (4/4) |
| D04 Networking | `examples/l3_data_infra/networking` | HTTP/WS/RPC gateway bounded, `Set` idempotency, backpressure | `DONE` (3/3) |
| D05 Distributed | `examples/l3_data_infra/distributed` | Dedup `msg_id`, exponential backoff bounded, quorum check | `DONE` (4/4) |
| D06 Security | `examples/l3_data_infra/security` | Capability transitif, pre-effect denial, redaksi secret, lockout | `DONE` (6/6) |
| D11 Cloud | `examples/l3_data_infra/cloud` | Control-plane deployment plan, preflight gate & rollback | `DONE` (3/3) |
| D12 Observability | `examples/l3_data_infra/observability` | Structured log, counter metrik, trace bounded | `DONE` (4/4) |
| D14 Data Eng | `examples/l3_data_infra/data_eng` | ETL streaming idempoten, validasi skema, dead-letter | `DONE` (3/3) |
| D21 DB Abstraction | `examples/l3_data_infra/db_abstraction` | Repository layer typed di atas SQL/kv | `DONE` (3/3) |
| D24 Search | `examples/l3_data_infra/search` | Indeks terbalik in-memory O(1) dengan query terukur | `DONE` (3/3) |
| D32 Serialization | `examples/l3_data_infra/serialization` | Codec biner/JSON deterministik, tolak input korup | `DONE` (5/5) |

## 3. Batas Arsitektur & Invariant
- Fail-closed sebelum menyentuh state/side-effect (stok, WAL, counter efek host).
- Idempotensi wajib mencegah double-charge/double-apply pada replay jaringan.
- `gpmdi_pace` tetap opt-in/experimental tanpa implicit disk I/O.

## 4. Adverse Cases Wajib
- Race stok 5 vs dua pembelian 4 (1 sukses, 1 ditolak, stok akhir 1), timeout, payload invalid, overload/backpressure, worker hilang, gagal migrasi/rollback, 3 penolakan beruntun (lockout), input korup.

## 5. Cara Verifikasi & Status Bukti
- `laras run tools/harness/run_layers.laras` (cakupan `L3`)
- `BLOCKED`: klaim Windows native NTFS untuk `inventory` (B12) belum diuji di OS Windows asli.
