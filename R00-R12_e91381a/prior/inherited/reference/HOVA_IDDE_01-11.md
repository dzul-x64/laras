# HOVA • Keputusan arsitektur 01–11

**Status desain** — 01–02 disetujui pemilik. 03–11 dipilih melalui delegasi. Seluruhnya menjadi acuan perencanaan. **Status implementasi dan kualifikasi** — HOLD. Tidak ada klaim bahwa fitur target sudah tersedia.

**Tujuan** — Assembly x86-64 yang dapat dibaca manusia. Pemrogram memberi nama pada nilai. Compiler menentukan lokasi, menjaga batas lebar dan perilaku trap, serta menjelaskan biaya mesin. Satu cara kanonis per kebutuhan. Profil bootstrap memakai arti bahasa yang sama.

## Peta satu menit

~~~mermaid
flowchart TD
    S[Source dan kontrak] --> T[AST bertipe]
    T --> I[SIR semantik]
    I --> M[MIR target]
    M --> E[Alokasi dan ELF]
    T --> V[Verifier terintegrasi]
    I --> V
    M --> V
    E --> V
    V --> P[Publikasi atomik jika valid]
    Q[Audit rilis independen] --> R[Kualifikasi versi compiler]
    P --> R
~~~

Pengguna menjalankan satu compiler. Verifier internal memeriksa keluaran yang memerlukan validasi per kompilasi. Pemeriksa rilis eksternal menilai compiler, verifier dan bukti aktual. Rilis tetap tertahan bila bukti wajib hilang. Build lokal untuk diagnosis memakai lokasi terisolasi dan tidak memperoleh label rilis.

## 01 • Arsitektur dan kepercayaan — disetujui

| ID | Keputusan |
|---|---|
| 1.1–1.4 | B terintegrasi, verifikasi selektif, B functional core dengan mutasi lokal, E kontrak native dengan Lean sebagai fondasi dan SMT sebagai otomasi menuju kernel independen. |
| 1.5–1.7 | B satu executable modular. D keputusan normatif → semantik formal → kontrak executable → implementasi. C minimalkan komponen yang harus dipercaya. Konflik menahan klaim terkait. |
| 1.8–1.9 | C kewajiban berdasarkan risiko. D bukti statis → pemeriksaan runtime ekuivalen jika sah → tolak. Unchecked hanya untuk batas yang diizinkan eksplisit. Kebenaran compiler tidak dapat dikecualikan. |
| 1.10–1.12 | C mutasi lokal dengan kepemilikan eksklusif. C tipe per tahap, predikat dan bukti. C representasi bersama dengan penalaran independen. |
| 1.13–1.15 | C reproduksi bit-identik untuk input dan konfigurasi terkunci. C optimasi terbukti atau divalidasi. D anggaran dependensi terpisah untuk development, bootstrap, verifier, distribusi dan program pengguna. |
| 1.16–1.18 | C kegagalan transaksional. C otoritas eksternal membekukan kriteria. C seluruh bukti wajib harus terpenuhi bersama. |

## 02 • Self-hosting — disetujui

| ID | Keputusan |
|---|---|
| 2.1–2.3 | A Rust sebagai compiler awal. B subset minimal. D compiler HOVA lalu toolchain inti secara bertahap. |
| 2.4–2.6 | D seed independen. D Stage 2 dan 3 identik serta jalur silang. D Diverse Double-Compiling, bukti formal dan reproducibility. |
| 2.7–2.9 | D pensiunkan Rust hanya setelah recovery pengganti lolos. C epoch bootstrap berversi. C kunci seluruh faktor yang memengaruhi byte. |
| 2.10–2.12 | B optimasi minimum terukur. C migrasi diferensial Rust/HOVA/spesifikasi. C pemulihan dari versi valid terakhir, epoch stabil, lalu seed independen dan rebuild. |

## 03 • Subset bootstrap — seluruh rekomendasi diadopsi melalui delegasi

