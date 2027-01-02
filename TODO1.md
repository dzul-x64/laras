# Laras Roadmap: Vlang/Zig-Tier Fast Bootstrap & Self-Compilation

> **Target Utama:** Menjadikan proses *bootstrap* dan *self-compilation* Laras di Linux x86-64 mencapai **< 2 detik (Milestone Menengah)** dan **< 0.5 detik tanpa toolchain eksternal di mode dev (Milestone Akhir)**, selaras dengan filosofi Laras (*Independence*, *Productivity*, *Predictability*, *Performance*, tanpa Garbage Collector).
>
> **Metodologi Eksekusi:** Mengikuti alur `obra/superpowers` (`brainstorming` -> Design Spec -> `writing-plans` -> `using-git-worktrees` -> TDD `RED-GREEN-REFACTOR` -> Code Review -> Verification).

---

## 1. Keputusan Arsitektur (Architectural Decisions)

1. **Strategi Backend Dua Mode (Vlang + Zig Pattern):**
   - **Dev / Bootstrap / Self-Compile Mode (Default):** Prioritas kecepatan kompilasi, minim disk I/O, dan nol dependensi berat. Jalur evolusinya: `Fast C/Unity + TCC/Parallel` -> `Direct x86-64 Machine Code Emitter + Built-in ELF64 Linker`.
   - **Release / Prod Mode (`--release`):** Prioritas kecepatan runtime biner hasil kompilasi (bisa mengaktifkan pass optimasi atau backend produksi terpisah tanpa membebani alur harian).
2. **Pemisahan Jalur Harian vs Verifikasi Reproduksibilitas:**
   - Default bootstrap hanya melakukan **1 kali build** dan langsung menghasilkan toolchain siap pakai.
   - Uji determinisme (*double-build* E1, *Gen 2 vs Gen 3* bitwise diff) dipindahkan ke flag `--verify` dan CI (`.github/`), bukan membebani setiap build developer.
3. **Kemandirian Linux x86-64 (`Independence`):**
   - Mengeliminasi ketergantungan wajib pada `gcc`, `as`, `ld.bfd`, `bash`, dan `diffutils` pada jalur kompilasi harian dan tahap native.
   - Mempertahankan *C bootstrap seed* seminimal mungkin di `bootstrap/C/` (kompatibel `tcc`, `clang`, dan `gcc -O0`) hanya untuk membangun compiler dari nol di mesin baru.

### Non-Goals (Dibatasi Sengaja untuk Fase Ini)
- Tidak menambah target arsitektur non-x86-64 (ARM64/RISC-V) atau non-Linux sebelum self-compile Linux x86-64 tembus target waktu.
- Tidak membangun framework optimasi SSA raksasa setara LLVM di mode dev/bootstrap.
- Tidak mengubah semantik inti bahasa Laras yang tidak berhubungan dengan kecepatan kompilasi/bootstrap.

---

## 2. Phase 0 — Recon, Profiling & Baseline Gate (Wajib Sebelum Ubah Kode)

*Tujuan: Mengukur 100% lokasi bottleneck nyata sebelum menulis optimasi apa pun.*

- [ ] **0.1 Audit Struktur Internal Kompiler & Bootstrap**
  - Petakan seluruh file sumber di `compiler/`, `bootstrap/C/bootstrap.sh`, dan `tools/bootstrap/laras_bootstrap.laras`.
  - Dokumentasikan bentuk output saat ini dari **E1** dan **`laras-native`** (apakah menghasilkan C, assembly `.s`, IR, atau biner ELF64) serta daftar proses eksternal yang dipanggil (*spawned subprocess*).
  - Cek konsistensi dengan `docs/spec/Laras_Philosophy.md`.
- [ ] **0.2 Implementasi Phase Timer (`--timing` / `--profile-build`)**
  - Tambahkan pengukuran waktu presisi (nanodetik/milidetik) dan penghitung alokasi memori/disk I/O di kompiler untuk tiap fase:
    - `lex` / `scan`
    - `parse`
    - `resolve` / `typecheck`
    - `codegen`
    - `external_cc_or_asm` (jika ada)
    - `link`
    - `total`
  - Pastikan output `--timing` juga mencatat jumlah file yang dibaca/ditulis dan total LOC/detik (*throughput*).
- [ ] **0.3 Rekam Baseline Benchmark**
  - Jalankan dan simpan angka baseline (*cold* & *warm*) ke `docs/benchmarks/bootstrap-baseline.md` `[NEW]`:
    - Waktu total `bootstrap/C/bootstrap.sh`
    - Waktu total `tools/bootstrap/laras_bootstrap.laras`
    - Waktu `laras check` dan `laras build` pada `app/src/app/main.laras` dan seluruh `examples/`
  - **Exit Gate:** Baseline waktu per fase tercatat dan bottleneck utama (>50% waktu total) teridentifikasi dengan bukti angka.

---

