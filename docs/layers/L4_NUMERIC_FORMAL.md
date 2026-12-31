# L4 — Komputasi Numerik, Sains, Spasial & Formal

## 1. Software Utuh Flagship
**CVN Numeric & Formal Verification Engine**: dibangun di atas `examples/l4_numeric_formal/cvn_mean/` (native + WASM) dan `examples/l4_numeric_formal/formal_math/`.

## 2. Peta Domain (`Dxx`) & Kebutuhan Spesifik
| Domain | Folder | Kontrak Utama | Status |
|---|---|---|---|
| D02 ML / Inference | `examples/l4_numeric_formal/ml` | Evaluasi SSE multi-sample, shape/empty guard, batas input | `DONE` (3/3) |
| D13 SciComp | `examples/l4_numeric_formal/scientific` | Solver numerik terverifikasi dengan batas toleransi & overflow trap | `DONE` (3/3) |
| D29 Simulation | `examples/l4_numeric_formal/simulation` | Discrete-event simulation reproducible berbasis seed | `DONE` (2/2) |
| D33 Spatial | `examples/l4_numeric_formal/spatial` | Indeks spasial/geometri dengan batas presisi numerik | `DONE` (3/3) |
| D34 Formal Math | `examples/l4_numeric_formal/formal_math` | Verifikasi properti & proof obligation (`requires`/`ensures`) | `DONE` (3/3) |
| D36 CVN | `examples/l4_numeric_formal/cvn_mean` | Identitas simbol, unit, ketidakpastian, native + WASM | `KEEP` |

## 3. Batas Arsitektur & Invariant
- Mempertahankan identitas sumber, asumsi domain, unit, dan ketidakpastian pada seluruh output CVN.
- Tidak pernah melaporkan kewajiban `UNKNOWN` sebagai `VERIFIED`.
- Kasus pecahan, input kosong, dan simbol ambigu harus diperlakukan eksplisit.

## 4. Adverse Cases Wajib
- Shape mismatch, input kosong, overflow aritmetika (`SIGFPE` trap), nilai di luar domain, ketidakpastian/toleransi terlampaui, dan simbol ambigu.

## 5. Cara Verifikasi & Status Bukti
- `laras run tools/harness/run_layers.laras` (cakupan `L4`)
- Uji WASM & emit-C dijalankan terpisah dengan oracle independen saat mengubah backend.
