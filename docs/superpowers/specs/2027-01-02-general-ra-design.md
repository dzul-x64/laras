# Design Spec: General Per-Function Register Allocation (Tahap A + B)

- **Tanggal:** 2027-01-02
- **Status:** Draft (menunggu persetujuan owner)
- **Target utama:** Linux x86-64 (`is_linux == 1`); perilaku Windows x64 (`is_linux == 0`) dan freestanding (`is_linux == 2`) tetap dipertahankan aman.
- **File utama:** `compiler/backend/tac_x64.laras`

## 1. Tujuan & Alasan

Setelah pool slab/freelist `List<u64>` (`648bfa1`), syscall `mmap`/`munmap` turun **99,6%** (`sys` time tinggal `0,088 s`). Bottleneck utama yang tersisa adalah **CPU userspace**:
- Self-compile `laras-native` (985 KB, 192 modul, 691 fungsi, 118.543 TAC ops) mengeksekusi **13,66 miliar instruksi** (~60.000 instruksi/token) di `lower_ns` (`3,49 s`).
- Akar masalah di `compiler/backend/tac_x64.laras`:
  1. `compile_tac_to_x64_string_opt` hanya menyetel `mode = 2` (`allow_nonleaf = 1`) jika `has_extension_ops == 0 and has_sb == 0 and has_arguments == 0 and has_services == 0`.
  2. `function_is_pure_scalar_for_ra` langsung mengembalikan `0` jika ada **satu saja** opcode `>= tac.op_print_string()`.
- Akibatnya, **seluruh 691 fungsi** `laras-native` (dan hampir semua program Laras nyata) menjalankan 100% variabel lokal, counter loop, pointer list/string, dan indeks melalui memori stack (`[rbp - slot]`).

## 2. Goals, Non-Goals, Anti-Goals

### Goals
- **Tahap A (General RA untuk vreg skalar di fungsi mana pun):**
  - Mengaktifkan register allocator callee-saved per-fungsi (`rbx`, `r12`, `r13`, `r14`, `r15`) pada `-O2`/`-O3` di **program nyata** yang memakai list, string, `sb`, argumen CLI, dan host service.
  - Mempercepat **self-compile `laras-native`** dan **kompilasi/eksekusi program pengguna**.
- **Tahap B (Ekstensi `rv_vregs` ke op panas list/string):**
  - Meng-upgrade `list_get`, `list_length`, `list_set`, `string_length`, `string_at` agar membaca/menulis lewat `emit_load_rax_v` / `emit_load_rcx_v` / `emit_store_v_rax`.
  - Membiarkan pointer list/string, panjang, dan indeks loop tetap tinggal di register lintas akses koleksi/string.

### Non-Goals
- Mengubah frontend/TAC IR (`compiler/ir/tac.laras` atau `laras_to_tac.laras`).
- Mengganti allocator menjadi full graph-coloring atau linear-scan global.
- Menambahkan dependency atau backend baru.

### Anti-Goals (dianggap gagal walaupun lebih cepat)
- Clobber pada register runtime (`r14` untuk `sb`/list pool, `r15` untuk env/capture, `r12`/`r13` untuk `argc`/`argv`).
- Ketidaksesuaian fixed-point `G2 != G3`.
- Regresi pada `laras verify std`, `laras doctor`, `LSP_VERIFY`, atau `lto_verify`.

## 3. Aturan Keamanan Register (Invarian Keras)

Indeks register callee-saved di `tac_x64.laras`:
- `0` = `rbx`
- `1` = `r12`
- `2` = `r13`
- `3` = `r14`
- `4` = `r15`

Setiap fungsi yang memakai register `k` **wajib** menyimpan nilainya di prologue (`emit_save_cs_regs`) dan memulihkannya di epilogue (`emit_epilogue_cs`).

Aturan alokasi **register mana yang boleh dipakai** di dalam satu fungsi:
1. **Fungsi leaf** (tidak mengandung `op_call()` dan tidak memakai `op_argc`/`op_arg`/`op_sb_*`/`op_list_new`/`op_list_add`/`op_list_free`/host service yang membaca `r12`–`r15`):
   - **Semua 5 register (`rbx, r12, r13, r14, r15`) aman** — disimpan di prologue, dipulihkan di epilogue sebelum kembali ke caller.
   - Khusus jika fungsi memakai `list_new`/`list_add`/`sb_*`/`training`: `rbx` dikecualikan (atau dilindungi `push`/`pop` lokal di sekitar call stub).
2. **Fungsi non-leaf** (mengandung `op_call()`):
   - Register global runtime **dikecualikan** jika program memakainya secara global:
     - `r12`, `r13` dikecualikan jika `has_arguments == 1`.
     - `r14` dikecualikan jika `has_sb == 1 or has_lists == 1`.
     - `r15` dikecualikan jika `has_services == 1`.
   - `rbx` boleh dipakai selama fungsi tidak mengeksekusi op yang meng-clobber `rbx` (`list_new`, `list_add`, `sb_byte`, `training == 1`).