## 3. Phase 1 — Quick Wins: Unifikasi Bootstrap & Pemisahan `--verify`

*Target Dampak: Memangkas waktu bootstrap 2x–4x lipat tanpa merombak backend.*

- [ ] **1.1 Pisahkan Mode Fast vs `--verify` di `bootstrap/C/bootstrap.sh`**
  - Ubah default `bootstrap/C/bootstrap.sh` agar membangun **E1 hanya 1 kali** (tanpa build ulang `native2` + `diffutils` di jalur default).
  - Pindahkan komparasi ganda (`native1` vs `native2`) dan eksekusi sampel wajib ke flag `--verify`.
  - Gunakan `-O0` (tanpa optimasi berat) secara default jika masih memakai compiler C sistem.
- [ ] **1.2 Pisahkan Mode Fast vs `--verify` di `tools/bootstrap/laras_bootstrap.laras`**
  - Default instalasi lokal cukup membangun `laras-native` **1 generasi** dari toolchain yang ada dan langsung mempublikasikan ke `$HOME/.local/opt/laras`.
  - Pindahkan rebuild berulang **Gen 2 vs Gen 3** + komparasi biner ke flag `--verify`.
- [ ] **1.3 Satukan Rantai Bootstrap (`One-Shot Bootstrap`)**
  - Hilangkan fragmentasi di mana `bootstrap/C/bootstrap.sh` berhenti di `E1` tanpa CLI `laras`.
  - Sediakan satu skrip/perintah entry-point tunggal (mis. `bootstrap/C/bootstrap.sh --install` atau `Makefile` tipis) yang langsung membawa dari C seed -> `E1` -> CLI `laras` & `laras-native` siap pakai dalam 1 alur tanpa re-compile redundan.
- [ ] **1.4 Dukungan Toolchain C & Linker Cepat (Jalur Transisi)**
  - Jika `bootstrap/C` atau backend masih memakai C/ASM eksternal:
    - Tambahkan dukungan `CC=tcc` (TinyCC) di `bootstrap/C/bootstrap.sh` dengan deteksi otomatis (`tcc` -> `clang` -> `gcc`).
    - Jika masih memanggil linker sistem (`ld`), dukung auto-deteksi linker cepat (`mold` -> `lld` -> `ld`).
  - **Exit Gate:** `bootstrap` default (tanpa `--verify`) > 2.5x lebih cepat dari baseline Phase 0, dan `bootstrap --verify` tetap lulus 100% deterministik.

---

## 4. Phase 2 — Vlang-Tier Speed (< 2 Detik): Memory, Sysroot Cache & Zero-Churn I/O

*Target Dampak: Menghilangkan kerja ulang CPU dan I/O disk di setiap pemanggilan `laras-native` / `laras build`.*

- [ ] **2.1 Arena / Bump Allocator di Frontend & IR**
  - Audit penggunaan alokasi heap pada lexer, parser, AST, symbol table, dan codegen di `compiler/`.
  - Ganti alokasi per-node/per-string kecil dengan *arena allocator* per unit/fase (mendukung prinsip *Predictability* dan *hemat memori*).
  - Kurangi copy string berlebihan (gunakan `string slice` / *interned identifier table*).
- [ ] **2.2 Caching `compiler/sysroot/linux` dan Modul `library/`**
  - Implementasikan *content-hashed binary symbol/interface cache* untuk modul di `compiler/sysroot/linux` dan `library/`.
  - Saat mengompilasi proyek pengguna atau melakukan *self-compile*, modul sysroot/stdlib yang hash-nya tidak berubah tidak boleh di-parse dan di-typecheck ulang dari nol.
  - Sediakan flag `--no-cache` untuk pengujian bersih.
- [ ] **2.3 Hilangkan Multi-File Subprocess Overhead (Unity / In-Memory Batching)**
  - Jika backend menghasilkan output teks (C atau Assembly):
    - Gabungkan output menjadi **single translation unit** (*unity build*) atau pecah menjadi N chunk paralel sesuai jumlah core CPU (ala `-parallel-cc`), daripada men-*spawn* kompiler/assembler untuk puluhan file terpisah.
    - Alirkan output lewat *pipe*/memori jika didukung atau minimalkan file temporary ke disk (`TMPDIR` / RAM-backed).
- [ ] **2.4 Rampingkan *Bootstrap C Seed***
  - Pastikan seed C di `bootstrap/C/` dibekukan menjadi unit C tunggal/minimal yang terpisah dari *development build* harian, tidak bergantung pada header non-standar yang berat, dan dikompilasi oleh `tcc` / `gcc -O0` dalam **< 1 detik**.
- [ ] **2.5 Exit Gate Phase 2**
  - Waktu *self-compilation* (`laras-native` membangun dirinya sendiri) **<= 2.0 detik** pada mesin target Linux x86-64.
  - Seluruh suite di `tests/` dan proyek di `examples/` lulus tanpa regresi.

---

