# Design Spec: Optimasi 7 Fase Self-Compile (`lower_ns` → `write_ns`)

- **Status:** Approved — Keputusan owner tercatat (2027-01-02)
- **Tanggal:** 2027-01-02
- **Referensi:** [bootstrap-baseline.md](../../benchmarks/bootstrap-baseline.md), [2027-01-02-fast-bootstrap-phase0-phase1-design.md](2027-01-02-fast-bootstrap-phase0-phase1-design.md), [AGENTS.md](../../../AGENTS.md)
- **Baseline:** `main` @ `9457e1a` (setelah Phase 0 & Phase 1; `laras-native` self-compile: `source_bytes=975561`, `modules=192`, `tac_in=117722`)

---

## 1. Peta Prioritas Berdasarkan Angka `--timing` Aktual

| Urutan Prioritas | Fase | Waktu Warm (`-O0` / `-O2`) | Porsi (`-O0` default* / `-O2`) | Target Realistis |
|---:|---|---:|---:|---:|
| **P0 (#1)** | `lower_ns` (`laras_to_tac.compile_modules`) | **10.249 ms / 10.225 ms** | **~90–95% / 56,6%** | **≤ 1.500–2.500 ms** (4×–6×) |
| **P0 (#2)** | `verify_ns` (`tac.tac_verify`) | **6.725 ms / 6.606 ms** | *(skip di `-O0`)* / **36,6%** | **≤ 30–80 ms** (>80×) |
| **P1 (#3)** | `opt_ns` (`tac.optimize_tac`) | **0 ms / 756 ms** | **0% / 4,2%** | **≤ 200–350 ms** (2×–3,5×) |
| **P2 (#4)** | `codegen_ns` (`compile_tac_to_x64_string_opt`) | **352 ms / 359 ms** | **~3% / 2,0%** | **≤ 150–200 ms** (1,8×–2,3×) |
| **P3 (#5)** | `pack_ns` (`pack_elf64_rodata`) | **59 ms / 50 ms** | **~0,5% / 0,3%** | **≤ 10–20 ms** (3×–5×) |
| **P4 (#6)** | `read_ns` (`source_graph.read_modules`) | **22 ms / 20 ms** | **~0,2% / 0,1%** | **≤ 10–15 ms** (1,5×–2×) |
| **P4 (#7)** | `write_ns` (`native_cc.publish` + `write_raw_file`) | **20 ms / 19 ms** | **~0,2% / 0,1%** | **≤ 5–10 ms** (2×–4×) |

**Proyeksi total setelah P0+P1:**
- `-O0` self-compile: **~11,4 s → ~1,8–2,9 s** (lalu menuju **< 1,0 s** setelah P2–P4 & optimasi lanjutan `lower_ns`).
- `-O2` self-compile: **~18,05 s → ~2,0–3,2 s** (turun **6×–9×**).
- `laras_bootstrap install` (fast G1): **30,8 s → ~5–8 s**.

---

## 2. Desain Per Fase

### 2.1 `verify_ns` — 6.725 ms → ≤ 30–80 ms (**P0, ROI Tertinggi**)

**Akar masalah terverifikasi** di [compiler/ir/tac.laras](../../../compiler/ir/tac.laras#L590-L760):
1. `find_fn_pc(ops, dsts, ka1)` melakukan **linear scan seluruh 117.722 instruksi** pada **setiap `op_call`**.
2. `list_has(function_ids, ...)` melakukan linear scan pada setiap `op_fn_begin`.
3. `list_has(defs, ...)` dan `list_has(lbls, ...)` melakukan linear scan di dalam loop setiap instruksi; `defs.add(kdst)` menambah duplikat tanpa deduplikasi sehingga list membengkak seiring panjang fungsi.

**Rancangan perubahan:**
- Bangun **hash map terbuka** `fn_id -> pc` sekali saja di pass pertama `verify_with_location` (menggantikan `find_fn_pc` dan `list_has(function_ids, ...)`).
- Untuk tiap fungsi, pakai **generation-stamped flat array** (atau hash set terbuka ukuran daya-2) untuk `defs` dan `lbls`, sehingga cek & insert keduanya **O(1)** tanpa alokasi ulang per instruksi dan tanpa duplikat `defs`.
- Pertahankan fungsi publik `find_fn_pc` / `find_label_pc` agar pemanggil eksternal tidak berubah.

**Keamanan / Invariant:** Semua kode error verifikasi (`verify_bad_opcode`, `verify_bad_callee`, `verify_bad_label`, `verify_undef_vreg`, `verify_unbalanced_fn`) harus **100% identik** untuk semua input valid maupun invalid.

**Verifikasi:**
- Bandingkan verdict & biner hasil `-O2` identik SHA-256 dengan baseline.
- Jalankan seluruh suite negatif `tac_verify` + `laras verify std`.

---

### 2.2 `lower_ns` — 10.249 ms → ≤ 1.500–2.500 ms (**P0, Bottleneck #1**)

**Akar masalah terverifikasi** di [compiler/ir/laras_to_tac.laras](../../../compiler/ir/laras_to_tac.laras#L4048-L4850):
1. `lower_tokens` menjalankan `expand_lambdas` (baris 4837) dan `expand_generic_and_traits` (baris 4845). Keduanya **menyalin seluruh 975 KB string `source` ke `List<u64>`** (`orig.add(str.at(source, ci))` = ~8 MB per salinan) lalu me-lex ulang seluruh buffer.
2. Pencarian simbol (nama fungsi, struct, local, module prefix) di dalam 5.027 baris `laras_to_tac.laras` dilakukan berulang dengan scan linear dan perbandingan byte-per-byte string span.
3. Belum ada sub-timer di dalam `lower_tokens` untuk memisahkan `lex`, `expand_lambdas`, `expand_generics`, `sig_prepass`, dan `body_lower`.

**Rancangan bertahap:**
- **Langkah A (Sub-profil internal, wajib dulu):** Tambah opsi sub-timing (hanya aktif bila `--timing` dipasang) untuk memecah `lower_ns` menjadi: `lex_ns`, `expand_lambda_ns`, `expand_generic_ns`, `emit_body_ns`.
- **Langkah B (Zero-copy / fast-path ekspansi):**
  - Jangan alokasikan/salin seluruh `orig: List<u64>` bila `has_lambda(kinds) == 0` atau `has_generic_or_trait(kinds) == 0` — pastikan guard berjalan **sebelum** copy.
  - Saat ekspansi aktif, baca byte langsung dari `source` lewat `str.at` hanya pada rentang yang diubah (atau satu kali salin ke `slice<u8>` PACE, bukan `List<u64>` 8× lebih boros).
- **Langkah C (Hash index simbol & local):**
  - Indeks nama fungsi & struct (`name_hash -> first_slot`, chaining) pada pre-pass tanda tangan fungsi agar resolusi panggilan O(1).
  - Indeks variabel lokal per fungsi (hash terbuka / linear-probe kecil) dengan reset O(1) via generation counter.
- **Langkah D (Lexing & array token):** Pastikan `kinds`/`vals`/`sts`/`lens` dipre-alokasi / tumbuh eksponensial tanpa realokasi kecil berulang; hindari pengecekan bounds/helper bertingkat di hot loop `lexer`.

**Verifikasi:**
- Byte-identical SHA-256 pada self-compile `-O0` dan `-O2` serta `lto_verify.laras`.
- `laras verify std` + `laras doctor` lulus penuh.

---

### 2.3 `opt_ns` — 756 ms → ≤ 200–350 ms (**P1**)

**Akar masalah terverifikasi** di [compiler/ir/tac.laras](../../../compiler/ir/tac.laras#L2715-L2749):
- Pada `-O2`, `optimize_tac` memanggil `global_values`, `opt_unified_bb_pass`, `opt_simplify_config`, dan `opt_safe_dce_function`.
- Setiap pass memindai seluruh `117.722` instruksi secara terpisah, dan fungsi-fungsi kecil/besar yang tidak memenuhi syarat tetap memicu alokasi `List<u64>` lokal (`byte_pcs`, `arrays`, tabel temp).

**Rancangan perubahan:**
- Pakai ulang buffer kerja (`List` scratch atau generation-stamped arrays) lintas fungsi dalam `global_values` dan `opt_safe_dce_function`.
- Tambah early-exit per fungsi (mis. lewati `opt_simplify_config` pada fungsi tanpa `op_jmp`/`op_br_false`, lewati `opt_safe_dce_function` pada fungsi ≤ 2 instruksi).
- Profil per pass (`global_values`, `bb_pass`, `simplify_cfg`, `dce`) agar hanya pass paling lambat yang disentuh.

**Keamanan:** Tidak mengubah semantik optimasi SCCP/GVN/SROA/DCE, tidak menonaktifkan fallback konservatif.

---

### 2.4 `codegen_ns` — 352 ms → ≤ 150–200 ms (**P2**)

**Akar masalah terverifikasi** di [compiler/backend/tac_x64.laras](../../../compiler/backend/tac_x64.laras#L9385-L9450):
- Pass pra-cek `si_chk` memindai seluruh `117.722` ops sebelum `emit_instruction_stream` memindai lagi.
- `resolve_relocations` menyelesaikan patch relokasi untuk ribuan fungsi/label; ukuran `code` tumbuh lewat `List<u64>` (8 byte per 1 byte kode mesin!).

**Rancangan perubahan:**
- Ganti `code: List<u64>` dengan **byte buffer teremas** (`slice<mut u8>` dalam arena PACE atau packed array) jika terukur mengurangi alokasi/cache miss 8× — **namun** hanya setelah `lower_ns` dan `verify_ns` selesai (karena `codegen_ns` saat ini hanya 2% waktu total!).
- Pastikan `resolve_relocations` memakai indeks hash `label_index` & `function_index` O(1) (cek apakah ada linear scan tersisa).

---

### 2.5 `pack_ns` — 59 ms → ≤ 10–20 ms (**P3**)

**Akar masalah terverifikasi** di [compiler/backend/tac_x64.laras](../../../compiler/backend/tac_x64.laras#L9477-L9520):
- `pack_elf64_rodata` menyalin `code` (`1.646.203` kata `u64` = ~13 MB) satu per satu lewat `b_u8(out, code.get(index).or(0))` ke `out: List<u64>` (**~13 MB lagi**!) lalu `native_cc.copy_bin_to_buffer` menyalin **lagi** ke `slice<mut u8>` PACE (**3× salinan**!).

**Rancangan perubahan:**
- Tulis header ELF64 (120 B) + `code` + `text_bytes` langsung ke buffer `slice<mut u8>` PACE (hilangkan `out: List<u64>` dan `copy_bin_to_buffer` perantara).
- Ini sekaligus memangkas penggunaan RAM puncak ~25 MB saat *self-compile*.

---

### 2.6 `read_ns` — 22 ms → ≤ 10–15 ms (**P4**)

**Akar masalah terverifikasi** di [compiler/semantic/source_graph.laras](../../../compiler/semantic/source_graph.laras#L170-L232):
- Untuk tiap import, `load_sibling` mencoba hingga **13 direktori** secara berurutan (`compiler/std/`, `library/std/`, `packages/*/`).
- File `source_graph` sudah membaca tiap modul **sekali** ke `sb` (bagus!).

**Rancangan perubahan:**
- Urutkan direktori probe berdasarkan frekuensi nyata (`compiler/frontend/`, `compiler/ir/`, `compiler/backend/`, `library/alloc/`, `library/std/` lebih dulu daripada `packages/*`).
- Opsional (jika diperlukan nanti): cache negatif/direktori per prefix path atau manifest direktori.

---

### 2.7 `write_ns` — 20 ms → ≤ 5–10 ms (**P4**)

**Akar masalah terverifikasi** di [compiler/driver/native_cc.laras](../../../compiler/driver/native_cc.laras#L130-L165) dan [compiler/backend/native_image.laras](../../../compiler/backend/native_image.laras#L420-L454):
- `publish` membuka arena PACE sebesar `bin.len()` (~1,6 MB), menjalankan loop `copy_bin_to_buffer` dari `List<u64>` (1,6 juta iterasi), lalu memanggil `write_raw_file` -> `create_file` + `write_all` + `make_executable` + `close`.

**Rancangan perubahan:**
- Dipasangkan langsung dengan `pack_ns`: tulis langsung dari arena `slice<mut u8>` hasil packing ke `linux.write_all` tanpa salinan `List<u64> -> slice<mut u8>`.
- Pertahankan invariant keamanan: `make_executable` hanya pada fd yang dibuka eksklusif sebelum `close`, dan `unlink_at` pada jalur gagal.

---

## 3. Non-Goals & Batasan

- **Tetap di `main`** (sesuai `AGENTS.md`).
- **Paritas byte wajib:** setiap optimasi di atas harus mempertahankan SHA-256 identik pada `lto_verify.laras` (`-O0` & `-O2`) dan `G2 == G3` pada `laras_bootstrap install --verify`.
- **Tidak mengubah semantik bahasa Laras** maupun melepas check keamanan `tac_verify` di `-O1`/`-O2`/`-O3`.
- **Tidak mengubah `bootstrap/C/snapshot.c`, `pair_pin.txt`, atau `pair_verify.c`.** (Catatan: `tcc 0.9.28rc` sudah terpasang, namun terbukti tidak mendukung `__builtin_*_overflow` dan inline asm 6-register `snapshot.c`; auto-detect `bootstrap.sh` telah diperbaiki ke `clang -> gcc -> cc`.)

---

## 4. Urutan Eksekusi yang Disarankan

1. **Wave 1 (P0):** `verify_ns` (hash map + flat bitset/generation array di `tac.laras`) — risiko rendah, hasil instan **6,7 s → < 80 ms**.
2. **Wave 2 (P0):** `lower_ns` — sub-timing internal dulu, lalu skip/fast-path `expand_lambdas`/`expand_generic_and_traits` dan hash index fungsi/lokal.
3. **Wave 3 (P1):** `opt_ns` — reuse buffer kerja + early-exit fungsi trivial di `tac.laras`.
4. **Wave 4 (P2–P4):** `pack_ns` + `write_ns` direct `slice<mut u8>` write, `codegen_ns` minor cleanup, dan reorder probe `read_ns`.

---

## 5. Keputusan Owner (Terkunci 2027-01-02)

1. **Urutan eksekusi disetujui:** **Wave 1 (`verify_ns`) → Wave 2 (`lower_ns`) → Wave 3 (`opt_ns`) → Wave 4 (`pack_ns`/`write_ns`/`codegen_ns`/`read_ns`)**.
2. **`tac_verify` selalu aktif:** Setelah Wave 1 memangkas `verify_ns` ke **≤ 80 ms**, `tac.tac_verify` dijalankan selalu pada **`-O0` sampai `-O3`** (menghapus perbedaan jalur `-O0` dengan/tanpa `--timing`).