| ID | Pilihan dan batas |
|---|---|
| 3.1 C | Minimalkan total biaya implementasi, pembuktian dan pemeliharaan. Petakan fitur ke konsumen nyata. |
| 3.2 D | Integer signed/unsigned 8, 16, 32, 64, bool, usize/isize mengikuti target. Tanpa float. Konversi yang dapat kehilangan nilai tetap diperiksa. |
| 3.3 C | Struct, tagged union dengan payload dan match exhaustif. Tolak tag invalid pada batas data mentah. |
| 3.4 B | Generic sederhana melalui monomorfisasi. Dedup berdasarkan identitas tipe konkret. Deteksi siklus ekspansi dan laporkan batas sumber daya. |
| 3.5 B | Result dan Option sebagai tipe data biasa. Tanpa exception atau unwinding implisit. Error yang dapat dipulihkan dibedakan dari trap bahasa. |
| 3.6 C | Arena per fase, region dan lifetime terbatas. Referensi tidak boleh keluar dari region. |
| 3.7 D | Array tetap dan slice sebagai dasar. Koleksi dinamis internal sesuai kebutuhan. |
| 3.8 C | Slice UTF-8 immutable terpisah dari byte mentah. Periksa batas karakter saat membentuk slice teks. |
| 3.9 B | Fungsi bernama, recursion dan pointer fungsi bertipe. Periksa signature dan ABI panggilan. |
| 3.10 B | if/else, while, break, continue, return dan match untuk dekomposisi ADT. Label dan jump bahasa penuh tetap dipertahankan. |
| 3.11 B | Immutable secara default, mutasi eksplisit. |
| 3.12 B | Modul statis, impor eksplisit, graf antarmodul tanpa siklus. Rekursi fungsi dalam modul tetap sah. |
| 3.13 B | Ekspresi konstan, ukuran, alignment dan assertion statis. Arti arithmetic sama dengan eksekusi target. |
| 3.14 C | Akses mentah di blok eksplisit dan intrinsic minimal dengan kontrak efek. |
| 3.15 C | Inti freestanding dengan adapter platform. Linux x86-64 terlebih dahulu. |
| 3.16 B | Library internal minimum untuk alokasi, koleksi, teks, I/O dan diagnosis. Tidak ada tuntutan libc bagi program freestanding. |
| 3.17 B | Pertahankan kontrak dan identitas node, verifikasi lewat tooling eksternal saat bootstrap. Hilangnya metadata wajib menggagalkan kualifikasi. |
| 3.18 C | Whitelist berversi atas seluruh closure dependensi termasuk instansiasi generic. Uji fitur terlarang yang tersembunyi di impor transitif. |

Subset menentukan apa yang boleh digunakan source compiler untuk bootstrap. Subset tidak menghapus fitur HOVA yang sudah dijanjikan. Ketersediaan setiap kemampuan harus dibuktikan sebelum dipakai untuk membangun tahap berikutnya.

## 04 • Canonical IR dan representasi tahap

| ID | Keputusan | Pemeriksaan penentu |
|---|---|---|
| 4.1 | Pertahankan AST bertipe, SIR dan MIR. SIR menjadi acuan semantik operasi setelah pemeriksaan tipe. MIR membawa batasan mesin. | Satu definisi normatif per operasi, setiap lowering punya relasi yang diperiksa. |
| 4.2 | SIR memakai CFG dengan nilai SSA dan parameter blok untuk join. Lakukan migrasi bertahap bila format lama berbeda. | Dominasi, definisi tunggal, aritas dan tipe argumen setiap edge termasuk back-edge. |
| 4.3 | ID stabil untuk fungsi, blok, nilai, efek dan lokasi sumber. Pisahkan ID semantik dari urutan penyimpanan. | Penggantian nama sah harus lolos. Pertukaran operand pengurangan harus gagal. |
| 4.4 | Bawa literal bit-exact, signedness, width, mode overflow, operand berurutan, kondisi, successor dan trap site. | Tolak field kosong yang diwajibkan, versi ambigu, data ganda dan sisa yang tidak dikonsumsi. |
| 4.5 | Urutan efek observabel dan operasi yang mungkin trap dinyatakan eksplisit sesuai semantik. | Operasi gagal pada cabang yang dilewati tidak boleh dieksekusi. |
| 4.6 | MIR mencatat alias subregister, flag use/def, implicit operand, clobber, spill dan ABI. | Sisipkan penimpa CF sebelum JB dan pastikan ditolak. |
| 4.7 | Transformasi menerima kepemilikan eksklusif atau menghasilkan snapshot baru. Pertahankan input pembanding sampai validasi selesai. | Mutasi in-place tidak boleh mengubah bukti atau input referensi. |
| 4.8 | Data internal bertipe. Serialisasi berversi hanya pada batas proses, audit dan cache. | Round-trip, konsumsi penuh, batas ukuran dan determinisme lintas urutan alokasi. |

