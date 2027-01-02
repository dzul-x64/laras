# Design Spec: Fast Bootstrap & Self-Compilation (Phase 0 & Phase 1)

- **Status:** Approved — Keputusan owner tercatat (2027-01-02)
- **Tanggal:** 2027-01-02
- **Referensi:** [TODO1.md](../../../TODO1.md), [TODO.md](../../../TODO.md), [README.md](../../../README.md), [Laras_Philosophy.md](../../spec/Laras_Philosophy.md), [AGENTS.md](../../../AGENTS.md)
- **Baseline commit:** `main` @ `4111456dc7e1a59d95a55efb1601a714446908b4`
- **Host audit:** Linux x86-64 (`gcc`, `clang`, `ld`, `mold`, `lld`, `as`, `cmp`, `sha256sum`, `bash`, `sh` tersedia; `tcc` dan `/usr/bin/time` tidak terpasang)

---

## 1. Intensi & Konteks

Mempercepat siklus *bootstrap* dan *self-compilation* Laras di Linux x86-64 secara terukur tanpa mengorbankan determinisme, kemandirian (`Independence`), dan keamanan (`pair_verify`, `G2 == G3` tetap tersedia via `--verify`).

> [!IMPORTANT]
> **Temuan kritis dari audit kode aktual (Phase 0.1):** beberapa asumsi awal di [TODO1.md](../../../TODO1.md) berbeda dari kondisi repo `main` @ `4111456`:
> 1. **`laras-native` sudah sepenuhnya self-hosted tanpa `gcc`/`as`/`ld`.** Backend aktif [tac_x64.laras](../../../compiler/backend/tac_x64.laras) (9.928 LOC) langsung memancarkan kode mesin x86-64 dan membungkus ELF64/PE32+/freestanding di memori.
> 2. **Bottleneck utama bukan toolchain C eksternal**, melainkan waktu eksekusi `laras-native` saat *self-compile* (11,39 s `-O0` / 18,73 s `-O2`) yang dijalankan **3 kali beruntun** (`G1 -> G2 -> G3`) pada [laras_bootstrap.laras](../../../tools/bootstrap/laras_bootstrap.laras), ditambah kompilasi [snapshot.c](../../../bootstrap/C/snapshot.c) (81.411 LOC) dengan `-O2` dan rebuild ganda E1 di [bootstrap.sh](../../../bootstrap/C/bootstrap.sh).
> 3. **Bug laten ditemukan:** [laras_bootstrap.laras](../../../tools/bootstrap/laras_bootstrap.laras) hanya menyalin **16 modul** (`command_stage` dan `stage_compiler_into_suffix`), padahal [native_image.laras](../../../compiler/backend/native_image.laras) kini mengimpor `fn_cache.laras` dan [native_cc.laras](../../../compiler/driver/native_cc.laras) mengimpor `pgo_profile.laras` (**18 modul**).

---

## 2. Hasil Audit Phase 0.1

### 2.1 Peta File Kompiler & Bootstrap

