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

## 6. Progres Compiler Internals & Handoff Terbaru (`1a2676b`)
- **Revision / Tested SHA:** `1a2676b` (di atas `a9a4028`, branch `main`, `origin/main` tersinkron).
- **Self-host `laras-native` (`linux-x64`):** `BOOTSTRAP_G2_EQ_G3: PASS` — SHA256 `5cba0ec2b3f7cc5f2f3f7028e67ad409e62035932e120eeb9628be1dd71833f8` (terpasang atomik di `/home/da578/.local/share/laras/laras-native`).
- **Observasi penentu (positif & negatif):**
  - **Impor prefix eksplisit `pkg.<pkg>.<mod>`** ([`compiler/frontend/lexer.laras`](../../compiler/frontend/lexer.laras), [`compiler/semantic/source_graph.laras`](../../compiler/semantic/source_graph.laras)): `pkg.web.router` → `CHECK: OK` (`RC=0`); `pkg.nonexistent.foo` → `LARAS_9` (`RC=9`).
  - **Ekspor `pub const NAME: u64 = <int>` lintas modul** ([`compiler/ir/laras_to_tac.laras`](../../compiler/ir/laras_to_tac.laras)): `router.METHOD_GET` (`1`), `server.BODY_OFFSET` (`32768`), `priv_mod.PUBLIC_VAL` (`99`) → `PUB_CONST_POS_OK` (`RC=0`); non-`pub` `priv_mod.SECRET_VAL` → `LARAS_83` (`RC=83`).
  - **C1 `LARAS_93` stack-slice escape check** ([`compiler/ir/laras_to_tac.laras`](../../compiler/ir/laras_to_tac.laras)): `prev_def_index` + `is_stack_slice_escape` memperbaiki self-loop `op_limit_view(lhs_v, lhs_v, size)`. Parameter `buf` & `slice(buf, 1, 2)` → `OK` (`RC=0`); return `local_buf`, `slice(local_buf, 1, 2)`, & `slice(local_words, 1, 2)` → `LARAS_93` (`RC=93`).
- **Regresi (`exit 0`):** `laras_to_tac_verify` (5 IR eval + ELF/PE), `metaframework_verify` (`15/15`), `web_inventory_verify` (`14/14`), `cms_verify` (`12/12`), `spec_check --check` (`PASS`, `12/12`), `run_layers.laras` (`PASS=33 PASS_SIM=2 REUSED=0 FAIL=0 BLOCKED=4`).
- **Sisa risiko & `BLOCKED` / `LOCKED`:** Windows x64 native (`B11`/`B12`), interaksi UI Zed (`B11`), perangkat fisik Android (`PHYSICAL_APK`), dan `D36 CVN`.
- **Next action:** Opsional — sederhanakan konstanta duplikat di `examples/web/inventory/server_main.laras` agar memakai `router.METHOD_GET` / `server.BODY_OFFSET` langsung, atau lanjutkan verifikasi lintas platform saat perangkat Windows/Zed/Android fisik tersedia.