## 05 • Verifikasi formal dan translation validation

| ID | Keputusan | Syarat |
|---|---|---|
| 5.1 | Tulis implementasi satu kali. Spesifikasi mendefinisikan hasil yang sah secara independen. | Contoh sorting memerlukan urutan dan pelestarian multiset. Spesifikasi tidak boleh memanggil implementasi untuk memperoleh jawaban. |
| 5.2 | VCG membaca IR bertipe aktual. Hubungan source → IR serta IR → mesin tetap kewajiban terpisah. | Buktikan soundness penerjemahan, termasuk parse dan keterikatan source dalam batas kepercayaan yang disetujui. |
| 5.3 | Kontrak memakai precondition, postcondition, efek, invariant loop, ukuran terminasi bila diperlukan, dan data ghost. | Uji premise palsu, precondition yang menyingkirkan kasus wajib, dan erasure yang mengubah hasil. |
| 5.4 | Gunakan integer matematis untuk spesifikasi rentang dan bitvector untuk operasi mesin. | Buktikan hubungan keduanya pada signedness, widening, wrap dan trap. |
| 5.5 | Lean memeriksa fondasi dan komposisi. SMT membantu menghasilkan bukti. Kernel mandiri menjadi target setelah soundness dan kompatibilitas teruji. | Jawaban solver tanpa bukti yang dapat diperiksa belum memenuhi kewajiban machine-checked. Timeout atau unknown tidak memberi PASS. |
| 5.6 | Properti universal yang terbukti dan terikat ke implementasi tidak perlu divalidasi ulang per kompilasi. Gunakan validator per instance untuk pass yang belum terbukti universal. | Tidak boleh ada pass tanpa jalur verifikasi sah. Checker yang selalu menolak juga gagal cakupan. |
| 5.7 | Kontrak opsional program pengguna terpisah dari kewajiban compiler. | Runtime check hanya bila kontrak mengizinkan dan perilaku ekuivalen. Bukti compiler yang hilang tetap HOLD. |
| 5.8 | Pisahkan bukti model, bukti implementasi, observasi native dan reproduksi. | Kesimpulan tidak boleh melampaui bukti terlemah di jalur yang digunakan. |

**Contoh lintas tahap** — Untuk checked u8, 255 + 1 harus mencapai trap overflow di lokasi yang benar. Untuk wrapping.add hasilnya 0. Bila operasi dilewati cabang, tidak ada trap. Jalankan ketiganya dengan optimasi mati dan setiap mode yang dijanjikan. Bandingkan kelas trap, lokasi, nilai penuh dan efek. SIGILL saja tidak cukup.

## 06 • Memori dan runtime

| ID | Keputusan |
|---|---|
| 6.1 | Setiap alokasi punya pemilik, region dan batas. Akses baca dapat dibagi. Mutasi aman membutuhkan eksklusivitas atau mekanisme yang terbukti ekuivalen. |
| 6.2 | Bedakan alamat mentah dan pointer bertipe. Konversi tidak menciptakan hak dereference. Validasi provenance, ukuran, alignment, izin dan lifetime. |
| 6.3 | Slice membawa panjang. Index dan aritmetika ukuran diperiksa sebelum akses, termasuk perkalian ukuran elemen dan panjang nol. |
| 6.4 | Arena fase tidak menampung data yang harus hidup lebih lama. Gunakan ID stabil atau pindahkan kepemilikan. Uji akses sesudah reset dan reuse slot. |
| 6.5 | Array untuk panjang tetap, slice untuk pinjaman, buffer growable untuk panjang dinamis. Inline buffer hanya jika profil ukuran dan biaya stack membenarkannya. |
| 6.6 | Heap, I/O dan syscall lewat kemampuan eksplisit. Tidak ada GC atau allocator global wajib. Uji kehabisan memori, tulis parsial dan kegagalan cleanup. |
| 6.7 | Unsafe dibatasi ke operasi tertentu dengan syarat terdokumentasi. Tidak menonaktifkan validasi compiler, ABI atau publikasi. |
| 6.8 | Konkurensi tidak menjadi syarat bootstrap. Pekerjaan paralel harus identik dengan hasil serial dan tidak mengaktifkan relaxedWeakMemory. |