| Komponen | Path | LOC | Output / Peran Aktual | Subprocess Eksternal |
|---|---|---:|---|---|
| C bootstrap seed | `bootstrap/C/snapshot.c` | 81.411 | C11 snapshot E1 (`laras-snapshot-meta/2`) | Dikompilasi via `$CC -std=gnu11 -O2` |
| C bootstrap launcher | `bootstrap/C/bootstrap.sh` | 75 | Validasi pin (`pair_verify.c`), bangun `seed`, `native1`, `native2`, `cmp`, smoke test | `$CC`, `cmp`, `sha256sum`, `mkdir` |
| E1 bootstrap compiler | `bootstrap/E1/src/app/main.laras` | 6.266 | Subset Laras 0.5 -> ELF64 x86-64 statis langsung | Tidak ada saat compile; `fork`+`execve` hanya untuk subcommand `run` |
| Pure-Laras bootstrap tool | `tools/bootstrap/laras_bootstrap.laras` | 456 | `stage`, `regenerate`, `install`, `recover` | `OP_RUN_COMMAND = 422` (`/bin/sh -c`) memanggil `mkdir`, `cp`, `rm`, `cmp`, `chmod`, `mv`, `laras-native` |
| Driver native (`laras-native`) | `compiler/driver/native_cc.laras` | 205 | CLI native -> ELF64 / PE32+ / freestanding | **Tidak ada** (`gcc`/`as`/`ld` nol) |
| Driver penuh (`laras`) | `compiler/driver/laras.laras` | 5.016 | CLI (`new`, `check`, `build`, `run`, `verify`, `doctor`, LSP) | `host_op` (37 situs), memanggil `laras-native` |
| Image orchestrator | `compiler/backend/native_image.laras` | 454 | `prepare_program`, `emit_program`, `write_raw_file`, `CLOCK_NS = 419` | **Tidak ada** |
| Backend x86-64 + ELF/PE | `compiler/backend/tac_x64.laras` | 9.928 | Emisi byte x86-64, `pack_elf64*`, `pack_pe32plus*` | **Tidak ada** (emisi syscall `fork`/`execve` hanya untuk program target) |
| Host runtime stubs | `compiler/backend/host_x64.laras` | 1.443 | Runtime Linux/Windows/freestanding | **Tidak ada** |
| IR / Lowering | `compiler/ir/laras_to_tac.laras` | 5.027 | Parse + semantic + lowering ke TAC | **Tidak ada** |
| IR Optimizer / Verifier | `compiler/ir/tac.laras` | 2.749 | SCCP/GVN/SROA/DCE/inlining/verifier | **Tidak ada** |
| IR Collections / State | `compiler/ir/tac_collections.laras`, `tac_state.laras` | 676 | Struktur data TAC | **Tidak ada** |
| Frontend & Semantic | `compiler/frontend/*` (1.464), `compiler/semantic/*` (788), `compiler/diagnostics/*` (216) | 2.468 | Token, lexer, consts, source graph, rules, diag | **Tidak ada** |
| Modul tambahan aktif | `compiler/backend/fn_cache.laras` (226), `pgo_profile.laras` (195) | 421 | Cache IR disk & codec PGO v2 (**hilang di daftar 16-file `laras_bootstrap.laras`**) | **Tidak ada** |
| Backend sekunder (non-default) | `tac_c11.laras` (518), `tac_wasm.laras` (1.154) | 1.672 | Emisi C11 opsional & WASM | Tidak ada |
| Modul standalone LTO (belum di CLI) | `ir_unit.laras` (180), `ir_linker.laras` (117) | 297 | Codec `.laras-ir` & linker multi-unit | Tidak ada |

### 2.2 Pengukuran Awal (Non-Destruktif di `/tmp`)

Pengukuran awal `laras-native` *self-compile* (18-file closure, Linux x86-64, `/tmp/laras-v3-dir/laras-native`):

| Mode | Wall time | Ukuran biner | Subprocess eksternal |
|---|---:|---:|---|
| `-O0` | **11.387 ms** (~11,4 s) | 1.620.675 B | 0 |
| `-O2` | **18.729 ms** (~18,7 s) | 1.500.257 B | 0 |

Implikasi langsung: `install` / `regenerate` penuh (`G1 -> G2 -> G3`) membutuhkan minimal **~34 s** hanya untuk 3× `laras-native -O0` (sebelum kompilasi `laras` CLI dan `laras-lsp`).

### 2.3 Ketersediaan Tool di Host Audit

- **Ada:** `gcc`, `clang`, `ld`, `mold`, `lld`, `as`, `cmp`, `sha256sum`, `bash`, `sh`.
- **Tidak ada:** `tcc` (TinyCC), `/usr/bin/time`. (Gunakan `date +%s%N` atau `CLOCK_NS = 419` internal untuk benchmark.)

### 2.4 Keputusan Aturan & Arah

- **Branch (`main` only):** Ditetapkan owner tetap di `main` (konsisten dengan [AGENTS.md](../../../AGENTS.md), mengesampingkan saran worktree di [TODO1.md](../../../TODO1.md) §7).
- **Phase 2/3 ditunda:** Revisi target Phase 2/3 ditunda sampai angka `--timing` dari Phase 0.2 keluar.