3. **Fallback aman (Tahap A):**
   - Setiap vreg yang disentuh oleh opcode yang **belum** `rv_vregs`-aware (yaitu masih memanggil `emit_mov_*_slot` / `emit_mov_slot_*`) **diblokir dari promosi ke register** (`blocked_vregs`) — tetap tinggal di stack slot tanpa risiko mismatch antara register dan stack.
   - Setiap opcode `emit_stack_bytes` / `emit_stack_words` / `emit_tail_view` / `emit_word_tail` juga memblokir vreg terkait dari promosi.

## 4. Rancangan Tahap A & Tahap B

### Tahap A: Safe Per-Function RA dengan `blocked_vregs` + `reg_mask`
1. Tambahkan bitmask `allowed_regs` (bit `0..4` untuk `rbx, r12, r13, r14, r15`) yang dihitung per-fungsi di `emit_function_frame` berdasarkan:
   - `is_leaf` (tidak ada `op_call()`),
   - `has_arguments`, `has_sb`, `has_lists`, `has_services`, `training`,
   - apakah fungsi memanggil op yang meng-clobber `rbx` (`list_new`, `list_add`, `sb_byte`, `sb_string`, `sb_flush`).
2. Di `pick_hot_vregs`:
   - Ganti penolakan blanket `function_is_pure_scalar_for_ra == 0` menjadi scan per-fungsi yang mengisi `blocked_vregs` (semua vreg yang dipakai opcode non-`rv_vregs`-aware).
   - Skor vreg tetap memakai bobot `16×` di dalam loop dan `1×` di luar loop.
   - Hanya pilih top-`k` vreg **yang tidak ada di `blocked_vregs`**, lalu petakan hanya ke register yang aktif di `allowed_regs`.
3. Representasi `rv_vregs` tetap kompak dan backward-compatible: jika suatu slot register `r` tidak diizinkan atau tidak dipakai, isi sentinel `999999999` (bukan `vreg` valid), sehingga `reg_of_vreg` tetap mengembalikan indeks fisik `0..4` yang tepat dan `emit_save_cs_regs`/`emit_epilogue_cs` tidak perlu diubah besar-besaran (hanya skip sentinel atau save/restore sesuai bitmask).

### Tahap B: Upgrade Op Panas List/String ke `rv_vregs`
1. Tambahkan overload/parameter `rv_vregs` ke:
   - `emit_operation_list_get` (`list_get`: `dst`, `a1`, `a2`)
   - `op_list_length` (`list_length`: `dst`, `a1`)
   - `emit_x64_list_set` (`list_set`: `a1`, `a2`, `dst`)
   - `op_string_length` (`string_length`: `dst`, `a1`)
   - `emit_operation_string_at` (`string_at`: `dst`, `a1`, `a2`)
2. Hapus opcode-opcode tersebut dari daftar yang menambahkan vreg ke `blocked_vregs`.
3. Pastikan `rax_valid` dan `bc_gen`/`bc_current` tetap di-invalidate untuk `opcode >= tac.op_print_string()` (sudah dilakukan di `emit_instruction_stream` baris 9231).

### Catatan implementasi (`builder-check` internal)
- **Keputusan saya:** simpan sentinel `999999999` pada `rv_vregs` untuk register yang tidak diizinkan? **Lebih bersih:** ubah `reg_of_vreg` agar tetap linear (<= 5 elemen), simpan `cs_regs` paralel atau gunakan `vreg_sent = 4294967295` (`u32 max`) dan lewati save/restore untuk slot sentinel agar tidak membuang instruksi `mov [rbp-...], r14` yang tidak perlu.
- **Keputusan saya:** `emit_function_frame` tetap mengembalikan `cs_save_base` dengan perhitungan `frame_size` yang sama untuk slot fisik `0..4` (`number_cs <= 5`).
- **Keputusan saya:** `op_list_new` / `op_list_add` / `op_list_free` tetap memakai stack slot untuk sementara (Tahap B fokus ke 5 op baca/tulis paling panas); promosi `op_list_add` dipertimbangkan jika hasil `perf stat` masih menunjukkan spill dominan di sana.

## 5. Rencana Verifikasi & Target Keberhasilan

Setelah Tahap A selesai, dan lagi setelah Tahap B selesai:
1. Build **`G1 -> G2 -> G3`** (`-O2` dan `-O0`), wajib **`G2 == G3` byte-identical**.
2. **`sudo perf stat -e cycles,instructions,branches,branch-misses`** pada self-compile `laras-native -O2` (bandingkan terhadap baseline `648bfa1`: `13,66 B` instruksi / `~4,49 s` `-O2`).
3. **Paritas & regresi penuh:**
   - `lto_verify.laras` `-O0` dan `-O2`: `PASS result=48 banner=LTO_SHARED_LITERAL_CHECK`.
   - `laras verify std`: `PASS`.
   - `laras doctor`: `42`.
   - `LSP_VERIFY: PASS (13/13, frames=6)`.
   - `git diff --check`: bersih.
4. **Target:** penurunan instruksi & waktu eksekusi **`>= 25%–50%`** pada self-compile `-O2` dan program uji koleksi/string (sebagai langkah utama menuju target kecepatan kompilasi setara Vlang).