## 07 • Backend native dan target

| ID | Keputusan |
|---|---|
| 7.1 | Pertahankan baseline64 Linux x86-64 statis dan ABI SysV yang dijanjikan. Host dan target dipisahkan. Tidak ada deteksi CPU host yang diam-diam mengubah target. |
| 7.2 | Backend langsung dari MIR ke instruksi x86-64. Simpan aturan encoding, efek flag dan batas operand dalam deskripsi target berversi. Uji dengan oracle independen. |
| 7.3 | Setiap hasil alokasi harus melalui validator termasuk fixed ABI, interference, call clobber, stack alignment, spill dan no-spill. Gagal no-spill menghasilkan diagnosis eksplisit. |
| 7.4 | Tambahkan lowering panggilan langsung, nested call, rekursi dan pointer fungsi secara bertahap untuk bootstrap. Jangan landaskan bootstrap pada kemampuan yang baru dimodelkan. |
| 7.5 | Instruksi cabang membawa sumber flag. Checked unsigned memakai kondisi carry yang relevan, signed memakai overflow yang relevan. Periksa efek instruksi di antaranya. |
| 7.6 | Pertahankan linker eksternal selama transisi, validasi file final yang sama sebelum publikasi. Linker internal harus melewati uji diferensial dan kontrak pemetaan yang sama. |
| 7.7 | Periksa semua mapping, offset halaman 4096, alignment, overflow, alias, W^X, relocation, padding dan target transfer. Uji ELF cacat sebagai data tanpa mengeksekusinya. |
| 7.8 | avx512, aarch64Target, riscv64Target dan relaxedWeakMemory tetap ditolak pada semua pintu masuk. Tidak ada artefak baru atau fallback diam-diam. |

## 08 • Verifier independen dan sertifikat

| ID | Keputusan |
|---|---|
| 8.1 | Satu executable dengan modul validator terisolasi secara logika. Validator tidak memanggil algoritma kandidat untuk menentukan nilai benar. Isolasi proses opsional untuk diagnosis. |
| 8.2 | Bukti mengikat transaksi, source, konfigurasi, target, versi semantik, seluruh input/output tahap, proof dependencies dan byte final. Digest berfungsi untuk identitas operasional. Kesetaraan semantik tetap dibuktikan. |
| 8.3 | Sertifikat berupa saksi minimum. Gunakan data immutable bersama dan simpan pemetaan nilai, blok, lokasi dan efek yang tidak bisa disimpulkan murah. Jangan menggandakan seluruh IR tanpa kebutuhan. |
| 8.4 | Hanya verifier dapat membuat tipe hasil valid. Mutasi apa pun menghapus status valid. Build, report, ekspor, cache dan publish membaca hasil transaksi yang sama. |
| 8.5 | Periksa sebelum publikasi. Tolak bukti hilang, rusak, stale, berbeda target, berubah setelah validasi atau berakar pada manifest tidak sah. Uji penggantian artefak dan manifest bersamaan. |
| 8.6 | Kernel memeriksa bukti atas formula wajib lengkap. Pemeriksa terpisah merekonsiliasi ID kewajiban dengan sumber dan jalur aktual. Menghilangkan satu formula harus terdeteksi. |
| 8.7 | Optimasi eksplisit yang tidak dapat diverifikasi gagal tanpa publikasi. Pisahkan disabled, no-op, transformed, validated dan published. |
| 8.8 | Error menyebut tahap, ID aturan, lokasi, sebab dan status anak. Simpan bukti kegagalan. Jangan biarkan output valid terdahulu tampak sebagai keberhasilan baru. |

