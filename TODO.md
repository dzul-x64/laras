# Laras — pekerjaan terbuka

Snapshot lokal v3 mengacu ke upstream `52af7146b0943d0efdf629756ebbc031df77e8b0`.
Commit lokal `e81d9d8` merekonstruksi 806 berkas, `08d432d` memuat perubahan kumulatif v3,
dan `7bda388` memulihkan tiga aset dengan hash blob yang sesuai. Riwayat sebelum
snapshot upstream tidak tersedia di ZIP. Hasil pengujian berikut berasal dari v3
sebelum pemulihan aset. Jangan menerapkan patch v3 lagi pada checkout ini.

## Pekerjaan internal

- [ ] **SCCP dan GVN.** Batas state sementara sudah dinaikkan dari 256 register /
  65.536 slot → 512 / 131.072 (`70962a2`) → 1.024 register / 262.144 slot
  (`0691969`). `global_values` sudah mendukung `op_call`/`op_param` (`9904010`)
  serta `op_byte_get`/`op_byte_set` dengan cek non-escape lokal konservatif
  terpisah dari `has_call` (`0691969` + batch B).
  Uji join-point, `op_call`, loop-late branch, dan mutasi byte ada di
  [sccp_mem_verify.laras](compiler/laras_native/sccp_mem_verify.laras) dan lulus
  `O0–O3` (`O2 tac_saved=10`, `O3 tac_saved=15`). Uji tekanan register tinggi
  ([sccp_overflow_vreg_verify.laras](compiler/laras_native/sccp_overflow_vreg_verify.laras),
  `O3 tac_saved=31`) dan identitas bitwise bebas-trap
  ([bit_identity_verify.laras](compiler/laras_native/bit_identity_verify.laras),
  `O2 tac_saved=17`, `O3 tac_saved=32`) lulus `O0–O3`. Tersisa: perluasan efek
  memori umum beralias penuh. Pertahankan fallback bila fakta tidak dapat
  dibuktikan.
- [ ] **SROA dan penggunaan ulang bukti.** Kini mendukung beberapa agregat array
  lokal non-escape hingga 64 word (`302e470`), diuji di
  [sroa_multi_verify.laras](compiler/laras_native/sroa_multi_verify.laras)
  (`O2 tac_saved=53`, `O3 tac_saved=66`). Field struct, invalidasi alias mutasi
  slice, dan loop indeks dinamis diuji di
  [sroa_safety_verify.laras](compiler/laras_native/sroa_safety_verify.laras)
  (`O2 tac_saved=7`, `O3 tac_saved=18`). Uji adversarial alias/escape byte slice
  ada di [alias_escape_verify.laras](compiler/laras_native/alias_escape_verify.laras)
  (`O2 tac_saved=9`, `O3 tac_saved=9`) dan pelacakan field struct + call di
  [struct_scalar_verify.laras](compiler/laras_native/struct_scalar_verify.laras)
  (`O2 tac_saved=8`, `O3 tac_saved=27`). Tersisa: promosi field struct lintas
  blok dan eliminasi cek rentang dinamis dengan bukti penuh.
- [ ] **Vektorisasi.** Jalur aktif mencakup loop word in-place berlangkah satu
  dengan XOR, AND, atau OR konstan pada SSE2. Matriks 30 kasus SIMD + short-slice
  sudah masuk ke [simd_matrix_verify.laras](compiler/laras_native/simd_matrix_verify.laras)
  (`9162930`) dan lulus `O0–O3`. Tersisa: perluasan operasi vektor hanya jika
  dependensi, overflow, urutan efek dan sisa iterasi terbukti aman.
