# Laras — pekerjaan terbuka

Snapshot lokal v3 mengacu ke upstream `52af7146b0943d0efdf629756ebbc031df77e8b0`.
Commit lokal `e81d9d8` merekonstruksi 806 berkas, `08d432d` memuat perubahan kumulatif v3,
dan `7bda388` memulihkan tiga aset dengan hash blob yang sesuai. Riwayat sebelum
snapshot upstream tidak tersedia di ZIP. Hasil pengujian berikut berasal dari v3
sebelum pemulihan aset. Jangan menerapkan patch v3 lagi pada checkout ini.

## Pekerjaan internal

- [ ] **SCCP dan GVN.** Perluas analisis titik temu ke fungsi dengan efek memori dan
  panggilan. Saat ini fungsi skalar dibatasi 256 register dan 65.536 slot analisis.
  Uji jalur yang baru terjangkau setelah iterasi loop, nilai berbeda di dua cabang,
  dan fungsi besar. Pertahankan fallback bila fakta tidak dapat dibuktikan.
- [ ] **SROA dan penggunaan ulang bukti.** Saat ini satu array lokal hingga 32 word
  dengan indeks konstan dan akses yang terbukti aman. Tangani beberapa agregat,
  field struct, serta indeks dinamis dengan bukti rentang. Batalkan fakta saat
  nilai berubah, referensi keluar, atau alias dapat menulis. Uji batas, trap,
  mutasi melalui slice, dan urutan cleanup.
- [ ] **Vektorisasi.** Jalur aktif mencakup loop word in-place berlangkah satu
  dengan XOR, AND, atau OR konstan pada SSE2. Perluas hanya jika dependensi,
  overflow, urutan efek dan sisa iterasi terbukti aman. Masukkan matriks 30 kasus
  SIMD serta kasus slice terlalu pendek ke pengujian native yang dapat diulang.
- [ ] **PGO.** Hilangkan batas 31 lokasi cabang pertama dan trailer tetap 512 byte.
  Uji cabang panas setelah lokasi ke-31, profil tidak lengkap, dan biaya padding.
  Saat ini hanya harness Linux x64 O3 yang melatih dan memakai profil untuk
  alignment. Build langsung dan Windows masih memakai layout biasa.
- [ ] **LTO.** Saat ini inlining dan eliminasi fungsi bekerja pada graf modul yang
  diturunkan bersama dengan panggilan langsung. Lengkapi optimasi antarunit yang
  dikompilasi terpisah. Pertahankan simbol ekspor, ABI dan target panggilan tidak
  langsung. Bandingkan dengan build tanpa optimasi lintas unit.
- [ ] **Kompilasi inkremental.** Perubahan profil memakai ulang TAC terverifikasi.
  Cache layer menyimpan hasil pengujian. Perubahan source masih membangun ulang
  entry terpilih. Tambahkan reuse persisten per fungsi beserta invalidasi atas
  perubahan dependensi, target, versi kompiler dan opsi. Uji tanpa perubahan,
  edit fungsi privat, perubahan API, penghapusan modul dan cache rusak. Bandingkan
  hasil dengan build bersih. Dua tes web tetap berjalan sampai dependensi lengkap.
- [ ] **Benchmark dan regresi.** Pisahkan biaya instrumentasi dari pengukuran
  executable akhir. Lengkapi minimum dan p95 dengan sampel yang memadai, ukuran
  kode, RSS kompiler, akses stack, frame, spill, dan jumlah instruksi. Perluas
  workload ke matriks mikro dan self-host pada [rencana optimasi](docs/internals/COMPILER_OPTIMIZATION_PLAN.md).
  Simpan pengujian diferensial O0–O3 sebagai regresi native yang dapat diulang.
  Periksa stdout, stderr, exit, trap dan cleanup. Hasil satu workload tidak
  cukup untuk menyimpulkan percepatan umum.

## Verifikasi lingkungan eksternal

- [ ] **PMU Linux x64.** Uji perf_event_open pada CPU dan kernel yang menyediakan
  cycles dan retired instructions. Host sebelumnya mengembalikan ENOENT.
  Periksa jalur berhasil serta penolakan akses. RSS dan minor faults diukur terpisah.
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