---

## 3. Tujuan, Non-Goals, dan Anti-Goals

### Goals (Phase 0 & Phase 1)
1. **Observabilitas akurat (0.2):** Flag `--timing` pada `laras-native` yang melaporkan waktu nanodetik/milidetik per fase dan throughput tanpa mengubah output biner saat mati maupun hidup.
2. **Baseline reproducible (0.3):** Dokumen `docs/benchmarks/bootstrap-baseline.md` berisi angka *cold* & *warm* aktual untuk `bootstrap/C/bootstrap.sh`, `laras_bootstrap.laras`, `laras-native` self-compile, dan `examples/` representatif.
3. **Quick win 2x–3x tanpa rombak backend (1.1–1.2):** Jalur default hanya membangun 1 generasi (`native1` di `bootstrap.sh`, `G1` di `laras_bootstrap.laras`); uji reproduksibilitas (`native1 == native2`, `G2 == G3`) dipindah ke `--verify`.
4. **Perbaikan closure 18 modul:** Sinkronkan `command_stage` dan `stage_compiler_into_suffix` di `tools/bootstrap/laras_bootstrap.laras` agar menyertakan `fn_cache.laras` dan `pgo_profile.laras`.
5. **Deteksi cepat C compiler (1.4):** `bootstrap/C/bootstrap.sh` mendeteksi `tcc` -> `clang` -> `gcc` bila `$CC` tidak diset, dan memakai `-O0` secara default (tetap mendukung `-O2` via env atau `--verify`).

### Non-Goals
- Mengubah `bootstrap/C/pair_pin.txt`, `bootstrap/C/pair_verify.c`, atau `bootstrap/C/snapshot.c`.
- Menambah target non-Linux / non-x86-64.
- Merombak `tac_x64.laras` (sudah direct x86-64 ELF64) atau menulis ulang allocator/sysroot cache (cakupan Phase 2).
- Mengubah semantik bahasa Laras atau melemahkan verifikasi di mode `--verify`.

### Anti-Goals
- Mengabaikan/melewati `pair_verify` pada `bootstrap/C/bootstrap.sh` demi kecepatan (integritas pin wajib tetap jalan di semua mode).
- Menghapus kemampuan verifikasi determinisme (`G2 == G3` / `native1 == native2`).
- Mengklaim hasil *unrun* (mis. `tcc` yang tidak terpasang di host ini) sebagai terverifikasi.

---

## 4. Desain Phase 0 (0.2 `--timing` & 0.3 Baseline)

### 4.1 Instrumentasi Fase di `compiler/backend/native_image.laras`

`native_image.laras` sudah memiliki `const CLOCK_NS: u64 = 419` dan mekanisme `samples` (seed 1 kata). Kita perluas menjadi pencatatan terstruktur per fase (overhead nol saat `samples.len() == 0`):

| Indeks `samples` | Fase | Sumber di kode |
|---|---|---|
| `1` | `read_modules_ns` | Sekitar `source_graph.read_modules` (dicatat di `native_cc.laras`) |
| `2` | `tac_in_ops` | `ops.len()` sebelum optimasi |
| `3` | `compile_modules_ns` | `laras_to_tac.compile_modules` (lex + parse + resolve + lower) |
| `4` | `tac_out_ops` | `ops.len()` sesudah optimasi |
| `5` | `optimize_ns` | `tac.optimize_tac` + `retain_program` (0 pada `-O0`) |
| `6` | `verify_ns` | `tac.tac_verify` |
| `7` | `dedup_ns` | `dedup_strings` (0 jika `< -O3`) |
| `8` | `codegen_ns` | `tac_x64.compile_tac_to_x64_string_opt` |
| `9` | `pack_ns` | `pack_elf64*` / `pack_pe32plus*` |
| `10` | `write_ns` | `native_image.write_raw_file` |
| `11` | `total_ns` | Total dari `read_modules` hingga `write_raw_file` selesai |