- [ ] **PGO.** Kapasitas tabel profil sudah diperluas 31/512B → 63/1024B
  (`2b20be3`) → **127 pasang / trailer v2 2072B** di `tac_x64.laras`
  (`emit_process_entry` + `count_edge`) melalui codec
  [pgo_profile.laras](compiler/backend/pgo_profile.laras) (`cf95189`,
  `pgo_format_verify` `12/12`) dan `decode_profile()` di
  [benchmark.laras](tools/harness/benchmark.laras) (`f91eceb`).
  [pgo_overflow_sites_verify.laras](compiler/laras_native/pgo_overflow_sites_verify.laras)
  kini menghitung penuh seluruh 70 lokasi + tail loop (`PGO branches=2085 taken=574`,
  sebelumnya tersaturasi di `63`). File I/O profil v2
  (`write_profile_file`/`read_profile_file`,
  [pgo_file_io_verify.laras](compiler/laras_native/pgo_file_io_verify.laras)
  `5/5`) dan flag build langsung `--pgo-profile <path>` di
  [native_cc.laras](compiler/driver/native_cc.laras)
  (`native_image.build_image_opt_profile`) telah lulus (termasuk penolakan
  eksplisit profil korup). Tersisa: dukungan PGO Windows.
- [ ] **LTO.** Inlining, eliminasi fungsi mati dan dedup literal lintas modul
  diuji lewat [lto_verify.laras](compiler/laras_native/lto_verify.laras) (`83a9fff`):
  bug `LARAS_62` pada `-O3` (`op_sb_string` di `op_flags` & keterjangkauan CFG
  `opt_simplify_config`) diperbaiki; `tac_out` turun `253 → 127` (−49,8%) dan
  `artifact_bytes` turun `14.146 → 7.834` (−44,6%). Skema & validator unit
  `.laras-ir` (target, ABI hash, simbol ekspor/impor, checksum) tersedia di
  [ir_unit.laras](compiler/backend/ir_unit.laras) dan lulus
  [ir_unit_verify.laras](compiler/laras_native/ir_unit_verify.laras) (`10/10`).
  Resolver/linker multi-unit transaksional (tolak duplikat ekspor, impor belum
  terpenuhi, entry hilang, beda target/ABI, checksum rusak) tersedia di
  [ir_linker.laras](compiler/backend/ir_linker.laras) dan lulus
  [ir_linker_verify.laras](compiler/laras_native/ir_linker_verify.laras)
  (`9/9`). Tersisa: integrasi otomatis `ir_unit`/`ir_linker` ke driver CLI untuk
  kompilasi terpisah.
- [ ] **Kompilasi inkremental.** Perubahan profil memakai ulang TAC terverifikasi.
  Cache layer menyimpan hasil pengujian. Logika kunci cache & invalidasi 10 kasus
  diverifikasi lewat
  [incremental_key_verify.laras](compiler/laras_native/incremental_key_verify.laras)
  (`0691969`). Encoder/decoder + checksum
  ([fn_cache.laras](compiler/backend/fn_cache.laras), `583cf0c`, `17/17`), I/O
  disk aman (`8b6027a`, `5/5`), serta integrasi opt-in
  `native_image.prepare_program_cached` (`54df353`),
  `native_image.build_image_opt_cached` (`c23bc77`), dan flag CLI
  `--fn-cache <path>` di [native_cc.laras](compiler/driver/native_cc.laras)
  telah lulus paritas byte 4-arah clean/cold/warm/corrupt
  ([fn_cache_parity_verify.laras](compiler/laras_native/fn_cache_parity_verify.laras)
  `bytes=7834 hits=0/0/1/0`; `TRACK1_CLI_CACHE_4WAY: PASS` SHA-256
  `ebb6b432...`). Tersisa: uji NTFS Windows. Dua tes web tetap berjalan sampai
  dependensi lengkap.