## 5. Phase 3 — Zig-Tier Independence (< 0.5 Detik): Self-Hosted x86-64 Backend & Built-in ELF64 Linker

*Target Dampak: Menghapus ketergantungan pada `gcc`, `as`, dan `ld` pada jalur harian & self-compile, sejalan dengan pilar `Independence` Laras.*

- [ ] **3.1 Tulis Design Spec Khusus Backend Native (`docs/superpowers/specs/` `[NEW]`)**
  - Rancang spesifikasi IR internal ringkas (flat/linear IR atau direct stack/register emission) yang ramah single-pass / 2-pass cepat.
  - Petakan ABI Linux x86-64 System V (register caller/callee-saved, stack alignment 16-byte, syscall interface untuk `compiler/sysroot/linux`).
- [ ] **3.2 Direct x86-64 Machine Code Encoder**
  - Bangun modul encoder instruksi x86-64 langsung ke buffer byte di memori (prolog/epilog fungsi, aritmatika integer/float, branching, call, lea/mov, syscall).
  - Tulis unit test encoding instruksi per opcode dan bandingkan hasil disassembly (`objdump -d`) terhadap output referensi assembler.
- [ ] **3.3 Built-in Static ELF64 Emitter & In-Memory Linker (Linux x86-64)**
  - Bangun penulis biner ELF64 langsung di memori:
    - ELF64 header & Program headers (`PT_LOAD` untuk `.text`/`.rodata` RX dan `.data`/`.bss` RW).
    - Section layout dan resolusi relokasi simbol internal (`R_X86_64_PC32`, `R_X86_64_64`, dll.) tanpa memanggil `ld` eksternal.
    - Penulisan langsung file executable dengan permission `0755`.
  - *(Opsional jika perlu C FFI dinamis)*: Sediakan dukungan linking dinamis atau fallback ke linker eksternal hanya saat user memakai flag `--link-libc` / `--release`.
- [ ] **3.4 Integrasi Mode `--dev` (Default) vs `--release`**
  - Jadikan **Direct x86-64 + Built-in ELF64 Linker** sebagai backend default untuk `laras build`, `laras run`, dan `laras-native` *self-compile*.
  - Pertahankan jalur optimasi/`--release` terpisah agar performa runtime aplikasi produksi tetap terjaga.
- [ ] **3.5 Exit Gate Phase 3**
  - `laras-native` mampu mengompilasi dirinya sendiri (*self-compile*) **< 0.5 detik** di Linux x86-64 tanpa memanggil proses eksternal `gcc`, `clang`, `as`, ataupun `ld`.
  - Ukuran biner kompiler tetap ramping, deterministik (`--verify` bitwise identical antar generasi), dan seluruh `tests/` lulus.

---

## 6. Phase 4 — CI Reproducibility, Performance Budget & Guardrails

*Tujuan: Memastikan kecepatan tidak pernah mengalami regresi saat fitur bahasa Laras bertambah.*

- [ ] **4.1 Workflow CI di `.github/`**
  - Tambahkan job CI terpisah:
    1. **Fast Sanity & Unit/Integration Tests:** `bootstrap` cepat + `tests/` + `examples/`.
    2. **Full Determinism Verification:** `bootstrap --verify` (E1 double-build + Gen 2 == Gen 3 bitwise check).
    3. **Self-Compile Benchmark Tracker:** Jalankan `--timing`, catat waktu tiap fase, dan gagalkan PR jika *self-compile time* naik > 15% di atas budget tanpa persetujuan eksplisit.
- [ ] **4.2 Dokumentasi Baru di `README.md`**
  - Perbarui bagian *"First time here"* di `README.md` agar pengguna baru memakai jalur cepat default (tanpa menunggu double-build), dan dokumentasikan flag `--verify`, `--timing`, serta `--release`.

---

## 7. Protokol Eksekusi `obra/superpowers` (Wajib untuk Setiap Item di Atas)

Setiap kali mengerjakan salah satu task di atas (secara manual maupun melalui coding agent):
1. **Worktree Terisolasi (`using-git-worktrees`):** Kerjakan setiap fase/fitur di branch/worktree terpisah, jangan campur eksperimen backend di `main`.
2. **Rencana Tugas Mikro (`writing-plans`):** Pecah setiap checklist di atas menjadi file spec & plan di `docs/superpowers/specs/` dan `docs/superpowers/plans/` sebelum mengedit `compiler/`.
3. **TDD Ketat (`test-driven-development`):** Tulis tes yang gagal dulu (*RED*) — misalnya tes output `--timing`, tes encoding instruksi x86-64, atau tes hash cache `sysroot` — baru implementasi minimal (*GREEN*), lalu rapikan (*REFACTOR*).
4. **Verifikasi Sebelum Klaim Selesai (`verification-before-completion`):** Wajib menyertakan bukti output terminal aktual (`--timing`, `bootstrap --verify`, dan seluruh `tests/`) sebelum mencentang item `[x]`.