## 09 • Reproducibility dan bootstrap

| ID | Keputusan |
|---|---|
| 9.1 | Kunci source beserta perubahan lokal, toolchain, target, ABI, flags, locale, waktu, path, urutan, seed dan lingkungan yang relevan. Manifest final di luar pohon output yang diukur. |
| 9.2 | Dua root bersih dengan cache terpisah dan input yang sama. Catat identitas pelaksana nyata. Neon merencanakan dan menilai, Helium mengeksekusi. Root independen memerlukan lingkungan atau pelaksana independen yang memenuhi protokol. |
| 9.3 | Untuk source compiler S dan bootstrap B, bangun C1 = B(S), C2 = C1(S), C3 = C2(S). Tuntut byte C2 = C3 pada konfigurasi identik. Simpan seluruh hash dan log. |
| 9.4 | Lakukan DDC terpisah. Bekukan source parent P, source compiler S dan executable klaim X. Dengan compiler beragam T yang dipercaya untuk P, bangun T(P), lalu T(P)(S) dan bandingkan dengan X sesuai silsilah build yang diklaim. Dokumentasikan asumsi bahasa, target, seed, tool dan independensi. |
| 9.5 | Konvergensi mendukung reproducibility. DDC menguji hubungan source dan binary dalam asumsinya. Keduanya tidak menggantikan bukti semantik. |
| 9.6 | Cache dikunci oleh seluruh input semantik dan identitas proof. Uji cache kosong, hangat, korup, parsial dan beda versi. Karantina hasil meragukan dan bangun ulang. |
| 9.7 | Simulasikan recovery tanpa executable terbaru. Buktikan jalur dari seed, lintas epoch dan pemulihan setelah interupsi sebelum memensiunkan Rust. |

## 10 • Otoritas audit dan anti-drift

| ID | Keputusan |
|---|---|
| 10.1 | Gemini Neon Medium adalah planner. Gemini Helium Medium adalah executor. Keduanya tidak dapat mengubah standar penerimaan. Nama model bukan bukti independensi. |
| 10.2 | Otoritas eksternal membekukan manifest, oracle, ID, hitungan, alasan penolakan, versi checker dan batas kepercayaan sebelum hasil kandidat dilihat. Lindungi melalui kontrol akses eksternal. Hash dalam repo yang sama tidak cukup. |
| 10.3 | Gate menghitung verdict dari bukti mentah yang diperiksa. Input CLOSED, forged_pass=false atau jumlah kegagalan yang dilaporkan sendiri tidak memiliki otoritas. |
| 10.4 | Identitas logis terdiri atas kewajiban, root, fase, kasus, konfigurasi dan mutasi. Attempt dicatat terpisah. Cocokkan multiset lengkap, bukan prefix lima field. Tolak identitas kosong, duplikat, hilang, tambahan dan denominasi yang tidak dikunci. |
| 10.5 | FAIL, BLOCKED, PENDING, UNPROVEN, timeout, skip wajib, crash dan unknown menahan keputusan. Kegagalan wajib tunggal cukup. Percobaan ulang tidak menghapus kegagalan. Simpan bukti historis terpisah dari kandidat baru. |
| 10.6 | Untuk kontrol negatif, periksa akibat yang diharapkan, fase, kode, alasan, jalur, identitas proses, run ID dan ketiadaan efek terlarang. Kegagalan prasyarat tidak memenuhi kontrol semantik. |
| 10.7 | Uji evaluator dengan bukti gagal, data terpotong, pemalsuan ringkasan, penggantian root dan manifest, stale run, replay palsu, solver tidak menjawab dan verifier yang dilewati. Sertakan kontrol valid untuk mendeteksi gate yang selalu menolak. |
| 10.8 | Semua perubahan material membuka ulang klaim terdampak secara transitif. Terbitkan hasil atomik untuk satu kandidat. Jika manifest eksternal belum tersedia, lanjutkan pengujian lokal dan tahan kualifikasi. |

