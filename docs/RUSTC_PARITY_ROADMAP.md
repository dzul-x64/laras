# Laras ← Rust (`rustc`) Parity Roadmap

Dokumen ini memetakan error, diagnostik, petunjuk (*hints/suggestions*), lint, optimasi IR, serta dukungan editor (Zed & VS Code `.vsix`) dengan referensi langsung ke *shallow sparse copy* `rust-lang/rust` di luar repo (`/home/da578/Documents/Projects/rust_ref`, commit `528ecff`, ukuran `30 MB`).

## Referensi Crate `rustc` (16 crate)

| Crate | Lokasi | Peran untuk Laras |
|---|---|---|
| `rustc_errors` | `rust_ref/compiler/rustc_errors` | Mesin diagnostik: primary/secondary label, `note`/`help`, suggestion, snippet & JSON emitter |
| `rustc_error_codes` | `rust_ref/compiler/rustc_error_codes` | 518 penjelasan panjang kode error `E0xxx` (`--explain`) |
| `rustc_error_messages` | `rust_ref/compiler/rustc_error_messages` | Template pesan error terstruktur |
| `rustc_span` | `rust_ref/compiler/rustc_span` | `Span`, `BytePos`, pemetaan baris/kolom, *edit distance* |
| `rustc_parse` | `rust_ref/compiler/rustc_parse` | Parsing, error recovery, dan petunjuk syntax error |
| `rustc_resolve` | `rust_ref/compiler/rustc_resolve` | Resolusi nama, modul (`use:`), visibilitas, dan saran "did you mean?" |
| `rustc_hir_typeck` | `rust_ref/compiler/rustc_hir_typeck` | Pesan error tipe, argumen, dan mismatch yang kontekstual |
| `rustc_pattern_analysis` | `rust_ref/compiler/rustc_pattern_analysis` | Exhaustiveness & unreachable arm pada `match` |
| `rustc_passes` | `rust_ref/compiler/rustc_passes` | Cek lintas modul: dead code, liveness, entry point `main` |
| `rustc_lint` | `rust_ref/compiler/rustc_lint` | Implementasi lint/warning bawaan |
| `rustc_lint_defs` | `rust_ref/compiler/rustc_lint_defs` | Definisi level lint (`allow` / `warn` / `deny`) |
| `rustc_borrowck` | `rust_ref/compiler/rustc_borrowck` | Ownership, move, borrow, mutability, dan double-free/use-after-free |
| `rustc_mir_dataflow` | `rust_ref/compiler/rustc_mir_dataflow` | Framework analisis dataflow (liveness, definite-init, const-prop, drop/free state) |
| `rustc_mir_transform` | `rust_ref/compiler/rustc_mir_transform` | Pass optimasi MIR (`gvn`, `instsimplify`, `copy_prop`, `dest_prop`, `dse`, `jump_threading`, `inline`, `cost_checker`, dll.) |
| `rustc_const_eval` | `rust_ref/compiler/rustc_const_eval` | Evaluasi konstanta saat compile-time |
| `rustc_abi` | `rust_ref/compiler/rustc_abi` | Layout struct/enum, padding, alignment, dan optimasi ukuran |

> Untuk menambah crate lain nanti (tanpa clone penuh):
> `git -C /home/da578/Documents/Projects/rust_ref sparse-checkout add compiler/<nama_crate>`

---

## Inventaris Laras Saat Ini

- **Kode diagnostik** (`compiler/diagnostics/diagnostics.laras`): 19 kode (`2, 9, 40, 41, 42, 43, 49, 52, 53, 70, 81, 83, 87, 90, 91, 92, 93, 95, 97`) + fallback.
- **Emitter diagnostik** (`compiler/diagnostics/diag.laras`): format tunggal `E2_ERR <code> <line>:<col>`.
- **Pass optimasi IR** (`compiler/ir/tac.laras`): `opt_unified_bb_pass`, `opt_simplify_cfg`, `opt_safe_dce_fn`, `opt_inline_leaf_small`, `opt_licm_iconst`.
- **LSP** (`tooling/lsp/main.laras` & `tooling/lsp/editor.laras`):
  - Sudah ada: diagnostics real-time, hover variabel lokal/parameter, hover & go-to-definition lintas modul (`linux.read`, `editor.ready`), formatting idempoten, completion lengkap (32 keyword asli dari `tokens.laras`, 9 tipe bawaan, `println`, deklarasi `fn`/`struct`/`enum`/`const` lokal).
  - Belum ada: `codeAction` (quick-fix), `signatureHelp`, `inlayHint`, `documentSymbol`/outline, cross-file `references`/`rename`, member completion setelah `.`.

---

## Status Implementasi (2026-12-31)

