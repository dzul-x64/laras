# General Per-Function Register Allocation (Tahap A + B) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Mengaktifkan alokasi register callee-saved per-fungsi (`rbx`, `r12`, `r13`, `r14`, `r15`) pada `-O2`/`-O3` di program nyata yang memakai list/string/host ops (Tahap A), lalu meng-upgrade 5 op panas list/string ke `rv_vregs` (Tahap B) agar instruksi dan waktu kompilasi/eksekusi turun signifikan.

**Architecture:** Tambahkan bitmask `allowed_regs` dan daftar `blocked_vregs` per-fungsi di `compiler/backend/tac_x64.laras` tanpa mengubah frontend/TAC IR. Setiap slot register fisik yang tidak dipakai atau tidak diizinkan diberi sentinel `4294967295` dan dilewati pada save/restore prologue/epilogue. Setelah Tahap A lolos fixed-point `G2 == G3` dan seluruh suite verifikasi, Tahap B memindahkan `list_get`, `list_length`, `list_set`, `string_length`, dan `string_at` ke `emit_load_rax_v`/`emit_load_rcx_v`/`emit_store_v_rax` dan menghapusnya dari `blocked_vregs`.

**Tech Stack:** Laras native compiler (`laras-native`), x86-64 ELF64 backend (`compiler/backend/tac_x64.laras`), `perf stat`.

**Spec:** `docs/superpowers/specs/2027-01-02-general-ra-design.md`

## Global Constraints

- Target utama: Linux x86-64 (`is_linux == 1`); Windows x64 (`is_linux == 0`) dan freestanding (`is_linux == 2`) tetap mempertahankan perilaku aman.
- Dilarang mengubah `compiler/ir/tac.laras`, `compiler/ir/laras_to_tac.laras`, `bootstrap/C/`, atau `bootstrap/E1/`.
- Dilarang meng-clobber register global runtime (`r14` untuk `sb`/list pool, `r15` untuk env/capture, `r12`/`r13` untuk `argc`/`argv`).
- Setiap perubahan wajib menjaga fixed-point `G2 == G3` byte-identical, `lto_verify` `-O0`/`-O2` PASS, `laras verify std` PASS, `laras doctor` 42, `LSP_VERIFY: PASS (13/13, frames=6)`, dan `git diff --check` bersih.
- Rebuild `laras-native` selalu ke `/tmp/laras-native.g*` lalu `mv` (jangan overwrite binary yang sedang berjalan).

## Review Focus

1. **Fungsi leaf yang memakai `list_new`/`list_add`/`sb_byte`/`training`:** `rbx` (`reg=0`) bisa di-clobber stub allocator/builder — harus dikecualikan dari `allowed_regs` di fungsi tersebut.
2. **Fungsi non-leaf di program dengan `has_arguments`/`has_sb`/`has_lists`/`has_services`:** callee mungkin membaca register global `r12`/`r13`/`r14`/`r15` — harus dikecualikan dari `allowed_regs` pada fungsi non-leaf sesuai flag global.
3. **Vreg yang dipakai campuran oleh op `rv_vregs`-aware (ALU/cmp/copy) dan op non-`rv_vregs`-aware (`list_add`, `fs_read`, `struct_set`, dll.):** di Tahap A, vreg itu wajib masuk `blocked_vregs` dan tetap di stack slot tanpa mismatch.
4. **Prologue/epilogue dengan slot sentinel (`4294967295`):** `emit_save_cs_regs` dan `emit_epilogue_cs` wajib melewati slot sentinel agar tidak melakukan save/restore yang tidak perlu; `rv_vregs.len()` tetap `<= 5`.
5. **Caching `rax_valid` dan `bc_gen`:** setelah op `list_set`/`list_get`/`string_at` yang mungkin men-trap atau mengubah `rax`/`rcx`, `rax_valid` harus tetap `0` dan `bc_current` harus bertambah (sudah dijaga di baris 9231 `emit_instruction_stream`).

---

### Task 1: Helper `allowed_regs`, `blocked_vregs`, dan sentinel-safe save/restore (Tahap A)

**Files:**
- Modify: `compiler/backend/tac_x64.laras:2995-3055` (`reg_of_vreg`, `emit_save_cs_regs`, `emit_epilogue_cs`)
- Modify: `compiler/backend/tac_x64.laras:3130-3240` (`function_is_pure_scalar_for_ra`, `pick_hot_vregs`)
- Modify: `compiler/backend/tac_x64.laras:9095-9115` (`emit_function_frame`)
- Modify: `compiler/backend/tac_x64.laras:9200-9265` (`emit_instruction_stream` caller)
- Modify: `compiler/backend/tac_x64.laras:9425-9445` (`compile_tac_to_x64_string_opt` packing flag `runtime_flags`)

