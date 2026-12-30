# Daftar Pekerjaan Ekstensi Zed untuk Laras

Referensi lokal (non-temp) yang sudah diunduh di luar repositori `laras`:

- **Zig** — `/home/da578/Documents/Projects/zed_extensions_ref/zig` (`zed-extensions/zig`, `extension.toml`, `src/zig.rs`, `languages/zig/*`)
- **Dart** — `/home/da578/Documents/Projects/zed_extensions_ref/dart` (`zed-extensions/dart`, `extension.toml`, `src/dart.rs`, `languages/dart/*`)
- **Rust (built-in Zed core)** — `/home/da578/Documents/Projects/zed_extensions_ref/rust/rust.rs` (`zed-industries/zed`, `crates/languages/src/rust.rs`)
- **Python (built-in Zed core)** — `/home/da578/Documents/Projects/zed_extensions_ref/python/python.rs` (`zed-industries/zed`, `crates/languages/src/python.rs`)

> Catatan: Rust dan Python tidak memakai ekstensi eksternal terpisah untuk dukungan inti; keduanya ada langsung di `zed-industries/zed/crates/languages/`.

---

## Perbandingan Singkat Saat Ini

| Komponen | Zig | Dart | Rust / Python (core) | `extensions/zed-laras` Saat Ini |
|---|---|---|---|---|
| Resolusi binary LSP via `LspSettings::for_worktree` | Ya (+ `arguments` + `shell_env`) | Ya (+ `arguments`) | Ya (+ settings/env) | **Belum** (hanya `worktree.which`) |
| `language_server_workspace_configuration` / `initialization_options` | Ya | Ya | Ya | **Belum** |
| `label_for_completion` / `label_for_symbol` | Ya | Ya | Ya | **Belum** |
| `config.toml` | Ada | Ada | Ada | Ada (`tab_size = 4`, brackets dasar) |
| `highlights.scm` | Ada | Ada | Ada | Ada |
| `brackets.scm` | Ada | Ada | Ada | **Belum** |
| `indents.scm` | Ada | Ada | Ada (indentasi blok `:`) | **Belum** |
| `outline.scm` (Breadcrumbs & Go to Symbol) | Ada | Ada | Ada | **Belum** |
| `runnables.scm` + `tasks.json` | Ada | Ada | Ada | **Belum** |
| `textobjects.scm` | Ada | — | Ada | **Belum** |
| `injections.scm` | Ada | Ada | Ada | **Belum** |
| Debug adapter / locator | `zig-locator` | `Dart` DAP | Ada | Opsional (setelah LSP stabil) |

---

## Daftar Tugas Prioritas (Nanti)

### P0 — Resolusi Server & Integrasi Dasar (mengikuti Zig & Dart)
- [ ] Perbarui `extensions/zed-laras/src/lib.rs`:
  - [ ] Baca `LspSettings::for_worktree("laras-lsp", worktree)` terlebih dahulu untuk menghormati `lsp.laras-lsp.binary.path` dan `binary.arguments`.
  - [ ] Teruskan `worktree.shell_env()` pada Linux/macOS (pola `src/zig.rs`).
  - [ ] Fallback ke `worktree.which("laras-lsp")` / `worktree.which("laras-lsp.exe")`.
  - [ ] Berikan pesan error eksplisit jika binary tidak ditemukan.
- [ ] Verifikasi `extensions/zed-laras/extension.toml`:
  - [ ] Pastikan `rev` pada `[grammars.laras]` menunjuk commit grammar terbaru di `main`.
  - [ ] Tambahkan `languages = ["Laras"]` secara konsisten (sudah ada).
  - [ ] Pertahankan build `extension.wasm` bersih dengan `zed_extension_api` versi kompatibel.
- [ ] Uji instalasi *dev extension* di Zed lokal (`/home/da578/.local/bin/zed`) dan cek `~/.local/share/zed/logs/Zed.log`:
  - [ ] `grep -iE "laras|lsp|error|warn" ~/.local/share/zed/logs/Zed.log | tail -n 80`

### P1 — File Query Tree-sitter di `extensions/zed-laras/languages/laras/`
- [ ] `brackets.scm` — penanda pasangan `()`, `[]`, `{}`, `""` untuk rainbow brackets & auto-close.
- [ ] `indents.scm` — indentasi/outdent otomatis untuk blok berbasis `:` (pola Python di `zed-industries/zed`).
- [ ] `outline.scm` — dukungan panel Outline, Breadcrumbs, dan Go to Symbol (`fn`, `pub fn`, `struct`, `enum`, `trait`, `const`).
- [ ] `runnables.scm` + `tasks.json` — tombol Run satu klik pada `fn main()` dan file `*_verify.laras` (`laras run`, `laras check`, `laras test`).
- [ ] `textobjects.scm` — navigasi struktural fungsi/struct/blok.
- [ ] `injections.scm` — opsional (mis. komentar doc markdown / string terstruktur).

### P2 — UX LSP & Sinkronisasi Konfigurasi (mengikuti Zig, Dart, Rust)
- [ ] Implementasikan `language_server_workspace_configuration` di `src/lib.rs` agar perubahan `settings.json` diteruskan ke `laras-lsp`.
- [ ] Implementasikan `label_for_completion` dan `label_for_symbol` agar autocomplete & simbol tampil dengan highlight semantik.
- [ ] Pastikan di sisi `tooling/lsp/main.laras`:
  - [ ] Respons `initialize` **hanya** mengiklankan capability yang benar-benar aktif.
  - [ ] Uji UTF-16, CRLF, emoji span, burst `didChange`, `$/cancelRequest`, `didClose` + reopen, dan formatting 2× idempoten.
  - [ ] Pastikan tidak ada proses `laras-lsp` yatim (*orphan*) setelah editor ditutup.

### P3 — Penutupan B11 (Bukti Editor Aktual)
- [ ] Buka file `.laras` valid dan invalid di UI Zed aktual (Linux, dan Windows bila tersedia).
- [ ] Catat:
  - [ ] Versi Zed, target, path `laras-lsp` yang ter-resolve.
  - [ ] Edit buffer tanpa menyimpan → diagnosis muncul → perbaikan → diagnosis hilang.
  - [ ] Hover, completion, navigation, rename, formatting idempoten, dan kirim seleksi ke REPL tepat sekali.
  - [ ] Metrik idle: CPU, RAM, jumlah write, dan tidak ada child process tertinggal.