- **Fase 1 (Diagnostik & Suggestions)**:
  - `[x]` `diagnostic_severity`, `diagnostic_help`, dan `diagnostic_explain` untuk **19 kode `LARAS_*`** di `compiler/diagnostics/diagnostics.laras`.
  - `[x]` `laras explain LARAS_XX` & `laras explain <num>` aktif di `compiler/driver/laras.laras` (terverifikasi pada `LARAS_92` dan `49`).
  - `[x]` Field `"help"` di JSON diagnostics & `\nhelp: ...` di text diagnostics CLI (`compiler/backend/native_image.laras`) dan LSP (`tooling/lsp/main.laras`).
  - `[ ]` Lanjutan: secondary spans, multi-line snippet emitter di CLI, saran *edit distance* (`LARAS_83`/`LARAS_42`), cek exhaustiveness `match`.
- **Fase 2 (Lints & Hints)**:
  - `[x]` Severity dipisah (`error=1`, `warning=2`, `hint=3`) via `diagnostics.diagnostic_severity`.
  - `[x]` Lint `unreachable_code` (`severity: 2`, `tags: [1]`), `redundant_semicolon`, & `unused_mut` (termasuk deteksi parallel swap `a, b = b, a` tanpa false positive) terpasang di `emit_publish_lints` (`tooling/lsp/main.laras`), terverifikasi live (`LSP_VERIFY: PASS (13/13)`).
  - `[ ]` Lanjutan: `unused_variable`, `unused_import`, `dead_code`, `non_snake_case`.
- **Fase 3 (Optimasi IR)**:
  - `[x]` Dual Boolean absorption (`(x & y) | x -> x`, `(x | y) & x -> x` dan simetris) ditambahkan di `opt_unified_bb_pass` (`compiler/ir/tac.laras`), terverifikasi native (`ABSORB_PASS: 84`).
  - `[x]` Baseline benchmark `laras bench examples/cvn_mean/src/main.laras`: `runs=5 mean_ns=640958 min_ns=609148` (`CVN_MEAN_VERIFY: PASS (8/8)`).
  - `[ ]` Lanjutan: `jump_threading`, `early_otherwise_branch`, `dataflow_const_prop`, `dead_store_elimination`, `cost_checker`, audit layout `rustc_abi`, serta benchmark/paritas 3-target penuh per pass baru.
- **Fase 4 (Zed LSP)**:
  - `[x]` Hover & go-to-definition lintas modul (`linux.read`, `editor.ready`), hover variabel lokal & parameter.
  - `[x]` Autocomplete lengkap: 32 keyword asli (`tokens.laras`), 9 tipe bawaan, `println`, deklarasi lokal `fn`/`struct`/`enum`/`const`, **plus member completion setelah `.`** (`linux.` → 35 item termasuk `read`).
  - `[x]` `textDocument/documentSymbol` (Outline & Breadcrumbs Zed).
  - `[x]` `textDocument/inlayHint` (tipe inferensi literal `: u64`, `: string`, `: bool` tanpa false positive pada ekspresi).
  - `[x]` `textDocument/signatureHelp` untuk panggilan berkualifikasi (`linux.read(`).
  - `[x]` `textDocument/codeAction` untuk `LARAS_49`, `LARAS_92`, `LARAS_52`, `LARAS_83`, dan `redundant_semicolon`.
  - `[ ]` Lanjutan: cross-file `references`/`rename`, dan konfirmasi ulang UI Zed.
- **Core & Std Audit (2026-12-31)**:
  - `[x]` `library/` (`core` 1, `alloc` 3, `std` 86 = **90 modul**): `TOTAL_PUB: 399`, `MISSING_DOC: 0`, `laras doc --check` **90/90 PASS**.
  - `[x]` `laras verify std`: **`VERIFY_STD_RC=0`**.
  - `[x]` `laras doctor`: **PASS** (`native execution returned 42`, `LSP_VERIFY: PASS (13/13)`).
  - `[x]` `laras` (ringkasan singkat) vs `laras --help` (daftar lengkap termasuk `run`) dipisah di `compiler/driver/laras.laras`; launcher `/home/da578/.local/bin/laras` diarahkan ke biner aktif.
  - `[x]` `python3 Laras_Check.py`: **`PASS: 2785 controlled clauses`**.
- **Fase 5 (VS Code `.vsix`)**:
  - `[x]` Scaffold lengkap di `extensions/vscode-laras/` (`package.json`, `tsconfig.json`, `src/extension.ts`, `language-configuration.json`, `syntaxes/laras.tmLanguage.json`, `README.md`, `.gitignore`) — semua 4 JSON lulus validasi (`VSCODE_JSON_VALID: PASS (4/4)`).
  - `[ ]` Lanjutan: `npm install && npm run compile && npx @vscode/vsce package` + pengujian di VS Code aktual.

---

## Fase 1 — Diagnostik, Error Codes & Suggestions

Referensi: `rustc_errors`, `rustc_error_codes`, `rustc_error_messages`, `rustc_span`, `rustc_parse`, `rustc_hir_typeck`, `rustc_resolve`, `rustc_borrowck`, `rustc_pattern_analysis`.

- [ ] **Pemetaan 19 kode `LARAS_*`** ke kategori `rustc_error_codes` beserta dokumentasi & perintah `laras explain LARAS_XX` (contoh kode salah vs perbaikan).
- [ ] **Struktur diagnostik multi-bagian** (meniru `rustc_errors/src/diagnostic.rs`):
  - Primary span + secondary span (lokasi deklarasi lama untuk `LARAS_93`, lokasi `free()` pertama untuk `LARAS_52`/`LARAS_53`, lokasi binding immutable untuk `LARAS_49`).
  - Field terpisah untuk `note:` dan `help:`.
