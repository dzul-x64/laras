# L1 — Bahasa, Compiler & Dev Tooling

## 1. Software Utuh Flagship
**Laras Toolchain & Editor Suite**: compiler self-hosted (`laras`), language server (`tools/lsp/`), generator ekstensi editor (`tools/editor_spec/`), serta pengelolaan konteks lintas file (`examples/l1_toolchain/terse_cli/`).

## 2. Peta Domain (`Dxx`) & Kebutuhan Spesifik
| Domain | Folder | Kontrak Utama | Status |
|---|---|---|---|
| D15 Ecosystem | `examples/l1_toolchain/ecosystem` | Katalog modul & kompatibilitas kontrak API antar paket | `DONE` (4/4) |
| D17 Doc Infra | `examples/l1_toolchain/docs` | Generator dokumentasi API & validasi tautan sumber | `DONE` (3/3) |
| D19 Interop | `examples/l1_toolchain/interop` | Boundary FFI / C ABI aman dengan validasi ukuran & ownership | `DONE` (4/4) |
| D20 Package Mgmt | `examples/l1_toolchain/packages` | Resolver dependency, lockfile, dan integritas paket | `DONE` (4/4) |
| D25 Plugin | `examples/l1_toolchain/plugins` | Loader ekstensi terisolasi (capability & batas resource) | `DONE` (4/4) |
| D26 Dev Intel | `examples/l1_toolchain/dev_intel` | Analyzer statis, lint & diagnostik (pola `tools/lsp/`) | `DONE` (3/3) |
| D31 Versioning | `examples/l1_toolchain/versioning` | Semver checker & migrasi kontrak tanpa memutus konsumen | `DONE` (5/5) |
| D35 Syntax | `examples/l1_toolchain/syntax` | Konsistensi sintaks kanonis bahasa (H13, `\(expr)`, koleksi) | `DONE` (2/2) |
| D37 TERSE | `examples/l1_toolchain/terse_cli` | Manajemen konteks ringkas, recovery blob & efisiensi token | `KEEP` |

## 3. Batas Arsitektur & Invariant
- Satu sumber semantik (`compiler/ir/laras_to_tac.laras` + `compiler/semantic/rules.laras`) untuk CLI, REPL, dan LSP.
- Generator ekstensi Zed & VSIX menurunkan file dari `tools/editor_spec/laras-editor.json` tanpa drift.
- Tidak bergantung pada runtime asing atau MSVC pada build native.

## 4. Adverse Cases Wajib
- Mismatch versi/kontrak, dependency hilang/berkonflik, plugin tanpa izin, input FFI melebihi batas, dan drift spesifikasi editor.

## 5. Cara Verifikasi & Status Bukti
- `laras run tools/harness/run_layers.laras` (cakupan `L1`)
- `python3 tools/editor_spec/generate.py --check` (`EDITOR_SPEC_CHECK: OK`)
- `BLOCKED`: uji UI Zed nyata, packaging VSIX, dan build Windows native.