**Interfaces:**
- Consumes: `ops`, `dsts`, `a1s`, `a2s`, `is_linux`, `opt_level`, `has_arguments`, `has_sb`, `has_lists`, `has_services`, `training`
- Produces:
  - `fn ra_allowed_regs(ops: List<u64>, start_i: u64, is_linux: u64, training: u64, runtime_flags: u64) -> u64` (bitmask bit `0..4` untuk `rbx, r12, r13, r14, r15`)
  - `fn opcode_uses_stack_slots(opcode: u64) -> u64` (`1` jika opcode belum `rv_vregs`-aware, `0` jika sudah)
  - `fn pick_hot_vregs(ops: List<u64>, dsts: List<u64>, a1s: List<u64>, a2s: List<u64>, start_i: u64, max_k: u64, allowed_mask: u64, mut rv_vregs: List<u64>) -> u64`
  - `rv_vregs` berisi vreg valid di slot fisik `k` yang aktif, atau sentinel `4294967295` di slot fisik yang dilewati.

- [ ] **Step 1: Tambahkan sentinel check pada `emit_save_cs_regs` dan `emit_epilogue_cs`**
  - Ubah signature menjadi menerima `rv_vregs: List<u64>` dan lewati save/restore bila `rv_vregs.get(key_item).or(4294967295) == 4294967295`.
  - Di `emit_instruction_stream`, kirim `rv_vregs` ke `emit_epilogue_cs`.
  - Di `emit_function_frame`, kirim `rv_vregs` ke `emit_save_cs_regs`.
  - Pastikan `vector_prefix` di `op_label` memeriksa `has_active_cs_reg(rv_vregs) == 0` (bukan hanya `rv_vregs.len() == 0`).

- [ ] **Step 2: Implementasikan `ra_allowed_regs` dan `opcode_uses_stack_slots`**
  - `runtime_flags`: bit 0 = `has_arguments`, bit 1 = `has_sb or has_lists`, bit 2 = `has_services`, bit 3 = `has_extension_ops`.
  - Hanya aktif pada `is_linux == 1` (Windows/freestanding tetap memakai behavior lama `allow_nonleaf`).
  - Pada `is_linux == 1`:
    - Scan fungsi `start_i + 1 .. op_fn_end`: deteksi `has_call`, `clobbers_rbx` (`list_new`, `list_add`, `list_free`, `sb_byte`, `sb_string`, `sb_flush`, `training == 1`), `uses_args` (`argc`, `arg`), `uses_r14` (`sb_*`, `list_new`, `list_add`, `list_free`), `uses_r15` (`tac.host_service(sop) == 1` atau op I/O Linux yang memakai `r15`).
    - Mulai dengan `mask = 31` (semua 5 bit aktif).
    - Jika `clobbers_rbx == 1`: matikan bit 0 (`rbx`).
    - Jika `uses_args == 1` atau (`has_call == 1` dan `(runtime_flags & 1) != 0`): matikan bit 1 dan bit 2 (`r12`, `r13`).
    - Jika `uses_r14 == 1` atau (`has_call == 1` dan `(runtime_flags & 2) != 0`): matikan bit 3 (`r14`).
    - Jika `uses_r15 == 1` atau (`has_call == 1` dan `(runtime_flags & 4) != 0`): matikan bit 4 (`r15`).
    - Jika fungsi mengandung `op_stack_bytes` / `op_stack_words` / `op_tail_view` / `op_word_tail`: return `0` (tetap konservatif).
  - `opcode_uses_stack_slots(opcode)`: return `1` untuk semua opcode `>= tac.op_print_string()` (pada Tahap A belum ada yang di-upgrade).

- [ ] **Step 3: Perbarui `pick_hot_vregs` agar memakai `blocked_vregs` dan `allowed_mask`**
  - Bangun `blocked: List<u64>` untuk setiap vreg yang muncul di `dst`/`a1`/`a2` dari opcode dengan `opcode_uses_stack_slots(sop) == 1` (dan juga `op_stack_bytes`/`op_stack_words`/`op_tail_view`/`op_word_tail`).
  - Saat menghitung skor `ww`, lewati (atau nolkan) vreg yang ada di `blocked`.
  - Isi `rv_vregs` sepanjang 5 slot dengan `4294967295`; untuk tiap bit `r` yang aktif di `allowed_mask`, ambil vreg terpanas (`weight > 1`) lalu simpan ke `rv_vregs.set(r, best_index)`.
  - Jika tidak ada slot aktif (semua sentinel), `clear_list(rv_vregs)` dan return `0` agar fungsi tanpa RA tidak menambah `cs_extra`.