> **Catatan kompatibilitas (keputusan desain builder):** Jika pemanggil lama (`tools/harness/benchmark.laras`) mengharapkan layout `samples` lama, pisahkan menjadi array `timings` baru atau fungsi `build_measured_timed(...)` agar tidak mematahkan harness `--bench` yang sudah lulus.

### 4.2 Flag `--timing` di `compiler/driver/native_cc.laras`

- Parse flag `--timing` di loop opsi ekor yang sama dengan `-O*`, `--fn-cache`, `--pgo-profile` (tidak menggeser `argv[1..3]`).
- Saat `--timing` aktif, cetak satu baris terstruktur ke stdout (setelah file output selesai ditulis dan diverifikasi):
  ```text
  TIMING target=<t> opt=O<n> source_bytes=<B> modules=<M> tac_in=<I> tac_out=<O> artifact_bytes=<A> read_ns=<..> lower_ns=<..> opt_ns=<..> verify_ns=<..> codegen_ns=<..> pack_ns=<..> write_ns=<..> total_ns=<..>
  ```
- Catat `bytes_per_sec` atau `tac_per_sec` dari `source_bytes` dan `total_ns` di laporan baseline.
- **TDD (RED -> GREEN):** Tambahkan tes verifikasi yang memeriksa (a) `--timing` mencetak semua kunci wajib dengan nilai `>= 0` dan `total_ns >= codegen_ns`, (b) byte biner output dengan dan tanpa `--timing` identik 100% (SHA-256 sama).

### 4.3 Baseline `docs/benchmarks/bootstrap-baseline.md` (Phase 0.3)

Rekam *cold* (direktori temp baru) dan *warm* (eksekusi ke-2 pada direktori/cache OS hangat) untuk:
1. `bootstrap/C/bootstrap.sh` (baseline saat ini: `-O2` + double-build E1 + sampel).
2. `tools/bootstrap/laras_bootstrap.laras install` (setelah perbaikan closure 18-file dicatat terpisah bila baseline awal gagal karena bug 16-file!).
3. `laras-native` self-compile (`-O0` dan `-O2`) dengan `--timing`.
4. `laras check` & `laras build` pada starter `Hello, LARAS!` dan sampel `examples/` representatif.

---

## 5. Desain Phase 1 (Quick Wins: 1.1–1.4)

### 5.1 `bootstrap/C/bootstrap.sh` (1.1 & 1.4)

- **Argumen:** `bootstrap/C/bootstrap.sh [--verify] [workdir]` (urutan fleksibel atau `--verify` opsional sebelum/sesudah `workdir`).
- **Auto-detect `CC` (1.4):** jika `CC` belum diset oleh user:
  - Cek berurutan `tcc` -> `clang` -> `gcc` -> `cc`.
  - Default `CFLAGS`: `-std=gnu11 -O0` pada mode cepat; gunakan `-std=gnu11 -O2` hanya pada `--verify` atau bila `LARAS_BOOT_CFLAGS` diset eksplisit.
  - Catatan `mold`/`lld`: tidak relevan untuk `laras-native` (tidak memakai linker eksternal), dan opsional hanya untuk link `seed` bila diperlukan (`-fuse-ld=mold` bila `clang` + `mold`).
- **Mode default (cepat):**
  1. Validasi pin (`pair_verify.c` + `pair_pin.txt`) — **tetap wajib**.
  2. Kompilasi `snapshot.c` -> `$work/seed` dengan `$CC -std=gnu11 -O0`.
  3. Jalankan `$work/seed` membangun `$work/native1` (1 kali build saja).
  4. Cetak `C_BOOTSTRAP_FAST: PASS`.
- **Mode `--verify`:**
  - Sama dengan alur lama: bangun `seed`, `native1`, `native2`, `cmp native1 native2`, dan smoke test `new/check/build/run` -> `C_BOOTSTRAP: PASS`.

### 5.2 `tools/bootstrap/laras_bootstrap.laras` (1.2 + Perbaikan Closure 18-File)

