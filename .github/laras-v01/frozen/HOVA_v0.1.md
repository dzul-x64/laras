# LARAS v0.1 • Kontrak compiler baseline

**FROZEN 1 • 20 Desember 2026 • Status eksekusi BELUM DIUJI.** Keputusan desain untuk dzul-x64/programming-language pada [32dbc61dc52bd7b616553edc9142acb3560c5878](https://github.com/dzul-x64/programming-language/tree/32dbc61dc52bd7b616553edc9142acb3560c5878). Rujukan SES AUD 241a33ba767c1869da1c7579b3721fe433510763. Kontrak ini berlaku untuk milestone internal. Spesifikasi bahasa 0.1.0-draft tetap menjadi tujuan bahasa yang lebih luas.

**Klaim tunggal yang boleh ditutup** — satu binary LARAS yang teridentifikasi, dibangun dari satu snapshot bersih, berhasil membuat dan menjalankan program Linux x86-64 baseline64 pada kasus positif terlampir serta menolak kasus negatif sesuai kontrak. Hasil berlaku untuk kasus dan konfigurasi terukur saja. Self-hosting, produksi, kebenaran universal, optimisasi terverifikasi dan seluruh ruang input berada di luar klaim ini.

## 1. Satu jalur produk

Pertahankan workspace Rust yang ada. Tidak ada rewrite atau crate baru sebagai prasyarat. Jalur pada compiler/crates/cli/src/driver.rs, run_build mulai baris 173:

1. Resolusi target, kebijakan fitur, validasi tujuan, pembacaan sumber.
2. parse_source → check_module → lower_module → validate_sir_module.
3. lower_sir_module_to_mir → validate_mir_module → mode none → alloc_fn → validate_alloc.
4. compile_to_text → emit_elf64_rel → validate_elf64_rel → GNU ld → validate_elf64_exec → publikasi satu executable → observasi proses anak.

Konfigurasi wajib baseline64 Linux x86-64, SysV, --opt none, tanpa fitur opsional, spill default, satu output baru. Mode none masih memasuki apply_verified_mir_opt dan memanggil check_opt_proof_status. Bypass pembacaan proof dalam mode none merupakan pembersihan yang disarankan. Bila probe hanya menghasilkan metadata dan tidak memengaruhi hasil, pembersihan itu tidak memblokir. Mode lain tidak boleh kehilangan syarat proof. Pertahankan check_module, SIR, MIR, alokasi dan validasi ELF. Semuanya melindungi invariant berbeda.

**Koreksi A5/F07.** driver.rs sekitar 380–404 menjalankan validator sebelum pencarian windows. compiler/crates/link/src/lib.rs 139–241 sudah menghitung offset berdasarkan PT_LOAD dan entry lalu membandingkan seluruh expected_text di batas segmen file. Pencarian seluruh file sesudahnya redundan untuk cek keberadaan byte. Hapus hanya perbandingan tambahan itu jika disentuh, pertahankan syarat teks tidak kosong, kelulusan validator, dan semua validasi optimisasi. Kecocokan byte dengan keluaran codegen belum membuktikan semantik transformasi. Dugaan bahwa byte di segmen data saja cukup untuk melewati jalur build tidak didukung pembacaan lengkap ini.

## 2. Batas kepercayaan

| Peran | Dipercaya sejauh apa |
|---|---|
| Kontrak dan oracle | Reviewer di luar pembuat perubahan menjaga salinan SHA256SUMS, V01.tsv dan fixture yang dibekukan, serta mengesahkan interpretasi diagnostik. Kesalahan oracle dapat membuat penilaian salah. |
| Alat ukur | Satu runner kecil milik reviewer atau eksekusi manual ekuivalen. Percayai pembacaan file, pencatatan identitas, status wait, register RIP, pemetaan ELF dan pembandingan literal. Simpan sumber alat dan versi. Jangan tambahkan hakim kedua. |
| Lingkungan | Satu host Linux x86-64, kernel, loader, CPU, filesystem, tool observasi dan isolasi proses yang dipercaya. Asumsi tidak ada manipulasi host, runner atau arsip setelah diambil reviewer. |
| Provenance | Untuk klaim asal binary, percayai checkout bersih, Rust/Cargo, dependency terkunci dan GNU ld yang dipin. Catat path aktual karena driver memanggil ld lewat PATH. Untuk hasil teramati, keluaran compiler dan linker tetap diuji. |
| Objek uji | LARAS, runtime stub, executable, laporan internal, source fingerprint, trap_off dan status dari agen tidak boleh menentukan sendiri nilai harapan atau hasil akhir. |

Ini batas praktis untuk pengujian empiris, bukan teorema minimalitas. Lean, SMT, VCGen, layanan signing, nonce database, HMAC dan evaluator bertingkat tidak diperlukan untuk klaim ini. Jika pembuat perubahan mengendalikan satu-satunya observasi, tandai SELF-REVIEW dan tunggu replay reviewer. Reviewer boleh menjalankan langsung pada host miliknya tanpa membangun layanan CI. Tidak diperlukan bukti bahwa reviewer telah diverifikasi oleh reviewer lain.

## 3. Konsolidasi evaluator

| Komponen | Keputusan |
|---|---|
| V01.tsv dan satu proses observasi | Satu-satunya tabel keputusan milestone. Bandingkan dengan keluaran aktual, tanpa mengambil expected dari report. |
| verify_corpus_inventory.py | Opsional untuk diagnosis perubahan input. Salinan fixture dan checksum terpisah menentukan input. |
| collect_evidence.py | Boleh dipakai untuk transport log jika tidak mengatur verdict, expectation atau trust. Tidak wajib. |
| generate_r00_r12_deliverables.py | Hanya untuk laporan historis. Jangan turunkan status dari anchor event. |
| adjudicate_a1_a7.py, check_r00_obligations.py, generate_r00_freeze.py | Keluarkan dari dependensi v0.1. Pertahankan sebagai bahan perbaikan provenance historis. |
| test_001aa4e_matrix.py, test_r01_judges.py dan comparator berlapis | Regresi evaluator tersendiri. Jangan menghitung hasil suite berulang sebagai bukti compiler. |
| check_vc_inventory.py, Lean, checker MIR, test_a3_requalification.py | Masing-masing punya fungsi khusus. Pisahkan ke domain proof, optimisasi dan kualifikasi lebih luas. |
| Cargo unit tests dan replay M00–M21 | Pertahankan untuk diagnosis dan regresi. Kegagalan yang membatalkan klaim aktif harus ditangani. Jangan menjadikan seluruh sejarah syarat tambahan. |

Tidak ada penghapusan fisik, penonaktifan proteksi produk atau pengubahan kebijakan rilis. H1–H3 dan H6 tidak menjadi sumber otoritas v0.1. H4 dan H5 tetap terbuka untuk klaim jangkauan dan bukti formal. Seluruh 158 anchor, R00–R12, A/F/G/H dan E0–E4 tetap tersimpan di jalur masing-masing. M22 dan empat ekstensi deferred tetap tertutup.

## 4. Definition of Done yang dibekukan

V01.tsv SHA-256 ade6f5221c94c9a1ef1aed1d3cba15340035ca02af258603ce31b6dfc8e5711f. Semua 52 baris sumber expected.json tercakup. Baris kebijakan terakhir dipecah menjadi tujuh penolakan spesifik sehingga menjadi 58. Enam input holdout dari tiga file menambah jumlah menjadi 64. Satu uji --exit-status menghasilkan 65. Tujuh argumen memakai penolakan historis UnsupportedExtraParam, terpisah dari kemampuan model ABI. Tidak ada pemilihan hasil setelah eksekusi.

| ID | Syarat lulus |
|---|---|
| D0 | Reviewer memeriksa checksum dari salinan terpisah, menetapkan SHA kandidat, checkout bersih, konfigurasi, versi dan hash alat, serta menghasilkan binary release baru dari locked workspace. Catat SHA-256 binary dan gunakan satu binary itu untuk seluruh baris. |
| D1 | 43 VAL. Build sukses, ELF baru valid, keluaran stdout tepat satu nilai desimal penuh diikuti LF, exit normal 0. Boolean 0 atau 1 sesuai tabel. |
| D2 | 1 EXIT. --exit-status memberi exit normal 132 tanpa sinyal. |
| D3 | 7 TRAP. Build sukses, SIGILL aktual pada instruksi ud2 di lokasi trap overflow yang sesuai. Tunjukkan jalur operasi checked ke stub dari disassembly dan RIP saat sinyal. Tidak cukup status shell 132 atau hanya laporan compiler. |
| D4 | 14 REJECT. Enam semantik, satu ABI, tujuh kebijakan. Tahap dan alasan harus cocok. Tiap baris diuji dua kali dengan tujuan kosong lalu berisi sentinel. Tidak boleh membuat tujuan baru atau mengubah sentinel. |
| D5 | Reviewer mencocokkan setiap ID tepat sekali dengan seluruh subpercobaannya, tidak ada duplikasi, kegagalan, skip, timeout atau ketidakpastian. Simpan log mentah dan satu catatan keputusan. |

Total normal 65 ID, 79 pemanggilan build dan 51 eksekusi ELF. Jumlah ini tidak menggantikan perbandingan isi. Versi baru compiler boleh menjadi kandidat perbaikan tanpa mengubah kontrak. Hanya satu replay lengkap yang berhasil pada kandidat final diperlukan.

## 5. Runbook

Pada mesin reviewer, simpan paket di luar checkout. Jalankan sha256sum -c SHA256SUMS dari direktori paket. Gunakan workspace baru tanpa target lama, tanpa kredensial, akses tulis hanya pada direktori sementara uji dan build. Catat git rev-parse HEAD, git status --porcelain termasuk input tambahan, rustc -Vv, cargo -V, uname -a, command -v ld, ld --version dan hash alat. Pin toolchain identik selama run. Bangun dari root repo:

~~~sh
cargo build --locked --release --manifest-path compiler/Cargo.toml -p laras-cli --bin laras
sha256sum compiler/target/release/laras
~~~

Gunakan target directory default yang baru atau catat path ekuivalen eksplisit. Ambil fixture relatif terhadap direktori paket. Tabel mengunci fn dan args. Abaikan opsi yang kolomnya kosong. Argumen negatif dilewatkan sebagai satu string setelah --args. Gunakan path output absolut unik. Contoh:

~~~sh
"$LARAS" build "$PACK/m14_m21/helium_corpus/positive/01_arith_u8_checked.laras" -o "$TMP/case1" --target baseline64 --opt none --fn checked_add_u8 --args 127,1
~~~

Tambahkan --feature sesuai kolom dan --exit-status hanya untuk EXIT. Jangan menggunakan --report, --gen-dir, --no-spill, opt lain atau alias wrapper sebagai pengganti. Jalankan hanya ELF hasil build sukses dalam sandbox. Cek format ELF64 little-endian x86-64 ET_EXEC, entry pada PT_LOAD executable, tanpa interpreter dinamis. Simpan hash, header dan stdout/stderr. Untuk trap gunakan debugger atau ptrace milik reviewer agar RIP saat SIGILL dan byte 0f 0b dapat dibandingkan dengan disassembly executable yang sama. Jika tracer menghentikan proses, teruskan sinyal dan catat terminasi. Periksa cabang yang menyebabkan overflow pada input tersebut. Gunakan trap_off hanya sebagai petunjuk.

Untuk REJECT gunakan fresh output dan file biasa berisi ASCII KEEP_EXISTING tanpa LF pada percobaan kedua. Semantik rc 1 dan kesalahan aktual sesuai penyebab di file (tipe salah, baca sebelum inisialisasi, label tak dikenal atau break di luar loop). Nama SEM_* merupakan kategori, bukan syarat ejaan pesan. ABI rc 1 dengan UnsupportedExtraParam. Kebijakan rc 3 beserta kode dan nama target atau fitur yang diminta. Kegagalan parsing argumen, alat hilang atau panic tidak memenuhi penolakan. Catat perintah, hasil aktual, identitas input, file sebelum dan sesudah, status proses dan alasan per percobaan. Simpan raw evidence di luar tree kandidat.

## 6. Aturan terminasi

- Neon menjaga scope dan memperkirakan dampak. Helium memperbaiki hanya hasil yang menyimpang. Reviewer memutuskan berdasarkan satu replay final. Tanpa pengerjaan tambahan bila semua D0–D5 terpenuhi.
- Jika ada ketidaksesuaian, laporkan ID dan saksi terkecil. Kelompokkan penyebab yang sama. Jalankan ulang hanya kasus terdampak selama perbaikan. Setelah binary berubah jalankan seluruh tabel sekali untuk penutupan.
- Bila alat, izin tracing, reviewer atau data tidak tersedia, status BLOCKED dengan nama prasyarat. Hentikan audit sampai prasyarat berubah. Jangan memesan evaluator, suite atau paket remediasi baru.
- Bila kontrak salah, bekukan keputusan yang terdampak dan catat erratum berversi dengan alasan independen. Dilarang mengubah expected agar cocok dengan binary. Tidak ada pengurangan denominator diam-diam.
- Setelah DONE, tutup snapshot itu. Buka kembali hanya bila bukti snapshot yang sama terbukti salah atau ada counterexample yang membatalkan klaim spesifiknya. Commit berikutnya punya status sendiri. Temuan di luar klaim menjadi backlog terpisah. Risiko keselamatan dapat menghentikan distribusi tanpa mengubah hasil empiris lama.
- Keputusan akhir satu baris: V0.1 <DONE|FAIL|BLOCKED> | SHA | binary digest | matrix digest | reviewer | log path | failing IDs or prerequisite. RELEASE tetap HOLD independen dari hasil ini.