- [ ] **Snippet emitter di CLI** (meniru `annotate_snippet_emitter_writer.rs`): tampilkan baris sumber, nomor baris, penanda `^^^^`, dan label inline.
- [ ] **Suggestions & quick-fix terstruktur** (dipakai bersama CLI & LSP `codeAction`):
  - `LARAS_49` (immutable binding) → ubah deklarasi menjadi `mut`.
  - `LARAS_92` (top-level statement seperti `mut x := 0;`) → bungkus ke `fn main() -> u64:` + hapus `;`.
  - `LARAS_83` (unknown name) → saran nama terdekat (*edit distance*, referensi `rustc_resolve` & `rustc_span`).
  - `LARAS_42` (unknown struct field) → daftar field valid / saran terdekat.
  - `LARAS_40` (type mismatch) → tampilkan tipe `expected` vs `found` secara eksplisit (referensi `rustc_hir_typeck`).
- [ ] **Cek exhaustiveness & unreachable arm pada `match`** (referensi `rustc_pattern_analysis`).

---

## Fase 2 — Lints & Petunjuk Proaktif

Referensi: `rustc_lint`, `rustc_lint_defs`, `rustc_passes`, `rustc_mir_dataflow`.

- [ ] Pisahkan severity: `error`, `warning`, dan `hint`.
- [ ] Implementasi lint awal bernilai tinggi:
  - `unused_variable`
  - `unused_mut`
  - `unused_import` (`use:`)
  - `dead_code` (fungsi/const privat tak terpakai)
  - `unreachable_code` (statement setelah `return`/`break`/`continue`)
  - `redundant_semicolon` (mis. `mut x := 0;`)
  - `non_snake_case` / `non_upper_case_globals` (severity `hint`)
- [ ] Integrasikan `warning` & `hint` ke `textDocument/publishDiagnostics` di `laras-lsp` (termasuk tag *unnecessary* untuk kode mati/tak terpakai).

---

## Fase 3 — Optimasi IR & Dataflow (`tac.laras`)

Referensi: `rustc_mir_transform`, `rustc_mir_dataflow`, `rustc_const_eval`, `rustc_abi`.

- [ ] Evaluasi dan adopsi bertahap pass dari `rustc_mir_transform`:
  - `copy_prop.rs` & `dest_prop.rs` — eliminasi copy/temporary redundan.
  - `gvn.rs` — Global Value Numbering lintas basic block.
  - `instsimplify.rs` — algebraic simplification & constant folding tambahan.
  - `dataflow_const_prop.rs` — propagasi konstanta berbasis dataflow (`rustc_mir_dataflow`).
  - `dead_store_elimination.rs` — hapus store/assignment yang tertimpa sebelum dibaca.
  - `jump_threading.rs` & `early_otherwise_branch.rs` — penyederhanaan cabang berantai.
  - `cost_checker.rs` — heuristik biaya untuk `opt_inline_leaf_small`.
- [ ] Audit layout struct/enum (padding & alignment) dengan referensi `rustc_abi`.
- [ ] Setiap pass baru wajib menyertakan:
  - Benchmark sebelum/sesudah (waktu kompilasi, runtime, ukuran binary).
  - Verifikasi paritas hasil lintas target (`Native x64`, `C11`, `WASM`).

---

## Fase 4 — Matangkan Pengalaman Editor (Zed)

Referensi: `extensions/zed-laras` (shim Rust tipis, `rust-toolchain.toml` dipin ke `1.86.0`) + `tooling/lsp/` (Laras murni).

- [ ] **LSP `codeAction`** dari suggestion Fase 1 (quick-fix langsung di Zed).
- [ ] **LSP `signatureHelp`** saat mengetik argumen (mis. `linux.read(`).
- [ ] **LSP `inlayHint`** untuk tipe hasil inferensi binding tanpa anotasi (`x := ...`).
- [ ] **LSP `documentSymbol`** untuk outline & breadcrumb di Zed.
- [ ] **Member completion setelah `.`** (mis. `linux.` menampilkan fungsi/tipe publik dari `linux.laras`).
- [ ] **Cross-file `references` & `rename`**.
- [ ] Verifikasi ulang di Zed UI aktual setelah setiap perubahan LSP & simpan log tanpa error `wasi:cli/exit`.

---

## Fase 5 — Dukungan VS Code (`.vsix`)

- [ ] Reuse biner `laras-lsp` yang sama (tanpa duplikasi logika IDE).
- [ ] Paket ekstensi TypeScript tipis (`vscode-languageclient`) + syntax grammar (`tooling/tree-sitter-laras` atau TextMate) + konfigurasi `laras.serverPath`.
- [ ] Verifikasi paritas fitur dengan Zed: diagnostics, hover, go-to-definition, completion, formatting, dan quick-fix.