- **Perbaikan wajib:** Tambahkan `compiler/backend/fn_cache.laras` dan `compiler/backend/pgo_profile.laras` ke `command_stage` dan `stage_compiler_into_suffix` (**16 -> 18 modul**).
- **Mode default `regenerate` / `install`:**
  - Bangun `laras-native` **1 generasi** (`G1`, `-O0`), langsung bangun `laras` CLI & `laras-lsp` dari `G1`, lalu publikasikan secara atomik (`mv -nT`).
  - Memangkas 2× rebuild redundan `laras-native` (**estimasi penghematan ~22–23 detik** dari ~34 detik di langkah `laras-native`).
- **Mode `--verify` (`regenerate --verify ...` / `install --verify ...`):**
  - Jalankan rantai penuh `G1 -> G2 -> G3`, `cmp -s g2 g3`, baru publikasikan `g3`.
  - Pertahankan flag `--fast` sebagai alias kompatibilitas ke jalur default 1-generasi.

### 5.3 One-Shot Bootstrap (1.3) — Keputusan Owner: `laras-native` + `laras` CLI Penuh (Tanpa E1)

Owner menetapkan jalur **One-Shot Bootstrap** (`--install` pada [bootstrap.sh](../../../bootstrap/C/bootstrap.sh)) langsung memakai **`laras-native` + `laras` CLI versi penuh** dan **tidak lagi memakai E1**.

- Entry-point `bootstrap/C/bootstrap.sh --install [dest]`:
  1. Cari seed `laras-native` (dari env `LARAS_SEED`, argumen eksplisit, atau `command -v laras-native`).
  2. Jika tidak ditemukan, **berhenti eksplisit dengan pesan error** (exit non-zero) — **tidak** fallback ke E1.
  3. Jika ditemukan, jalankan build/instalasi 1 generasi (`laras-native` 18-file closure → `laras` CLI + `laras-lsp` + stdlib) secara atomik ke `<dest>` (default `$HOME/.local/opt/laras`).
- **Catatan keamanan repo:** File historis `bootstrap/C/snapshot.c`, `bootstrap/C/pair_verify.c`, `bootstrap/C/pair_pin.txt`, dan `bootstrap/E1/` **tidak dihapus** dalam Phase 0–1; mode legacy E1 tetap bisa dijalankan secara eksplisit jika diperlukan, namun tidak dipakai oleh `--install` maupun alur utama.

---

## 6. Keputusan Owner (Terkunci 2027-01-02)

1. **Branch/worktree:** Tetap kerjakan di **`main`** (selaras dengan `AGENTS.md`).
2. **One-Shot Bootstrap (1.3):** Gunakan **`laras-native` + `laras` CLI versi penuh**; jangan pakai E1 lagi di jalur instalasi/bootstrap utama.
3. **Default `CFLAGS` `bootstrap/C/bootstrap.sh`:** Ubah default ke **`-O0`** (dengan auto-detect `tcc` → `clang` → `gcc`) dan simpan **`-O2` + double-build** untuk `--verify`.
4. **Revisi Phase 2/3:** Ditunda sampai angka `--timing` dari **Phase 0.2** tersedia.

---

## 7. Exit Gates Phase 0 & Phase 1

- **Phase 0 Exit Gate:**
  - `laras-native --timing` lulus tes unit/paritas (SHA-256 identik dengan/tanpa `--timing`).
  - `docs/benchmarks/bootstrap-baseline.md` terisi angka *cold* & *warm* aktual dan bottleneck >50% waktu total teridentifikasi.
- **Phase 1 Exit Gate:**
  - `bootstrap/C/bootstrap.sh` default >= 2,0× lebih cepat dari baseline `-O2` + double-build; `bootstrap/C/bootstrap.sh --verify` tetap lulus `C_BOOTSTRAP: PASS`.
  - `laras_bootstrap install` (18-file closure, 1 generasi) >= 2,0× lebih cepat dari baseline 3 generasi; `laras_bootstrap install --verify` tetap lulus `G2 == G3 byte-identical`.
  - Seluruh tes terkait dan `laras verify std` / `laras doctor` tetap lulus.