- [ ] **Step 4: Verifikasi Tahap A (`G1 -> G2 -> G3` + `perf stat` + regression suite)**
  - Build:
    ```bash
    /tmp/laras-v3-dir/laras-native compiler/driver/native_cc.laras linux-x64 /tmp/laras-native.g1 -O2 --timing
    /tmp/laras-native.g1 compiler/driver/native_cc.laras linux-x64 /tmp/laras-native.g2 -O2 --timing
    /tmp/laras-native.g2 compiler/driver/native_cc.laras linux-x64 /tmp/laras-native.g3 -O2 --timing
    sha256sum /tmp/laras-native.g2 /tmp/laras-native.g3
    ```
  - Ukur `sudo perf stat -e cycles,instructions,branches,branch-misses` pada `/tmp/laras-native.g2 compiler/driver/native_cc.laras linux-x64 /tmp/g_ra_a -O2 --timing`.
  - Jalankan `lto_verify.laras` (`-O0` & `-O2`), `laras verify std`, `laras doctor`, `git diff --check`.
  - Expected: `G2 == G3` byte-identical, semua verification PASS, instruksi turun dari baseline `13,66 B`.

- [ ] **Step 5: Commit Tahap A**
  ```bash
  git add compiler/backend/tac_x64.laras
  git commit -m "perf(ra): enable safe per-function register allocation for general functions (Tahap A)"
  ```

---

### Task 2: Upgrade 5 op panas list/string ke `rv_vregs` (Tahap B)

**Files:**
- Modify: `compiler/backend/tac_x64.laras` (`emit_operation_list_get`, `emit_x64_list_set`, `emit_list_operations`, `emit_operation_string_at`, `emit_memory_operations`, `emit_extension`, `opcode_uses_stack_slots`)

**Interfaces:**
- Consumes: `rv_vregs` dari `emit_instruction_stream` dan `opcode_uses_stack_slots` dari Task 1.
- Produces: 5 op panas (`op_list_get`, `op_list_length`, `op_list_set`, `op_string_length`, `op_string_at`) memakai `emit_load_rax_v`, `emit_load_rcx_v`, `emit_store_v_rax`.

- [ ] **Step 1: Tambahkan parameter `rv_vregs: List<u64>` ke 5 op panas list/string**
  - `emit_operation_list_get`: ganti `emit_mov_rax_slot(code, a1)` / `emit_mov_rcx_slot(code, a2)` / `emit_mov_slot_rax(code, digit_value)` ke `emit_load_rax_v` / `emit_load_rcx_v` / `emit_store_v_rax`.
  - `op_list_length`: ganti ke `emit_load_rax_v` / `emit_store_v_rax`.
  - `emit_x64_list_set`: ganti ke `emit_load_rax_v` / `emit_load_rcx_v` / `emit_load_rax_v` (cek urutan clobber `rax`/`rcx` agar identik dengan implementasi lama).
  - `op_string_length`: ganti ke `emit_load_rax_v` / `emit_store_v_rax`.
  - `emit_operation_string_at`: ganti ke `emit_load_rax_v` / `emit_load_rcx_v` / `emit_store_v_rax`.

- [ ] **Step 2: Keluarkan 5 opcode tersebut dari `opcode_uses_stack_slots`**
  - Return `0` untuk `op_list_get`, `op_list_length`, `op_list_set`, `op_string_length`, `op_string_at`.

- [ ] **Step 3: Verifikasi Tahap B (`G1 -> G2 -> G3` + `perf stat` + regression suite)**
  - Build `G1 -> G2 -> G3` (`-O2`), pastikan `G2 == G3` byte-identical.
  - Jalankan `sudo perf stat -e cycles,instructions,branches,branch-misses` pada `-O2` dan `-O0` self-compile, catat perubahan terhadap Tahap A dan baseline `648bfa1`.
  - Jalankan `lto_verify.laras` (`-O0` & `-O2`), `laras verify std`, `laras doctor`, `git diff --check`.
  - Perbarui `docs/benchmarks/bootstrap-baseline.md` dengan tabel hasil Tahap A + B.

- [ ] **Step 4: Commit Tahap B**
  ```bash
  git add compiler/backend/tac_x64.laras docs/benchmarks/bootstrap-baseline.md
  git commit -m "perf(ra): promote list/string hot ops to rv_vregs (Tahap B)"
  ```