### Peta kewajiban audit

| Aturan | Bukti minimum |
|---|---|
| AUD-01 | Scope, revisi, batas, pemilik, risiko dan manifest yang dibekukan |
| AUD-02 | Setiap klaim terhubung ke pemakai, dependensi, kegagalan dan kewajiban |
| AUD-03 | Oracle, expected/forbidden outcomes dan cakupan theorem sebelum eksekusi |
| AUD-04 | Valid → mutasi → pulih, serta tantangan evaluator dengan sebab tepat |
| AUD-05 | Rekonsiliasi unit dan ID independen, kegagalan dan missingness dipertahankan |
| AUD-06 | Reproducer, akar sebab, perbaikan, invalidasi dan replay baru |
| AUD-07 | Cakupan wajib tidak kosong, kandidat tunggal, tidak ada penghalang tersisa |
| AUD-08 | Laporan yang dapat diputar ulang, provenance, batas bukti dan independensi |

## 11 • Migrasi Rust ke HOVA

| ID | Keputusan |
|---|---|
| 11.1 | Pertahankan compiler Rust sebagai baseline dan recovery. Pindahkan per komponen dengan spesifikasi independen sebagai oracle. Jangan port bug hanya demi kesamaan output. |
| 11.2 | Bekukan makna bahasa sebelum mengganti representasi. Pertahankan fixture historis dan diagnosis yang dijanjikan. Perubahan semantik perlu keputusan eksplisit. |
| 11.3 | Urutan port mengikuti dependensi nyata. Mulai dari utilitas deterministik, lexer, parser, tipe, SIR, MIR, alokasi, encoder, linker dan driver. Uji setiap batas sebelum mengganti jalur default. |
| 11.4 | HOVA baru berjalan sebagai pembanding sampai lulus kesetaraan, kontrol negatif, pembuktian, anggaran dan uji rollback. Jangan gunakan jalur Rust sebagai satu-satunya oracle. |
| 11.5 | Ukur waktu cold/warm, peak memory, jumlah alokasi, ukuran binary, waktu verifikasi dan bootstrap. Bekukan workload dan batas sebelum eksperimen. Tidak ada klaim efisiensi tanpa data. |
| 11.6 | Catat konsumsi stdlib dan dependensi per lapisan sesuai LSS-09. Prioritaskan representasi terkecil yang memenuhi kebutuhan dan biaya proof yang dapat dipertanggungjawabkan. |
| 11.7 | Pertahankan rollback per komponen dan epoch. Jangan menghapus Rust, Lean atau jalur pemulihan sebelum pengganti lulus seluruh kewajiban terkait dan otorisasi penghapusan tersedia. |
| 11.8 | M21 tetap HOLD sampai kewajiban historis selesai. R00–R12 adalah paket kerja arsitektur. M22 dan fitur deferred tidak otomatis dibuka oleh dokumen ini. |

## Penyerahan satu kali kepada orchestrator

**Neon Medium — planner.** Baca dokumen ini dan kedua referensi historis dalam paket. Susun graf dependensi, turunkan setiap keputusan dan butir kontrak lama menjadi kewajiban atomik dengan ID stabil. Bedakan keputusan desain, fakta baseline dan status eksekusi. Periksa perbedaan HEAD aktual terhadap 798ca69. Bekukan cakupan lewat otoritas eksternal sebelum mengevaluasi kandidat. Tetapkan pemilik, urutan, anggaran, jalur pemulihan dan bukti per kewajiban. Jangan menulis ulang kriteria untuk mengakomodasi hasil.

**Helium Medium — executor.** Kerjakan seluruh langkah yang diotorisasi sampai bukti lengkap atau hambatan konkret. Sebelum patch, rekam kegagalan lama. Setelah patch, uji kontrol valid, fault tunggal, pemulihan dan invalidasi downstream. Gunakan guard clause sebelum perubahan state dan publikasi. Catat asumsi yang berpotensi salah, contoh penyangkal, blind spot dan efek perubahan tiap handoff. Simpan checkpoint agar pekerjaan dapat dilanjutkan tanpa menafsirkan ulang keputusan.

