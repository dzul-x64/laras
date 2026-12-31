# L5 — Aplikasi Pengguna, UX & Otomasi Bisnis

## 1. Software Utuh Flagship
**Enterprise Workflow & Client Console**: antarmuka demo statis `examples/l5_app_ux/gui_sim/` (`index.html`) dipadukan dengan state machine bisnis, otomasi task, i18n, dan validator aksesibilitas.

## 2. Peta Domain (`Dxx`) & Kebutuhan Spesifik
| Domain | Folder | Kontrak Utama | Status |
|---|---|---|---|
| D16 Automation | `examples/l5_app_ux/automation` | Task runner deterministik dengan exit code & audit trail | `DONE` (3/3) |
| D22 Reactive | `examples/l5_app_ux/reactive` | State store & event dispatch deterministik | `DONE` (3/3) |
| D27 i18n | `examples/l5_app_ux/i18n` | Formatter pesan lokal, UTF-8/UTF-16 span & fallback eksplisit | `DONE` (3/3) |
| D28 Accessibility | `examples/l5_app_ux/accessibility` | Validator kontras, label semantik & navigasi keyboard | `DONE` (3/3) |
| D30 Workflow | `examples/l5_app_ux/workflow` | Engine state-machine bisnis (approval, retry, kompensasi) | `DONE` (3/3) |

## 3. Batas Arsitektur & Invariant
- Transisi workflow hanya valid sesuai graph state (tidak boleh lompat status atau double-approve).
- Penanganan teks wajib aman untuk karakter multibyte UTF-8 / UTF-16.
- Aksesibilitas memisahkan kegagalan kontras/fokus dari sekadar keberhasilan render.

## 4. Adverse Cases Wajib
- Transisi state ilegal, retry melebihi batas, teks kosong/emoji/CRLF pada i18n, rasio kontras di bawah ambang minimum, dan task gagal dengan propagasi exit code.

## 5. Cara Verifikasi & Status Bukti
- `laras run tools/harness/run_layers.laras` (cakupan `L5`)
- `BLOCKED`: uji visual/interaksi browser untuk `examples/l5_app_ux/gui_sim/index.html` belum dijalankan oleh harness CLI.