- [ ] **Benchmark dan regresi.** Harness `--bench` kini melaporkan `min_ns`,
  `p95_ns`, `tac_saved`, dan `FRAME O3` (`fns`, `max_frame_bytes`, `vreg_slots`,
  `stack_ops`, `spill_ops` via `native_image.frame_metrics`,
  [spill_metrics_verify.laras](compiler/laras_native/spill_metrics_verify.laras)
  `fns=1 frame=224 slots=3 spill=6`) bersama median, Q1/Q3, RSS, minor faults,
  ukuran kode dan payload IR. Regresi `O0–O3`
  terverifikasi pada `benchmark_workload`, `enum_aggregate_verify`,
  `simd_matrix_verify`, `pgo_hot_sites_verify`, `pgo_overflow_sites_verify`,
  `lto_verify`, `sccp_mem_verify`, `sroa_multi_verify`, `sroa_safety_verify` dan
  `incremental_key_verify`. Tersisa: jumlah sampel lebih besar dan penghitung
  akses spill dinamis runtime.

## Verifikasi lingkungan eksternal

- [x] **PMU Linux x64.** Terverifikasi aktif di host Linux x64 ini melalui
  harness O3 (`PERF training_cycles=10185793 training_instructions=33999434`
  pada `benchmark_workload`, serta pada `simd_matrix_verify`,
  `pgo_hot_sites_verify` dan `lto_verify`). Jalur penolakan akses (`ENOENT`/
  `EACCES`) tetap perlu diuji pada host tanpa akses PMU.
- [ ] **ZED-UI / VSIX-PKG / WINDOWS-NATIVE.** Uji instalasi, pemuatan grammar,
  LSP, paket editor dan eksekusi PE di Windows x64. Periksa idle dan penutupan proses.
- [ ] **BARE-METAL-BOARD.** Jalankan D09 OS kernel dan D10 embedded pada perangkat
  fisik. Keduanya baru lulus simulasi dan berkaitan dengan satu blokir board.
- [ ] **WINDOWS-NTFS-B12.** Jalankan inventory pada NTFS asli, termasuk persistensi
  transaksi, operasi file, dan pemulihan setelah proses dihentikan.
- [ ] **GUI-BROWSER.** Jalankan examples/l5_app_ux/gui_sim/index.html di browser
  nyata. Verifikasi interaksi, perubahan tampilan, dan error runtime.
- [ ] Ulangi harness strict setelah bukti target tersedia. Hasil terakhir mencatat
  35 lulus native, 2 simulasi, 0 gagal, dan 4 terblokir. Status strict masih gagal.
  PMU berada di luar empat blokir manifest.

## Integrasi repo yang masih terbuka

[Roadmap B01–B12](docs/spec/Laras_Roadmap.md) memuat kriteria lengkap.
Status historis di [AGENTS.md](AGENTS.md) belum menutup rangkaian tersebut.
Daftar ini menandai verifikasi tersisa, bukan klaim seluruh fitur belum ada.

- [ ] **B01–B04.** Verifikasi kesamaan frontend, semantik, IR, diagnostik modul,
  proof checker, fitur bahasa, core dan pustaka standar. Tinjau batas kepemilikan
  PACE dan alias slice saat pemulihan.
- [ ] **B05–B09.** Verifikasi paritas target, pemisahan fase kompiler, CLI,
  jaringan dan migrasi tooling native pada checkout lengkap. Ulangi pemeriksaan
  dokumentasi dan build Zensical dengan aset Scalar yang dipulihkan.
- [ ] **B10–B12.** Ulangi instalasi bersih, bootstrap dan regenerasi di Linux
  dan Windows. Verifikasi inventory HTTP, transaksi, pemulihan dan playground.
  Cocokkan hasil migrasi dengan checkout Git upstream lengkap.

## Ditunda sesuai desain

Tetap ikuti [batas optimasi](docs/internals/COMPILER_OPTIMIZATION_PLAN.md) dan
[desain fitur tertunda](docs/design/DEFERRED_FEATURES_DESIGN.md). DCE yang bisa
mengubah trap, perubahan urutan atomik, target baru, SLP/AVX, BOLT dan JIT
spekulatif tidak menjadi syarat kelulusan harness saat ini.