**Pembagian peran ini menggantikan seluruh penugasan peran lama dalam lampiran**, termasuk penetapan Neon sebagai implementer. Kewajiban review independen, clean roots dan pembuktian tetap berlaku. Bila tidak tersedia reviewer atau gate independen, jangan mengklaim independensi. Tidak ada agent yang dapat menyetujui pengecualian normatif.

| Paket | Hasil yang wajib tersedia sebelum promosi |
|---|---|
| R00 | Snapshot input, matriks keputusan → kewajiban → konsumen, spesifikasi scope dan anggaran |
| R01 | A7.1/A7.2 dan A4.2 diperbaiki. A4.1 diregresikan. Jalankan probe di paket historis terhadap baseline dan kandidat. Pastikan kegagalan semantik dibedakan dari kegagalan alat. |
| R02 | Rekonsiliasi seluruh fitur lama, profil bootstrap dan penolakan empat fitur deferred |
| R03 | Semantik, SIR/MIR dan A2. Ubah operand upstream, regenerasi data turunan dan pastikan edge pertama yang invalid menolak. |
| R04 | Mutasi lokal, efek, lifetime, snapshot pembanding dan publikasi transaksional |
| R05 | Kontrak native, refinement, ghost state dan uji erasure. Spesifikasi source yang benar-benar dipakai harus terikat ke hasil. |
| R06 | VCG dengan inventaris kewajiban independen dan theorem soundness. Hilangkan satu kewajiban dalam salinan untuk menguji kelengkapan. |
| R07 | Proof root eksternal, Lean/SMT, A5. Tolak olean dan manifest pengganti bersama serta hasil pass stale pada build dan report. |
| R08 | A3 dengan rekonsiliasi tuple aktual dan lokasi trap, A6 dengan pemetaan utuh, A1 dengan komposisi universal atas seluruh profil yang dijanjikan. A7 diulang pada kandidat sama. |
| R09 | Kualifikasi backend, allocator dan pass tambahan. Buka ulang R08 bila jalur aktual berubah. |
| R10 | Compiler bootstrap minimum mampu membangun source compiler dalam subset yang diaudit. |
| R11 | Migrasi diferensial dan self-hosting penuh dengan rollback, pemeriksaan ulang setiap properti terdampak |
| R12 | Konvergensi, DDC, recovery, kualifikasi independen final, bukti lengkap dan catatan batas kepercayaan |

Kerjakan diagnosis dan perbaikan independen secara paralel bila aman. Tahan promosi yang bergantung pada gerbang gagal. Kualifikasi historis tidak mensyaratkan penambahan fitur bahasa masa depan. Gunakan jalur proof yang sudah sah bila tersedia. Target masa depan tidak boleh digunakan untuk menutup kewajiban historis.

### Referensi dan batas

- [Baseline audit 798ca69](https://github.com/dzul-x64/programming-language/tree/798ca69eeee5051b468cf144322f1c4e6717f89b) dan [SES AUD 241a33b](https://github.com/dzul-x64/software-engineering-standard/tree/241a33ba767c1869da1c7579b3721fe433510763/audit-standard). Ini referensi historis, bukan pembacaan HEAD terbaru.
- legacy/HOVA_Reaudit_70de17e_A1-A7_Neon_Medium_Helium_Medium.md memuat kontrak lama dan lampiran asli. Pertahankan kewajiban teknis dan cakupannya, terapkan koreksi peran di atas.
- legacy/HOVA_AUD_798ca69.zip memuat probe dan log diagnosis historis. Gunakan sebagai regresi tambahan. Placeholder prasyarat dalam arsip hanya untuk diagnosis lama dan dilarang sebagai bukti kualifikasi.
- Dokumen ini menyelesaikan keputusan desain dan mandat kerja. Grammar terperinci, theorem, source checker, manifest resmi dan bukti eksekusi adalah hasil pekerjaan yang harus dibuat dan diperiksa. Tidak ada klaim jaminan absolut.
