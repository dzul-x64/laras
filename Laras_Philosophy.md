# Laras — Filosofi dan keputusan desain

## Keputusan aktif B01–B12 • Satu bahasa untuk seluruh produk

Keputusan ini mengatur konflik dengan contoh terdahulu. Pertahankan H1–H16 dan seluruh kewajiban keselamatan. Bedakan keputusan desain dari kemampuan rilis.

- Satu frontend membentuk simbol, tipe, efek, rentang sumber, kepemilikan dan kewajiban. CLI, REPL, LSP, Larasdoc dan pemeriksa bukti mengonsumsi model yang sama. Lowering membutuhkan IR bertipe yang valid. UNKNOWN mempertahankan pemeriksaan dinamis atau menghentikan operasi yang wajib dibuktikan.
- Gunakan state bertipe per fase dan helper kecil dengan nama domain. Parameter posisi yang sulit dibedakan memerlukan nama. Compiler dan tooling menjadi pengguna pertama API yang stabil. Larang log pengerjaan di source. Dokumentasikan seluruh API publik dalam bahasa Inggris, termasuk biaya, kegagalan, kepemilikan dan contoh yang dapat dijalankan.
- Satu jalur transformasi koleksi melalui iterator lazy. Tidak ada collection comprehension. Contoh target `numbers.iter().filter(is_even).map(double).sum()`. Pembuatan rantai tidak membaca elemen. Setiap permintaan menarik input sesuai kebutuhan dalam urutan sumber. Predicate dipanggil sekali per elemen yang dikunjungi dan mapper sekali per nilai yang lolos. Konsumen awal berhenti tanpa membaca sisanya. Tidak ada koleksi perantara. `collect()` mematerialisasi hasil secara eksplisit. Efek, kegagalan, overflow dan cleanup tetap terlihat. Uji input kosong, penghentian awal dan kegagalan di tengah.
- Gunakan trait dengan metode default, constraint linear dan pemilihan target sesuai H13–H16. Alias transparan dan tipe nominal memiliki identitas berbeda secara eksplisit. Argumen bernama, default, shorthand field dengan nama yang cocok dan update struct harus menolak konflik. Evaluasi argumen sekali dalam urutan penulisan. Evaluasi konstan dibatasi dan deterministik. Resource terikat scope melalui with dan dibersihkan tepat sekali dalam urutan terbalik pada setiap jalur keluar.
- Core bebas OS. Gunakan array tetap jika cukup, stack bila aman dan PACE internal untuk heap tanpa GC atau pemilihan allocator rutin. Ukur pemakaian aktual, reuse, invalid handle dan double free. Pisahkan biaya adaptasi platform. Pertahankan seed pemulihan sampai jalur pengganti terbukti. Build normal mandiri menghasilkan ELF dan PE langsung.
- Satu branch laras-independent. Satu batch dengan checkpoint lokal yang dapat dipulihkan. Satu penulis per antarmuka. Jalankan pekerjaan independen saat input tersedia dan periksa hanya dampak transitif. Pertahankan bukti yang masih berlaku. Tidak ada CI atau siklus audit tambahan.

## Keputusan ekosistem • 28 Desember 2026

**Status desain dibekukan.** B01–B12 tetap berlaku. Bagian ini menentukan prioritas setelahnya dan mengatur konflik arah produk dengan contoh lama. Kemampuan rilis tetap memerlukan bukti per target.

### Satu bahasa, tiga target strategis

Satu frontend menentukan simbol, tipe, ownership, efek, urutan evaluasi dan aturan numerik. Backend menerima IR bertipe yang telah divalidasi. Backend boleh memilih representasi mesin dan ABI. Semua target yang mendukung suatu operasi wajib mempertahankan hasil, efek, kegagalan, pemeriksaan batas dan cleanup yang ditentukan Laras.

| Target | Peran | Batas |
|---|---|---|
| Native | Jalur utama aplikasi dan regenerasi mandiri. ELF Linux x64 dan PE Windows x64 langsung. | Build normal tidak memanggil compiler C. Seed tepercaya dan pemulihan dingin dilaporkan terpisah. |
| C | Transpiler publik opsional untuk portabilitas, embedded dan toolchain vendor. | Menghasilkan C yang dapat dibaca tanpa compiler eksternal. Kompilasi hasil C adalah langkah terpisah. Hindari undefined behavior, urutan operand yang tidak ditentukan dan ketergantungan tersembunyi. |
| WASM | Modul portabel untuk browser dan host terisolasi. | Nyatakan impor host, layout memori, batas dan hak akses. Akses berkas, jaringan dan waktu memerlukan kapabilitas host yang jelas. |

Tolak fitur yang tidak tersedia dengan diagnostik target dan lokasi sumber sebelum menerbitkan artefak. Hindari fallback diam-diam, runtime berlebih dan semantik ganda. Translator privat untuk recovery tidak otomatis memenuhi kontrak C publik. JavaScript, C++, Python dan Rust berada di luar tiga target strategis. Interoperabilitas melalui ABI tetap dimungkinkan.

### PACE dan GPMDI

Laras memiliki kontrak koleksi. PACE mengelola heap internal sesuai H16, termasuk anggaran, alignment, lease, reuse dan rollback. GPMDI (General-Purpose Morphable Data Infrastructure) adalah eksperimen pemilihan representasi data di atas layanan tersebut. Tidak ada kewajiban GPMDI pada core, List standar, compiler atau CVN.

Integritas mendahului efisiensi. Pilih hanya representasi yang memenuhi kontrak akses, urutan, identitas, kompleksitas yang dijanjikan serta validitas borrow dan iterator. Jangan memindahkan data saat pin atau alias aktif melarangnya. Siapkan bentuk pengganti dengan anggaran untuk puncak memori, validasi, lalu alihkan kepemilikan secara konsisten. Kegagalan harus mempertahankan keadaan lama. Penyimpanan persisten memerlukan kontrak I/O, durabilitas dan pemulihan eksplisit. Jangan mengubah List biasa menjadi koleksi berbasis disk secara diam-diam.

### Produk unggulan pertama

CVN (Compositional Visual Notation) menghubungkan persamaan, makna domain, penjelasan manusia, representasi visual dan kode Laras. Pertahankan ekspresi asli, cakupan simbol, satuan, asumsi, domain dan ketidakpastian. Pisahkan identitas simbol, makna dan glyph. Ambiguitas tetap terlihat sampai konteks menyelesaikannya. Interoperabilitas Typst dan LaTeX harus menyatakan subset dan kehilangan informasi. Glyph serta validasi kognitif masih eksperimental.

Satu produk aktif pada satu waktu. Inventori B12 tetap konsumen integrasi. CVN menjadi produk unggulan pertama sesudahnya. Turunkan fitur baru dari kebutuhan konsumen nyata atau masalah fundamental yang direproduksi. Pertahankan core kecil, paket domain opsional, dan gunakan kembali komponen matang. Jangan menjadikan pembangunan database, web framework, GPMDI, UI atau game engine sebagai prasyarat CVN.

## Keputusan sebelumnya • M6–M16 • 27 Desember 2026

H13–H16 memperbarui ejaan kontrak, abstraksi perilaku, pemilihan target dan kebijakan memori. Bila contoh lama berbeda, gunakan bagian ini. H1–H12 dan kewajiban teknis M1–M5 tetap berlaku. Ini spesifikasi tujuan. Status implementasi memerlukan bukti tersendiri.

### H13 · Ekonomi keputusan dan minimalisme sintaks

Programmer menyatakan maksud, batas keselamatan dan konsekuensi bisnis. Compiler atau runtime menangani pilihan mekanis jika deterministik, dapat dijelaskan dan menjaga semantik. Ambiguitas yang mengubah perilaku memerlukan intensi eksplisit. Nilai grammar dari jumlah konsep yang perlu dipelajari, keterbacaan dari atas ke bawah dan mutu diagnosis. Jangan menambah ejaan kedua untuk maksud yang sama.

Gunakan satu blok berindentasi untuk setiap kelompok, termasuk satu anggota. Satu baris memuat satu relasi atau satu kondisi. Urutan klausa fungsi adalah requires, ensures, lalu batas efek sebelum implementasi. Hilangkan blok kosong. Gunakan pola berikut sebagai bentuk kanonis.

    use:
        std: io, fs
        std.collections: List, Map

    const MAX_BUFFER = 4096

    type Percentage = u8:
        invariant:
            value <= 100

    fn common_prefix_length<T, U>(left: T, right: U, limit: usize) -> usize:
        requires:
            T, U: Reader, Seekable
            limit > 0
        ensures:
            result <= limit
        forbid:
            allocation
            blocking

        return scan_shared_prefix(left, right, limit)

Contoh memperlihatkan grammar. Helper ilustratif scan_shared_prefix dan operasi trait yang dipanggilnya harus memenuhi batas efek pada semua instansiasi sah. Blok requires memisahkan nama parameter tipe yang terikat di kiri tanda titik dua dari daftar trait di kanan. Semua kombinasi berlaku secara konjungtif. Contoh di atas berarti empat kewajiban trait. Klausa nilai diperiksa sesuai H4. Tolak nama tak terikat, constraint kosong, konflik dan duplikasi. Jangan mengubah kegagalan constraint menjadi runtime cast. ensures berlaku pada exit yang dinyatakan kontrak. invariant berlaku pada konstruksi dan batas observasi nilai sah, serta entri dan setiap back edge untuk loop. Jangan mempercayai invariant tanpa memeriksa pembentukan dan pemeliharaannya.

| Simbol | Makna kanonis |
|---|---|
| () | Parameter, argumen, tuple dan grouping ekspresi |
| [] | Koleksi linear, indeks dan slice |
| {} | Konstruksi record atau koleksi asosiatif |
| <> | Parameter atau argumen tipe pada konteks tipe, bedakan dari perbandingan |
| : | Relasi deklaratif atau pembukaan blok |
| , | Daftar anggota setara |
| . | Akses anggota atau jalur namespace |
| .. | Range |
| := dan = | Deklarasi lokal dengan inisialisasi dan assignment. Deklarasi const memakai = |
| -> dan ? | Hasil fungsi dan propagasi kegagalan |

Dalam use, prefiks sebelum titik dua adalah namespace. std: io, collections mengikat modul sehingga pemanggil menulis collections.List. std.collections: List mengikat List langsung. Jangan membuka anggota secara transitif. Benturan nama harus didiagnosis. Tidak ada bracket grouping atau keyword import alternatif. Pertahankan jalur migrasi untuk sintaks lama tanpa melipatgandakan grammar kanonis.

### H14 · Satu sistem trait

Gunakan trait dan impl eksplisit, komposisi dan method default. Constraint pada generic memberikan bounded polymorphism. Static dispatch menjadi default, dynamic dispatch harus eksplisit dan biayanya terlihat. Kesesuaian nama method saja tidak memberikan keanggotaan trait. Tepat satu implementasi sah harus dapat dipilih untuk satu pemakaian. Laporkan konflik beserta kedua lokasi. Implementasi tidak boleh memperkuat prasyarat, melemahkan jaminan atau melampaui batas efek trait.

Method default memakai operasi yang tersedia melalui kontrak Self. Tipe wajib menyediakan method yang tidak memiliki default. Uji penggunaan default, override, method hilang dan konflik. Tanpa keyword interface, implements, derive atau auto. Default method biasa tidak dapat menelusuri field arbitrer. Tulis Eq, Hash dan serialisasi secara eksplisit bila tidak dapat diturunkan dari operasi trait. Reflection dan static iteration dievaluasi hanya jika ada konsumen yang jelas. Jangan menambahkan procedural macro sebagai jalan pintas.

### H15 · Waktu evaluasi dan portabilitas

Gunakan if untuk percabangan dan invariant untuk domain nilai. Tanpa where atau when baru. Initializer const wajib selesai saat kompilasi. Binding immutable lokal boleh menerima input runtime. Batasi kerja, memori dan efek evaluator. Tolak input pengguna, waktu, akses host tersembunyi, operasi tidak didukung dan kehabisan batas dengan alasan yang berbeda. Gunakan aturan overflow dan layout target. Jangan beralih diam-diam ke runtime. Tunda keyword comptime. Nilai konstan tidak otomatis memberi hak membangkitkan kode.

Gunakan resolusi modul berdasarkan target. use memilih binding. Manifest atau pemetaan modul memilih implementasi menurut OS, arsitektur, ABI dan fitur target. Untuk tiap simbol yang diperlukan harus ada tepat satu pemenang. Nol atau lebih dari satu pemenang adalah diagnosis. Pemilihan dilakukan sebelum resolusi nama spesifik platform. Implementasi yang tidak terpilih tidak boleh menuntut SDK atau simbol target lain. Periksa tiap varian yang dijanjikan pada targetnya. Jaga kesamaan API portabel serta perbedaan capability yang terdokumentasi. Pisahkan cache menurut identitas target, dependensi, aturan dan toolchain.

### H16 · PACE native sebagai kebijakan memori

Adaptasi prinsip [PACE](https://github.com/civitas-project/pace) ke Laras. PACE Rust adalah referensi untuk penyimpanan objek bertipe dengan anggaran dan koordinasi. Jangan menganggapnya sebagai allocator global siap pakai. Jangan membawa Rust, Cargo, pustaka PACE Rust atau runtime scheduler wajib ke produk akhir. Catat revisi acuan saat memulai port dan periksa lisensi sebelum memindahkan kode.

| Lapisan | Tanggung jawab |
|---|---|
| core.memory | Layout, alignment, referensi, operasi pointer terbatas dan lifetime tanpa kebutuhan heap atau OS |
| alloc | Primitive alokasi, pertumbuhan, pelepasan, kegagalan dan backend native target |
| PACE native | Kebijakan default, anggaran byte terkelola, lifecycle dan penyimpanan bertipe bila diperlukan |
| Koordinasi opsional | Handle bergenerasi, lease, reservasi multi-resource, dependency graph dan worker terbatas sesuai konsumen |

Pengguna cukup membuat List<T>(). Tidak ada menu allocator wajib. Pilih stack, inline, region, pool atau heap hanya bila kesetaraan semantik, alignment, stabilitas alamat, alias, lifetime, drop dan kebijakan kegagalan dipertahankan. Gunakan jalur sederhana bila keputusan tidak dapat dibuktikan. Biaya perpindahan dan metadata harus terukur. Tidak perlu membangun semua strategi terlebih dahulu.

Untuk anggaran yang diaktifkan, nyatakan cakupan dan satuan byte. Pertahankan konservasi PACE U + C + R + A = L menurut definisi revisi acuan. Petakan kategori sebelum implementasi, tagih setiap byte terkontrol tepat sekali termasuk metadata, staging dan karantina yang masih ditahan. Reservasi sebelum publikasi, rollback saat gagal, tanpa overflow hitungan. Pisahkan anggaran dari RSS, stack, overhead OS dan alokasi eksternal yang tidak dilacak. Jangan menjanjikan transaksi database ACID atau bebas deadlock umum.

Tolak handle kedaluwarsa termasuk setelah reuse. Atur risiko wrap generasi. Objek yang sedang dipinjam atau harus stabil tidak boleh dipindah sembarangan. Koordinasi lintas thread hanya ditautkan saat digunakan. Program skalar tanpa heap tidak boleh menarik pool, scheduler atau engine transaksi. forbid allocation mencakup jalur pertumbuhan dan cleanup. Jaminan statis dan pengukuran runtime dilaporkan terpisah.


## Landasan desain • c17f1c0 • 27 Desember 2026

Laras adalah bahasa native general-purpose yang mengutamakan manusia dan dapat memeriksa properti program dalam model yang dinyatakan. Enam sasaran produk ialah keterbacaan, kebenaran, produktivitas, performa, kemandirian dan kemudahan menemukan API. Ukur hasil melalui perjalanan instalasi → proyek → edit → diagnosis → dokumentasi → eksekusi → distribusi. Compiler, core, std, LSP, Larasdoc dan aplikasi pertama menjadi konsumen fitur bahasa. Self-hosting membuktikan kemampuan tertentu dan tidak mengesahkan semua semantik.

Bagian ini mengendalikan perubahan terbaru. H1–H6 di bawah tetap berlaku untuk kontrak, bukti, T01–T08, performa dan keselamatan. Roadmap menyimpan semua ide beserta tingkat komitmennya. Contoh yang belum diterima frontend adalah rancangan. Status lama terbatas pada kandidat lama. Larangan memperlemah kriteria tetap aktif.

### H7 · Membaca dari atas ke bawah

Manusia menulis intensi, compiler menyimpulkan konsekuensi, tooling menjelaskan hubungan keduanya. Baca deklarasi dari input ke hasil lalu kewajiban dan implementasi. Satu baris untuk satu perhatian utama. Nama dan tipe menjelaskan arti lokal, biaya tersembunyi harus dapat diperiksa. Tampilkan detail bertahap melalui source, inlay yang opsional, hover, Larasdoc dan trace atas permintaan. Editor tidak boleh menghitung semua trace ketika mengetik. Hindari dua cara untuk maksud yang sama, konversi diam-diam, truthiness, ++/--, ternary duplikat dan operator dengan alokasi yang mengejutkan.

### H8 · Tipe dan pembaruan nilai

Alias transparan, distinct memberi identitas nominal dengan representasi dasar yang sama. Refinement awal terbatas pada batas integer dan pengecualian konstanta. Tolak konstanta yang melanggar, validasi input dinamis secara eksplisit dan jaga invariant setelah mutasi. Periksa overflow bertanda termasuk MIN / -1 secara terpisah. Generic, tuple, struct dan enum bertag memungkinkan data valid dibentuk secara langsung. Pisahkan parser, simbol, tipe, flow, layout, lowering dan emitter dengan state minimal per fase. Typed struct dan IR linear saling melengkapi. Representasi internal terkompresi boleh dipakai di balik API bertipe jika ada alasan biaya. Jangan pindahkan seluruh state ke satu objek global.

Bentuk target berikut memperluas aturan mutabilitas yang sudah ada.

    x: i32, y: i32 := 0, 0
    a, b := coordinates()
    x, y = y, x

Baris terakhir mensyaratkan dua target mutable yang sudah ada. Contoh terpisah, bukan satu program. Semua nama deklarasi baru masuk scope sesudah RHS. Evaluasi RHS tepat sekali dari kiri ke kanan memakai binding sebelumnya. Bekukan semua nilai sebelum penyimpanan pertama. Periksa aritas, tipe, move, lifetime dan target duplikat. Jangan campur deklarasi dengan assignment. Izinkan posisi buang _ dengan kewajiban cleanup dan must-use tetap berlaku. Awali dengan tempat lokal berbeda. Target kompleks memerlukan aturan evaluasi alamat dan bukti tidak beralias. Kegagalan RHS mencegah penulisan oleh assignment, efek RHS terdahulu tetap terjadi. Ini tidak menjanjikan atomicity lintas thread. Jangan menambah heap hanya untuk swap.

### H9 · Siklus hidup resource

Gunakan ownership, penghancuran otomatis deterministik dan kewajiban linear. Tanpa keyword defer atau with baru. Setiap nilai yang masih dimiliki dibersihkan sekali dalam urutan terbalik pembentukan pada keluar scope normal dan propagasi error. Nilai pindah tidak dihancurkan di pemilik lama. Tangani konstruksi parsial dan assignment pengganti. Cleanup otomatis tidak boleh menyamarkan kegagalan yang harus diketahui pemanggil. Sediakan finish atau close eksplisit dengan hasil bertipe bila diperlukan. Transaksi aktif harus mencapai keadaan terminal sah. Commit yang gagal mengikuti kontrak status resource, jangan mengasumsikan rollback selalu aman. Tidak ada janji unwind saat abort, penghentian paksa atau kehilangan daya. Efek destructor ikut dihitung.

### H10 · Efek minimal dan batasan linear

Efek diinferensikan tanpa daftar wajib di signature. Pada awal blok fungsi gunakan requires, ensures, lalu pure atau blok forbid, satu klausa per baris sebelum pernyataan executable. Klausa adalah metadata semantik. Contoh desain:

    fn update_document(document: Document):
        forbid:
            blocking
            process
            disk_write

        analyze(document)

Kamus awal internal memuat alloc, read, write, blocking, process, network, unsafe dan trap. read/write menyatakan keadaan eksternal. disk_write mempersempit write ke filesystem. Pertahankan detail sumber seperti jam, random dan IO. Tetapkan satu ejaan publik per efek, gunakan allocation untuk alloc pada forbid. pure melarang efek observabel eksternal, nondeterminisme, blocking dan unsafe yang tidak terverifikasi. Alokasi lokal tetap tercatat, dapat dilarang terpisah. pure tidak menjanjikan bebas trap atau terminasi. Jangan menghapus trap atau mengubah urutan efek berdasarkan pure saja.

Ringkasan may-effect adalah gabungan efek lokal dan seluruh callee yang mungkin, termasuk cleanup. Selesaikan siklus rekursif per komponen terhubung kuat sampai stabil. Panggilan asing atau target tak diketahui membawa ketidakpastian konservatif. Blokir jaminan yang belum dapat dipastikan. Laporkan jalur pemanggilan penyebab. Ringkasan tidak membuktikan urutan. Gunakan CFG dan versi efek pada jalur relevan, serta happens-before untuk konkurensi. Perubahan ringkasan API publik masuk pemeriksaan kompatibilitas. UKUR CPU, memori dan latency secara terpisah. Larangan blocking tidak membuktikan idle yang murah.

### H11 · Dokumentasi yang hidup

Gunakan bahasa Inggris pada API. # menjelaskan alasan atau invariant implementasi, ## mendokumentasikan deklarasi berikutnya, #! mendokumentasikan modul. Simpan riwayat di Git, rencana di roadmap, bukti di luar source. Hilangkan klaim milestone, log benchmark dan status agen dari source terpelihara dengan menjaga alasan teknis yang masih berlaku. Larasdoc adalah komponen native dengan satu antarmuka publik laras doc. Ambil simbol, tipe, kontrak, contoh dan origin dari model semantik bersama. Bedakan Declared, Inferred, Proven, Observed dan Unknown per properti. Jaga keterlacakan versi dan asumsi. Jangan mengeksekusi contoh tidak tepercaya secara implisit.

### H12 · Produktivitas dan biaya pembuktian

Bekukan batas modul, tentukan perubahan terkecil yang menghasilkan perilaku nyata dan tetapkan ekspektasi independen sebelum implementasi. Gunakan satu repo dengan komponen terpisah secara logis. Pekerjaan dapat diparalelkan jika kontrak stabil dan penulis tidak bertabrakan. Satu Helium menjalankannya sesuai kesiapan. Pemilik menentukan filosofi dan perubahan kontrak. Tidak perlu persetujuan ulang untuk keputusan implementasi yang telah didelegasikan. Ulangi hanya bukti yang dependensinya berubah. Validasi batas OS dan editor melalui pengamatan aktual. Pertahankan bukti formal yang masih sah dan kasus regresi yang menangkap kesalahan model. Tidak ada persentase otomatisasi atau angka commit yang memberi kelulusan.


## Landasan dari 39a94d4 • Bahasa yang dapat dibaca, diperiksa dan dijelaskan

Berlaku untuk laras-independent di 39a94d43522693b166352a3b906a3168dce3e1cb dan turunannya. Ini keputusan desain, bukan laporan bahwa fitur sudah tersedia. Bila terjadi konflik, keputusan c17f1c0 di atas mengendalikan. Pertahankan syarat teknis lama, hak pengguna, prioritas keselamatan dan target L6. Tanggal dan status versi sebelumnya hanya berlaku pada kandidatnya. Keputusan D berarti merumuskan pilihan yang memenuhi kebutuhan secara eksplisit, tanpa menebak ambiguitas.

### H1 • Bahasa harus nyaman dipakai untuk menulis compilernya

Mulai dari pemanggil yang manusia ingin baca. Tulis satu contoh penggunaan nyata, tentukan tipe dan kontrak yang diperlukan, implementasikan dalam jalur aktif, pindahkan konsumennya, lalu hapus jalur duplikat setelah paritas. Setiap fitur baru menyederhanakan compiler atau konsumen produk nyata pada perubahan yang sama bila prasyarat tersedia. Jika belum tersedia, catat fitur penghambat, pemilik, konsumen dan titik penghapusan bridge. Contoh usulan tidak mengubah tata bahasa.

- Gunakan TokenKind, Token, SourceSpan, SymbolId, TypeId, BlockId dan hasil bernama. Makna sentinel, bit, byte, register, instruksi dan opcode dibatasi di adapter representasi. Hindari nama lokal yang memaksa pembaca menghitung offset. Gunakan parameter bertipe untuk mode, error terstruktur dan guard clause.
- Pisahkan lexer, parser, resolusi, analisis, lowering, verifikasi, optimasi, encoding dan linking melalui data yang jelas. Satu aturan semantik dipakai CLI, REPL, LSP, docs, evaluator dan backend. Hindari parser mini per alat. Struktur array paralel boleh berada di balik TokenStore jika invariannya dijaga dan manfaatnya terukur. Pertahankan array tetap untuk ukuran tetap, view untuk pinjaman, buffer pemanggil untuk output terbatas. Pilih koleksi growable hanya dengan alasan umur, kapasitas dan biaya.
- Ekstraksi fungsi wajib mengurangi state yang harus dilacak manusia. Wrapper kosong, memindahkan tubuh raksasa, file tanpa konsumen dan reference yang tidak dieksekusi tidak memenuhi migrasi. Dokumentasikan API publik melalui tujuan, kontrak, kegagalan, contoh yang dapat dijalankan, biaya serta safety bila relevan. Jelaskan alasan pada batas yang mengejutkan. Ukuran fungsi, kedalaman dan kompleksitas adalah indikator review.
- Fitur yang dituju meliputi linear dan affine types, borrow dan lifetime berbasis graf, escape analysis, inisialisasi pasti, effect system, kontrak fungsi, invariant loop, match exhaustif dan cleanup deterministik. Linear dikonsumsi tepat sekali pada setiap jalur yang diwajibkan, affine paling banyak sekali. Nyatakan aturan unwind dan trap sebelum menurunkan cleanup. Efek eksternal yang tak termodelkan tidak dianggap murni. Setiap sintaks baru memerlukan satu bentuk kanonis dan kasus negatif.

### H2 • Kontrak dan batas kebenaran

Setiap operasi memiliki domain, precondition, postcondition, invariant, transisi, kegagalan, observasi dan kewajiban. Untuk setiap input dan konteks sah, semua jejak implementasi harus diizinkan spesifikasi, termasuk urutan efek, perubahan memori, trap dan terminasi bila dijanjikan. Pastikan ada eksekusi yang memenuhi kewajiban kemajuan. Bedakan semantik bahasa dari aturan bisnis yang harus dinyatakan eksplisit. Identitas input meliputi versi bahasa, modul, konfigurasi, ABI, target dan asumsi. Jangan mempersempit domain, memperkuat syarat pemanggil atau melemahkan hasil agar bukti lulus.

Utamakan konstruksi yang mencegah keadaan ilegal. Buktikan properti inti yang stabil. Gunakan pemeriksaan exhaustif pada domain terbatas, perbandingan antarjalur, generasi kasus berbasis properti dengan seed, validasi translasi dan injeksi kegagalan untuk komponen yang sesuai. Satu reproduksi minimal yang membedakan hasil benar dan salah menjadi regresi permanen. Tanpa pengulangan audit menyeluruh untuk perubahan lokal.

| Kelas bukti | Arti dan batas |
|---|---|
| V0 | Klaim, belum ada pengamatan |
| V1 | Diterima compiler, belum membuktikan perilaku |
| V2 | Kasus konkret termasuk regresi |
| V3 | Eksplorasi property-based atau differential, termasuk variasi input |
| V4 | Semua kasus pada domain terbatas yang disebutkan, dengan oracle independen |
| V5 | Derivasi formal yang diperiksa dalam model dan asumsi yang disebutkan |

Catat kelas per properti. Banyak V2 tidak menjadi V5. Fixed point tidak membuktikan semantik. Bukti kalkulus tidak otomatis berlaku untuk compiler aktual.

### H3 • Otoritas dan trust

| ID | Batas kepercayaan | Pemeriksaan minimum |
|---|---|---|
| T01 | Spesifikasi | Aturan berversi, domain, efek, model gagal, tidak kontradiktif |
| T02 | Source ke typed IR | Cocokkan binding, operator, tipe, operand, urutan, cabang, efek, asal dan kelengkapan |
| T03 | Cakupan kewajiban | Enumerator tepercaya menghitung ulang semua kewajiban wajib dan memeriksa identitas serta konteks |
| T04 | Kernel proof checker | Periksa derivasi bertipe dari premis sah, tolak klaim kosong dan bukti rusak |
| T05 | Pengikatan bukti | Validasi identitas program, aturan, target, asumsi dan dependensi termasuk pada cache hit |
| T06 | Model eksekusi | Width, signedness, shift, floating point, pointer, alias, alignment, memori, short circuit, trap, ABI, konkurensi, IO dan OS |
| T07 | Enforcement | Guard hanya hilang untuk properti dan titik program yang dibuktikan, termasuk setelah optimasi |
| T08 | Akar kepercayaan | Provenance seed, bootstrap terukur, replay certificate, kontrol negatif, mutation dan kompilasi beragam saat akar berubah |

Helium, generator bukti, solver, optimizer, cache, backend dan renderer tidak boleh mengesahkan diri. Selama komponennya belum divalidasi, nyatakan komponen yang masih dapat mematahkan jaminan sebagai TCB aktual. Mesin semantik bersama mengurangi drift tetapi dapat memiliki bug bersama. Validator harus mampu menolak mutasi yang generator terima. Kernel kecil dapat dipaketkan dalam executable yang sama. Produk akhir tidak mewajibkan Rust, Lean, Python, solver eksternal, compiler C, SDK compiler, linker eksternal atau service audit. Batas OS dan adapter editor dinyatakan terpisah.

### H4 • Verdict dan tindakan

PROVEN memerlukan derivasi sah dari asumsi yang dapat dipenuhi. DISPROVEN memerlukan saksi sah yang dapat direplay terhadap asumsi dan model. UNKNOWN berarti bukti dan sanggahan belum memadai. Asumsi kontradiktif mendapatkan diagnosis kontrak kosong. Jika konsistensi belum dapat ditetapkan, jangan berikan bukti tanpa syarat. SPEC_GAP dan INTERNAL_ERROR merupakan kegagalan penentuan aturan atau alat, tanpa verdict. Certificate rusak atau kedaluwarsa ditolak sebagai bukti, tanpa menyimpulkan program salah.

Type safety statis, ownership wajib dan definite initialization memblokir jalur jika belum dipastikan. Untuk properti dinamis, pertahankan guard atau trap persis sesuai spesifikasi bila bukti tidak mencukupi. Jika pemeriksaan tidak mungkin dilakukan dengan aman, blokir pemakaian tersebut. Counterexample terhadap bebas overflow tidak sendirinya membantah checked addition yang memang wajib trap. Optimasi tanpa bukti yang dipersyaratkan dibuang dan versi sebelumnya dipertahankan. Lint tidak mengubah semantik. Dilarang mengubah UNKNOWN menjadi PROVEN berdasarkan waktu, persentase tes atau persetujuan agent.

### H5 • Diagnostik sebagai kontrak pengguna

Setiap diagnosis wajib memiliki rule ID stabil, fase, severity, primary span, related spans, penyebab, fakta diketahui, ekspektasi, hasil aktual dan tindakan yang aman. Tambah saksi hanya bila tervalidasi. Bedakan syntax, semantik, konteks aliran dan intent yang dideklarasikan. Terapkan lima kategori evaluasi berupa penerimaan benar, penolakan benar, false positive, false negative dan salah diagnosis. Penolakan dengan alasan yang salah gagal conformance. Pertahankan soundness, kelengkapan pada cakupan decidable, presisi lokasi, konsistensi, determinisme, relevansi dan recovery.

CLI teks, JSON, REPL, docs, LSP dan Zed membaca data yang sama. Cegah cascade turunan tanpa menyembunyikan akar independen. Severity error, warning, hint dan note terpisah dari asal lint dan verdict. Tingkat lint allow, warn, deny, forbid hanya mengatur lint. Forbid tidak bisa dilonggarkan pada scope anak. Tidak ada konfigurasi yang membungkam pelanggaran keselamatan wajib. Terapkan lint kontekstual pada magic number, nesting, kompleksitas, fungsi besar, penamaan, flag ambigu, array paralel terbuka, konstruksi byte manual, duplikasi semantik, alokasi atau abstraksi berlebih, API tanpa dokumentasi dan ketergantungan modul terlarang.

### H6 • Responsivitas dan produktivitas

Satu sesi utama Helium Medium. Pecah kerja berdasarkan dependensi bukti, bukan nomor tahap. Pekerjaan yang aman dan independen tetap berjalan saat properti lain menunggu. Pemeriksaan cepat terjadi pada perubahan relevan. Pengujian platform, eksplorasi mahal dan pembuktian mendalam dibatasi sumber dayanya, dapat dibatalkan dan berjalan di luar jalur mengetik. Review terpisah dipakai untuk perubahan berisiko pada TCB, milestone dan rilis. Pemeriksaan yang diwajibkan tetap harus lengkap sebelum klaim terkait diterima. Tidak ada kewajiban GitHub Actions, controller tiga sesi atau audit setiap commit.

Saat idle, editor tidak boleh melakukan polling aktif, memindai ulang seluruh pohon, menulis file berulang atau menjalankan compiler tanpa perubahan. Prioritaskan dokumen terbuka dan dependensi hidup. Batalkan kerja usang, gabungkan perubahan dan tolak hasil dari epoch lama. Hanya simpan hasil berguna. Perubahan komentar dapat membatalkan lokasi tanpa membatalkan bukti semantik bila ekuivalensi terjamin. Bila identitas relevan tidak diketahui, hitung ulang. Ukur waktu, CPU, memori, proses anak, IO dan volume tulis secara terpisah. Jangan menukar kebenaran dengan panel masalah yang kosong.


## Keputusan mengikat • Kemandirian L6 dan source yang manusiawi • 25 Desember 2026

Berlaku mulai cce0833. Bagian ini mengatasi konflik dengan keputusan lama tentang ketergantungan, urutan target dan status. Seluruh persyaratan lain, termasuk keselamatan, DX, biaya I/O, formal verification native dan tahapan 00–16 tetap berlaku. Contoh gaya tidak meresmikan sintaks baru.

**Laras harus mampu mengembangkan, mengompilasi, memverifikasi, men-debug, mendokumentasikan dan mendistribusikan dirinya sendiri.** Compiler, standard library, aplikasi bisnis dan tooling resmi menjadi contoh penggunaan bahasa. Saat kemampuan bahasa kurang, perbaiki kemampuan umum dan pakai pada konsumen nyata. Larang semantik kedua dalam tool, simulator eksternal, fallback diam-diam atau perubahan generated source selepas emisi.

### Source yang manusiawi

1. Nyatakan tujuan operasi. Pembaca pipeline harus dapat mengikuti pemuatan source, tokenisasi, parsing, analisis, lowering dan emisi dari nama serta tipe.
2. Gunakan tipe domain seperti Token, Span, Path, ModuleId dan Diagnostic. Bedakan identitas yang tak boleh tertukar. Pakai tipe primitif saat memang menyatakan nilai primitif.
3. Beri nama pada status dan konstanta. Bandingkan kata dengan literal string. Terjemahkan typed error menjadi exit code hanya di batas CLI.
4. Rawat source terbaca secara langsung. Pisahkan output generator deterministik dan bootstrap dari source yang diedit manusia.
5. Buat fungsi dapat dipahami dari parameter, hasil dan efek lokal. Kepemilikan state jelas, hindari slot global serbaguna.
6. Nyatakan alokasi, ownership, lifetime, kegagalan I/O serta kompleksitas operasi pada batas yang relevan. Pelepasan resource deterministik, tanpa GC.
7. Gunakan array untuk ukuran tetap dan koleksi tumbuh saat dibutuhkan. Generic dapat dispesialisasi compiler tanpa menulis ulang semantik per tipe. Minimalkan dependensi dan biaya abstraksi.
8. Profilkan sebelum optimasi. Ukur kembali kualitas diagnostik, memori, waktu dan byte tulis dengan input sama.
9. Pecah menurut tanggung jawab. Hindari fragmentasi, pembatasan baris mekanis, wrapper yang membocorkan layout, dan abstraksi untuk kebutuhan hipotetis.
10. Uji ergonomi melalui source compiler, CLI, REPL, LSP dan aplikasi pengguna. Gunakan satu cara kanonis untuk maksud yang sama.

Offset, encoding byte, pointer mentah, ABI, nomor syscall dan register hanya di bagian yang memerlukan representasi fisik, misalnya allocator, codec, emitter atau adaptor OS. Kode domain memakai operasi bermakna seperti membaca token, menggabungkan path dan mencocokkan perintah. Setiap pengecualian harus dapat dijelaskan dari invariant atau pengukuran.

### Kemandirian dan kepercayaan

- Satu frontend dan aturan semantik untuk file, tooling interaktif, verifikasi dan semua generasi. Fixed point, paritas perilaku dan kebenaran terhadap spesifikasi adalah tiga klaim terpisah. Bandingkan masing-masing dengan bukti yang sesuai.
- Produk akhir bebas Rust, Python, Lean dan patch generated source. JavaScript, Bun, WSL, MSVC, GCC, Clang dan linker eksternal tidak wajib untuk jalur native rutin. Shell hanya sebagai sarana peluncur opsional. API OS, ABI, editor host dan layanan aplikasi yang memang dipilih harus dinyatakan. WSL Debian dan QEMU khusus pengujian lintas target.
- Bootstrap C terbangkit boleh dipertahankan untuk pemulihan saja dengan source revision, metadata dan prosedur reproduksi offline. Seed pertama dan asumsi host tetap masuk batas kepercayaan. L6 tidak menyatakan dapat memulai dari mesin kosong tanpa seed.
- Python untuk observasi independen selama transisi harus di luar source produk dan tanpa hak mengubah kandidat. Akhir migrasi menuntut nol Python dalam tree produk utama. Semua workflow inti harus berjalan tanpa observer eksternal.
- Bekukan Lean redundan. Petakan setiap kewajiban lama ke properti, asumsi, implementasi aktual dan bukti pengganti. Pertahankan bukti unik sampai pengganti tervalidasi dan arsip dapat dipulihkan. Jangan menghapus satu-satunya bukti atau memperlakukan replay sebagai teorema.
- Pisahkan pembuat kewajiban dan pencari bukti dari kernel kecil yang memeriksa langkah, asumsi dan identitas properti. Ikat properti dengan source, IR, target dan aturan lowering yang relevan. Inventarisasi kode yang harus dipercaya, termasuk penerjemah yang belum terbukti. Kernel tidak boleh mempercayai verdict generator. Bukti rusak atau tak lengkap, Unknown dan Uncheckable tidak memberi status Verified.
- Windows x64 native dan Linux x64 lebih dahulu. Linux AArch64 melalui QEMU di WSL Debian sesudah kedua x64. Labeli bukti emulasi. Target lain tetap mengikuti cakupan yang ditunda.

---

**Status • Dibekukan 22 Desember 2026, diperbarui 25 Desember 2026 untuk pengembangan general purpose**
**Cakupan • Bahasa, compiler, runtime, tooling resmi, dan ekosistem**

> Maximize developer experience within correctness and safety constraints.
>
> Laras must deliver value before it reaches completeness.

Laras bertujuan memperpendek waktu dari ide hingga produk yang benar dan dapat digunakan. Bahasa ini menghargai tiga sumber daya sekaligus — perhatian manusia, kapasitas mesin, dan waktu pengembangan.

Dokumen ini menetapkan arah desain. Ketersediaan fitur di suatu rilis, ejaan sintaks final, dan angka performa memerlukan bukti tersendiri. Nomor keputusan tetap mengikuti pembahasan awal. Ke-47 keputusan awal dan 64 keputusan workflow menggunakan pilihan D. Strategi portabilitas juga mengikuti pilihan D.

**Domain keputusan 01–14 tetap dibekukan.** Bagian Arah produk menerapkannya pada [roadmap tahap 00–16](Laras_Roadmap.md).

## Identitas teknis

Identitas berikut dibekukan pada 22 Desember 2026 dan menjadi acuan penamaan di seluruh ekosistem Laras.

| Komponen | Nama baku |
|---|---|
| Bahasa | Laras |
| CLI | `laras` |
| Ekstensi berkas sumber | `.laras` |
| Manifest proyek | `laras.toml` |
| Language server | `laras-lsp` |
| Repositori | [`laras`](https://github.com/dzul-x64/laras) |

## Hierarki prioritas

**Developer experience (DX) adalah tujuan absolut.** Correctness dan safety membatasi pilihan yang sah. Laras harus mempertahankan perilaku yang dijanjikan serta jaminan kode aman. Fitur yang melanggar salah satunya gugur sekalipun mempercepat pekerjaan.

Di antara pilihan yang memenuhi kedua batas itu, gunakan urutan berikut saat tujuan bertentangan.

| Urutan | Prioritas | Aturan keputusan |
|---|---|---|
| 1 | Clarity and predictability | Utamakan kemampuan pembaca memprediksi hasil, biaya, dan jalur kegagalan. |
| 2 | Development speed | Perpendek waktu menulis, memahami, memperbaiki, menjalankan, dan mengirim perubahan. |
| 3 | Runtime efficiency | Minimalkan waktu eksekusi, alokasi, dan penggunaan memori. |
| 4 | Implementation simplicity | Pilih mekanisme internal yang lebih sederhana jika manfaat bagi pengguna setara. |
| 5 | Feature richness | Tambahkan kemampuan jika kebutuhan nyata membenarkan biaya tambahan. |

Contohnya, ketika compiler belum dapat membuktikan akses indeks aman, pertahankan pemeriksaan runtime yang memadai. Jika compiler sudah membuktikannya, hilangkan pemeriksaan redundan. Kedua jalur mempertahankan jaminan yang sama.

## Prinsip inti

1. **Simple by default.** Buat jalur dasar mudah dipelajari oleh siapa pun. Fitur lanjutan dapat dipelajari sesuai kebutuhan.
2. **Explicit when necessary.** Nyatakan keputusan saat beberapa interpretasi masuk akal.
3. **Infer only what is certain.** Hilangkan penulisan ulang fakta yang dapat diturunkan secara unik.
4. **Make invalid states unrepresentable whenever practical.** Utamakan tipe dan struktur yang mencegah keadaan ilegal.
5. **No hidden costs.** Buat konsekuensi penting seperti alokasi, pemindahan kepemilikan, dan dispatch dapat diprediksi.
6. **No unnecessary work.** Hilangkan pekerjaan, gunakan kembali hasil yang valid, proses hanya perubahan, lalu optimalkan sisanya.
7. **No mandatory garbage collection.** Pengelolaan memori aman tidak boleh bergantung pada garbage collector wajib.
8. **Complexity must justify its existence.** Setiap kompleksitas harus menghasilkan manfaat konkret yang sebanding.
9. **One canonical way to express the same intent.** Sediakan bentuk baku untuk maksud yang sama. Gunakan istilah teknis yang sudah mapan dan hindari jargon baru.
10. **Minimize time from intent to execution.** Kurangi hambatan dari penulisan kode sampai hasil dapat dijalankan.

Kejelasan mencakup tiga kemampuan pembaca — membaca kode, memahami operasinya, dan menjelaskan mengapa hasilnya terjadi. Laras bertanggung jawab atas latensi yang ditimbulkan compiler, abstraksi bahasa, runtime, pustaka standar, dan tooling resminya. Latensi perangkat keras, sistem operasi, atau layanan eksternal tidak sepenuhnya dalam kendali bahasa.

## 01 — Simplicity vs Capability

Pilih mekanisme paling sederhana yang cukup. Izinkan kemampuan lanjutan dengan aturan yang jelas dan biaya yang terlihat.

| ID | Fitur | Keputusan D |
|---|---|---|
| 1.1 | Lambda | Capture harus eksplisit. Hindari alokasi heap dan transfer kepemilikan implisit. Lambda tanpa capture dapat diturunkan menjadi fungsi biasa. |
| 1.2 | Generics | Deklarasikan parameter tipe secara eksplisit. Gunakan inferensi lokal saat pemanggilan dan hanya syaratkan kemampuan yang diperlukan. |
| 1.3 | Error handling | Gunakan `Result<T, E>` dengan propagasi eksplisit atau penanganan lokal. Hasil tidak boleh dibuang diam-diam. Hindari exception implisit dan alokasi heap wajib. |
| 1.4 | Nullability | Tipe biasa tidak menerima null. Gunakan `Option<T>` dengan bentuk ringkas untuk akses kondisional, alternatif yang dievaluasi bila perlu, dan propagasi yang kompatibel. Kode aman tidak boleh mengambil nilai tanpa pemeriksaan atau bukti keberadaan. |
| 1.5 | Async/await | Nyatakan operasi async secara eksplisit tanpa mewajibkan runtime async bagi semua program. |
| 1.6 | Pattern matching | Wajibkan penanganan seluruh kemungkinan dengan sintaks minimal. |
| 1.7 | Operator overloading | Batasi pada operator dengan makna konvensional yang tetap terjaga. |
| 1.8 | Macro | Gunakan fungsi bertipe saat kompilasi. Hindari manipulasi teks mentah. |
| 1.9 | Object orientation | Gunakan struct, komposisi, dan trait tanpa pewarisan kelas. |
| 1.10 | Polymorphism | Gunakan static dispatch secara default. Dynamic dispatch harus eksplisit. |
| 1.11 | Reflection | Batasi reflection saat kompilasi. Jadikan reflection saat runtime opsional. |
| 1.12 | Collections | Sediakan array dan slice. Nyatakan penggunaan koleksi dinamis secara eksplisit. |
| 1.13 | Concurrency | Gunakan structured concurrency dengan aturan ownership. |
| 1.14 | Extension | Perluas kemampuan melalui library tanpa mengubah grammar bahasa. |

**Contoh keputusan 1.3–1.4.** Pencarian pengguna dapat berhasil dengan data, berhasil tanpa data, atau gagal karena koneksi terputus. Bentuk konseptual `Result<Option<User>, DbError>` menjaga ketiganya tetap berbeda.

## 02 — Explicitness vs Convenience

Programmer menyatakan keputusan. Compiler menyimpulkan fakta yang pasti.

| ID | Fitur | Keputusan D |
|---|---|---|
| 2.1 | Type inference | Gunakan inferensi lokal dan kontrak fungsi eksplisit. |
| 2.2 | Type conversion | Konversi otomatis hanya jika aman, unik, dan tidak kehilangan informasi. |
| 2.3 | Mutability | Nilai immutable secara default. Mutabilitas harus eksplisit. |
| 2.4 | Ownership | Perlihatkan transfer kepemilikan pada operasi yang berpotensi membingungkan. |
| 2.5 | Borrowing | Simpulkan lifetime secara lokal. Nyatakan hubungan lifetime jika ambigu. |
| 2.6 | Memory allocation | Tunjukkan alokasi dinamis melalui API yang digunakan. |
| 2.7 | Resource cleanup | Lepaskan resource secara deterministik berdasarkan scope. |
| 2.8 | Integer division | Bedakan pembagian pecahan dan pembagian integer secara eksplisit. |
| 2.9 | Overflow | Periksa overflow secara default. Pilih wrapping atau saturating secara eksplisit. |
| 2.10 | Function arguments | Nama argumen opsional kecuali diperlukan untuk menghilangkan ambiguitas. |
| 2.11 | Default values | Deklarasikan nilai default. Hindari nilai tersembunyi. |
| 2.12 | Imports | Nyatakan dependensi secara eksplisit. Batasi impor global implisit pada prelude minimal. |
| 2.13 | Unsafe operations | Tandai dan isolasi batas unsafe secara eksplisit. |
| 2.14 | Error propagation | Propagasi harus eksplisit tanpa konversi error tersembunyi. |
| 2.15 | Syntax | Tetapkan satu bentuk kanonis untuk operasi yang setara. |

## 03 — Development Cost vs Execution Cost

Minimalkan waktu tunggu selama pengembangan. Pindahkan optimasi mahal ke build distribusi bila menguntungkan, dengan semantik dan jaminan keselamatan yang tetap sama.

| ID | Aspek | Keputusan D |
|---|---|---|
| 3.1 | Compilation | Kompilasi secara inkremental. |
| 3.2 | Optimization | Utamakan kecepatan iterasi saat pengembangan dan optimasi hasil saat distribusi. |
| 3.3 | Memory management | Gunakan pemeriksaan statis ownership dan lifetime tanpa GC wajib. |
| 3.4 | Safety checks | Hilangkan pemeriksaan yang terbukti redundan. |
| 3.5 | Formal verification | Gunakan analisis lokal dengan batas komputasi. Bukti yang belum cukup tidak memberi izin untuk melepas pemeriksaan. |
| 3.6 | Generics | Terapkan spesialisasi secara selektif berdasarkan biaya. |
| 3.7 | Linking | Gunakan linking inkremental jika menguntungkan. |
| 3.8 | Caching | Utamakan RAM. Persistensi selektif dan berbatas hanya bila penghematan terukur. Batalkan hasil yang terdampak. |
| 3.9 | Linting | Integrasikan lint dengan analisis semantik. |
| 3.10 | Formatting | Gunakan formatter kanonis dan inkremental. |
| 3.11 | Testing | Pilih pengujian berdasarkan perubahan dan risiko. |
| 3.12 | Benchmark | Pilih benchmark berdasarkan potensi dampak performa. |
| 3.13 | Diagnostics | Berikan umpan balik lokal segera. Jalankan analisis berat di latar belakang. |
| 3.14 | Standard library | Susun pustaka secara modular. Sertakan hanya komponen terpakai jika memungkinkan. |
| 3.15 | Runtime | Pertahankan runtime minimal dengan kemampuan tambahan opsional. |
| 3.16 | Build system | Gunakan build deklaratif dan deterministik sejauh dependensi mendukung. |
| 3.17 | Interoperability | Nyatakan ABI secara eksplisit dan hindari wrapper berlebihan untuk integrasi eksternal. |
| 3.18 | Tooling | Gunakan satu mesin analisis semantik untuk compiler, LSP, lint, dan IDE. |

## 04 — Developer workflow

**Keputusan D untuk 4.1–4.64 dibekukan pada 22 Desember 2026.**

> One command per intent.
> Zero configuration to start. Explicit configuration to customize.

Satu perintah menyatakan tujuan developer. CLI menangani prasyarat teknis yang dapat ditentukan secara aman. Persetujuan atas perubahan kepercayaan tetap eksplisit. Contoh perintah di bagian ini menetapkan antarmuka yang dituju dan tidak menjamin ketersediaannya di setiap rilis.

### Proyek dan eksekusi

| ID | Aspek | Keputusan D |
|---|---|---|
| 4.1 | Alur terpadu | Satu CLI untuk file tunggal, proyek, dan pengembangan berulang. Jalankan file tanpa inisialisasi. Sediakan pembuatan proyek, pemeriksaan, kompilasi, eksekusi, formatting, dan pengelolaan dependensi. |
| 4.2 | Struktur proyek | Gunakan struktur minimal tanpa direktori wajib yang tidak diperlukan. |
| 4.3 | Entry point | Temukan secara otomatis dengan aturan deterministik. Laporkan ambiguitas. |
| 4.4 | Manifest | Jadikan `laras.toml` opsional untuk file tunggal. |
| 4.5 | Konfigurasi | Sediakan default yang memadai dan override eksplisit. |
| 4.6 | Artefak build | Pisahkan artefak dari sumber. |
| 4.7 | Cache | Gunakan hasil sesi lebih dahulu. Batasi cache disk opsional sesuai bagian 06. |
| 4.8 | Eksekusi | Temukan manifest dan tentukan nama keluaran secara otomatis. Periksa, kompilasi sesuai kebutuhan, dan jalankan dengan satu perintah. |
| 4.9 | Mode pengembangan | Pantau perubahan, bangun ulang bagian terdampak, lalu jalankan ulang setelah build berhasil. |
| 4.10 | Scripting | Jalankan file `.laras` secara langsung melalui CLI tanpa proyek. |

### Kompatibilitas lintas platform

| ID | Aspek | Keputusan D |
|---|---|---|
| 4.11 | Sistem operasi | Targetkan Linux, Windows, dan macOS. |
| 4.12 | CPU | Dahulukan x86-64 dan ARM64. |
| 4.13 | Cross-compilation | Gunakan CLI yang sama dengan target eksplisit. |
| 4.14 | Abstraksi platform | Sediakan API pustaka standar yang konsisten lintas OS. |
| 4.15 | Executable native | Dukung ELF di Linux, PE di Windows, dan Mach-O di macOS. |
| 4.16 | ABI | Pisahkan implementasi ABI sesuai target. |
| 4.17 | Kode khusus platform | Gunakan kompilasi kondisional eksplisit. |
| 4.18 | Kode khusus arsitektur | Isolasi intrinsic dan assembly. |
| 4.19 | Filesystem | Abstraksikan perbedaan path dan encoding antarplatform. |
| 4.20 | Pemilihan target | Gunakan host secara otomatis. Nyatakan target lain secara eksplisit. |
| 4.21 | Toolchain | Minimalkan dependensi eksternal dan dokumentasikan SDK yang diperlukan. |
| 4.22 | Distribusi | Hasilkan binary mandiri sejauh platform memungkinkan. |

### Dependensi

| ID | Aspek | Keputusan D |
|---|---|---|
| 4.23 | Package manager | Integrasikan ke CLI resmi. |
| 4.24 | Deklarasi | Nyatakan dependensi secara deklaratif di manifest. |
| 4.25 | Lockfile | Perbarui otomatis untuk operasi dependensi yang disetujui. |
| 4.26 | Sumber lokal | Pisahkan invalidasi cache dari persetujuan integritas. Edit sumber lokal tidak memerlukan relock manual. Perubahan dependensi atau toolchain tetap mengikuti kebijakan integritas eksplisit. |
| 4.27 | Penyimpanan | Gunakan cache bersama berdasarkan identitas isi. |
| 4.28 | Duplikasi | Gunakan kembali artefak identik yang kompatibel. |
| 4.29 | Offline | Dukung pengembangan tanpa jaringan setelah dependensi tersedia. |
| 4.30 | Pembaruan | Perbarui dependensi hanya atas permintaan eksplisit. |
| 4.31 | Integritas | Verifikasi checksum dan asal-usul dependensi. |
| 4.32 | Sumber paket | Dukung registry, Git, dan path lokal. |
| 4.33 | Ukuran dependensi | Minimalkan dependensi wajib dan jadikan fitur tambahan opsional. |

### Compiler dan verifikasi

| ID | Aspek | Keputusan D |
|---|---|---|
| 4.34 | Kompilasi | Proses hanya pekerjaan yang terdampak perubahan. |
| 4.35 | Analisis semantik | Gunakan analisis inkremental bersama. |
| 4.36 | Verifikasi | Integrasikan verifikasi ke compiler. |
| 4.37 | Lint | Periksa aturan inti tanpa proses terpisah. |
| 4.38 | Pengujian | Pilih pengujian berdasarkan properti dan dampak perubahan. |
| 4.39 | Benchmark | Jalankan secara opsional dan terarah. |
| 4.40 | Pesan kesalahan | Tampilkan penyebab, lokasi, dan perbaikan konkret. |
| 4.41 | Kesalahan berantai | Prioritaskan akar kesalahan. |
| 4.42 | Peringatan | Tampilkan hanya informasi yang dapat ditindaklanjuti. |
| 4.43 | Daemon compiler | Opsional, hemat sumber daya, dan otomatis berhenti saat tidak aktif. |
| 4.44 | Reproduksibilitas | Hasilkan build deterministik untuk input dan lingkungan yang sama. |

### Editor dan tooling

| ID | Aspek | Keputusan D |
|---|---|---|
| 4.45 | LSP | Gunakan mesin semantik compiler dalam language server resmi. |
| 4.46 | Editor | Hindari ketergantungan pada editor tertentu. |
| 4.47 | Formatting | Sediakan satu formatter kanonis. |
| 4.48 | Dokumentasi | Hasilkan dokumentasi dari sumber dan kontrak. |
| 4.49 | Debugging | Integrasikan debugger standar platform. |
| 4.50 | Refactoring | Gunakan analisis semantik. |
| 4.51 | Autocomplete | Proses secara inkremental dengan prioritas konteks lokal. |
| 4.52 | Profiling | Opsional tanpa overhead wajib. |
| 4.53 | Keluaran terstruktur | Sediakan JSON untuk IDE, CI, dan agen AI. |

### Instalasi dan distribusi

| ID | Aspek | Keputusan D |
|---|---|---|
| 4.54 | Instalasi | Sediakan satu paket sesuai platform. |
| 4.55 | Hak akses | Izinkan instalasi pengguna tanpa hak administrator. |
| 4.56 | Versi | Integrasikan pengelolaan versi ke tooling resmi. |
| 4.57 | Toolchain proyek | Izinkan penguncian versi per proyek. |
| 4.58 | Pembaruan | Terapkan pembaruan eksplisit dan atomik dengan dukungan rollback. |
| 4.59 | Penyimpanan | Batasi cache dan bersihkan artefak usang secara otomatis. Kebijakan ini berlaku pada berkas build, terpisah dari pengelolaan memori program. |
| 4.60 | Penghapusan instalasi | Sediakan proses yang bersih dan deterministik. |
| 4.61 | Deployment | Program hasil distribusi dapat dijalankan tanpa memasang compiler di mesin tujuan. |
| 4.62 | Packaging | Kemas executable dan resource melalui CLI. |
| 4.63 | CI/CD | Dukung eksekusi noninteraktif dan build yang dapat direproduksi. |
| 4.64 | Telemetri | Nonaktif secara default. |

### Peta perintah

| Tujuan | Perintah |
|---|---|
| Buat proyek baru atau inisialisasi direktori aktif | `laras new app` atau `laras init` |
| Jalankan file tunggal atau proyek aktif | `laras run hello.laras` atau `laras run` |
| Eksplorasi interaktif | `laras repl` |
| Pantau perubahan dan jalankan ulang | `laras dev` |
| Hasilkan executable biasa atau teroptimasi | `laras build` atau `laras build --release` |
| Periksa tanpa menghasilkan kode mesin | `laras check` |
| Format sumber | `laras fmt` |
| Tambah, hapus, atau perbarui dependensi | `laras add http`, `laras remove http`, `laras update` |
| Hasilkan dokumentasi | `laras doc` |
| Bersihkan artefak | `laras clean` |
| Bangun untuk platform lain | `laras build --target windows-x64`, `laras build --target linux-arm64`, `laras build --target macos-arm64` |

## 05 — Strategi portabilitas

**Keputusan D dibekukan pada 22 Desember 2026.** Gunakan satu frontend dan representasi semantik bersama yang independen dari platform. Kembangkan backend native secara bertahap dan sediakan backend C opsional untuk portabilitas. Isolasi perbedaan CPU, ABI, format objek, runtime, dan pustaka standar. Setiap backend harus mempertahankan semantik dan jaminan keselamatan Laras.

Snapshot C untuk bootstrap membangun compiler awal dari revisi tertentu. Backend C umum menerjemahkan program pengguna dan membutuhkan implementasi tambahan. Keberhasilan bootstrap belum menunjukkan dukungan lintas platform untuk program umum.

### Urutan implementasi yang disepakati

1. Stabilkan Linux x86-64.
2. Pisahkan asumsi Linux dan x86-64 dari inti semantik.
3. Capai self-hosting dan bootstrap dari snapshot C yang dihasilkan otomatis.
4. Sediakan backend C portabel.
5. Tambahkan Windows x86-64.
6. Tambahkan Linux ARM64.
7. Tambahkan macOS ARM64.
8. Tambahkan backend native lain sesuai kebutuhan.

### Batas host dan target • 24 Desember 2026

> Generalize what is shared. Specialize what differs. Recompute what is cheap. Persist only what is worth retaining.

Satu bahasa, satu model semantik, satu CLI. Host menjalankan compiler dan menangani file sumber, terminal, memori, waktu serta proses build. Target menentukan program yang dihasilkan. Contohnya, saat Windows membangun untuk Linux, compiler membuka sumber dengan API Windows dan menghasilkan program yang memakai ABI serta antarmuka Linux. Pisahkan dependensi alat host dari pustaka target. Jangan menjalankan alat target sebagai alat host.

| Keputusan | Kontrak |
|---|---|
| Seleksi | Default mengikuti host. `--target` memilih kombinasi yang didukung. Pisahkan CPU dan fitur, OS, ABI, format objek dan executable, model data, endianness, lingkungan libc, versi minimum OS atau API serta sysroot bila berpengaruh. Kombinasi ilegal ditolak sebelum emisi. |
| Inti bersama | Satu frontend dan IR semantik. Teruskan fakta target saat dibutuhkan oleh layout, tipe, FFI, nilai konstan dan kemampuan platform. Resolusi implementasi dilakukan saat build. Setiap operasi mempunyai tepat satu implementasi sah. Ambiguitas atau ketiadaan implementasi wajib menghasilkan diagnosis. |
| Spesialisasi | Gunakan operasi umum untuk filesystem, alokasi, proses, stream dan waktu. Bagikan POSIX bila semantik sama. Isolasi syscall Linux, Win32 dan API Darwin yang didukung. Pisahkan lowering CPU, ABI, relokasi dan format. Buat modul hanya saat dipakai. Hindari percabangan OS di parser dan dispatch runtime yang tidak diperlukan. |
| Path dan data | Pertahankan identitas path native, nama non-UTF-8 Unix dan representasi Windows yang dapat dipulihkan. Konversi di batas API. Jangan mengasumsikan case sensitivity, memaksa lowercase, atau mengubah byte data. Normalisasi newline hanya sesuai aturan source dengan lokasi diagnostik yang benar. Gunakan identitas modul logis lintas perangkat. |
| Kemampuan OS | Nyatakan perbedaan permission, symlink, mode pembukaan, penggantian file, locking dan handle melalui kontrak operasi. Jangan diam-diam meniru jaminan yang tidak tersedia. Untuk fitur spesifik gunakan API platform eksplisit. Bedakan keterbatasan target statis dari kegagalan runtime. |
| SDK | Resolusi deterministik dari pilihan eksplisit atau toolchain kompatibel yang terpasang. Pilihan eksplisit salah harus gagal. Jangan mengambil header dan library host untuk target lain. Sebutkan komponen yang kurang dan tindakan perbaikan. Tidak ada unduhan tersembunyi. |
| Klaim dukungan | Bedakan kemampuan membangun compiler host, menghasilkan objek, menautkan binary, menjalankan di perangkat target dan mendistribusikan aplikasi. Catat hanya kombinasi yang dibuktikan. Build lintas OS tidak mewajibkan VM, WSL atau emulator. Eksekusi dilakukan di perangkat atau runner native yang sesuai. |

### Toolchain

C11 adalah sasaran portabel untuk snapshot yang dihasilkan dan backend C transisi. Isolasi ekstensi compiler yang diperlukan serta periksa dukungannya. Gunakan integer lebar tetap, layout target eksplisit dan operasi checked yang tidak bergantung pada signed overflow C. Jangan menyamakan ukuran `long` Windows dan Linux. Compiler C dapat berupa GCC atau Clang yang sesuai. Windows x64 memakai LLVM-MinGW UCRT tanpa MSVC. Zig, VM dan LLVM sebagai library permanen tidak diwajibkan.

Linux memakai sysroot yang cocok jika target membutuhkannya. Windows memakai PE/COFF dan ABI Windows x64. Linux x64 memakai ELF dan SysV. Linux ARM64 mengikuti ABI target ARM64. macOS ARM64 memakai Mach-O dan Apple SDK yang sesuai. Android ARM64 memakai Clang NDK, ABI dan API level eksplisit. Pembuatan APK, signing, distribusi Apple dan target seluler lain mengikuti kebutuhan masing-masing. Dukungan Android adalah arah lanjutan setelah urutan desktop dan Linux yang telah disepakati.

## 06 — Arsitektur eksekusi

**Keputusan D dibekukan pada 22 Desember 2026.** Laras mengutamakan eksekusi native tanpa VM wajib. Kompilasi inkremental, eksekusi dalam memori, dan persistensi selektif berbatas menjadi dasar alur pengembangan.

> Compile only what changed. Execute only what is needed. Persist only what is useful.

1. **Kompilasi.** Gunakan IR semantik inkremental untuk menentukan unit yang terdampak. Gunakan kembali kode native yang masih valid. Perubahan dependensi, target, opsi build, atau toolchain dapat membatalkan hasil meskipun teks sumber unit tidak berubah.
2. **Eksekusi.** Kerjakan tahap yang diperlukan oleh perintah pengguna. Pertahankan perilaku program, termasuk urutan efek samping dan pemeriksaan keselamatan yang diwajibkan.
3. **Penyimpanan.** Pisahkan hasil distribusi yang diminta pengguna dari cache internal dan artefak sementara. Batasi ukuran cache dan bersihkan artefak usang sesuai keputusan 4.7 dan 4.59.

| Perintah | Perilaku |
|---|---|
| `laras run` | Jalankan kode native tanpa meninggalkan executable permanen di direktori proyek. |
| `laras dev` | Pertahankan keadaan compiler selama sesi, kompilasi perubahan dan unit terdampak, lalu jalankan ulang setelah build berhasil. |
| `laras build` | Hasilkan executable yang dapat disimpan dan dijalankan kembali. |
| `laras build --release` | Hasilkan executable teroptimasi dengan semantik dan jaminan keselamatan yang sama. |
| `laras check` | Jalankan analisis dan verifikasi tanpa menghasilkan kode mesin. |

Eksekusi dalam memori merupakan sasaran implementasi. Tahap awal boleh memakai executable sementara yang dibersihkan setelah digunakan. Pemuatan kode, relokasi, proteksi memori, dan isolasi proses harus mengikuti aturan platform. Program yang dijalankan tetap terisolasi dari proses compiler.

### Minimalisasi write amplification • 24 Desember 2026

**RAM lebih dahulu.** Hilangkan pekerjaan, gunakan kembali hasil valid dalam sesi, hitung ulang bagian murah, lalu pertimbangkan persistensi terbatas berdasarkan penghematan terukur setelah biaya I/O, validasi dan pembersihan. Sesi editor atau `dev` dapat mempertahankan hasil. CLI sekali jalan boleh memulai dingin. Tidak ada daemon wajib.

| Data | Kebijakan default |
|---|---|
| Token, AST, graf semantik dan borrow, IR, keadaan verifikasi | RAM sesuai kebutuhan. Pertahankan bukti beserta asumsi dalam sesi. Jangan membuat salinan disk rutin. |
| C hasil generasi dan objek | Alirkan langsung jika didukung. Gunakan scratch privat berumur pendek bila toolchain memerlukan berkas. Snapshot bootstrap resmi dibuat hanya pada regenerasi eksplisit. |
| `laras.toml` dan dependency lock | Portabel, dapat dilacak Git. Lock berisi identitas dan integritas dependensi yang disetujui. Edit lokal tidak menulis ulang lock. Pin versi toolchain deklaratif boleh di manifest. |
| Fingerprint build | Lokal dan dapat dihitung ulang. Identitas compiler aktual, SDK, linker dan path lokal hanya memengaruhi tahap yang menggunakannya. Persetujuan trust tersendiri, tidak dibatalkan atau diberikan oleh cache. |
| Keluaran | `check` tanpa artefak proyek. `run` tanpa executable permanen di proyek. `build` menulis hanya keluaran yang diperlukan dan berubah. Debug, profil dan log persisten atas permintaan. Hindari duplikasi executable dalam cache. |

**Invalidasi per tahap.** Parsing mengikuti sumber dan grammar. Analisis mengikuti semantik, antarmuka dependensi serta fakta target yang dibaca. Bukti juga mengikuti properti, aturan, versi pemeriksa dan asumsi. Emisi mengikuti IR, implementasi yang di-inline, layout, CPU, ABI, fitur, backend dan opsi. Link mengikuti objek, library, linker dan SDK yang dipakai. Jangan berbagi hasil lintas target jika kesetaraan input tahap belum diketahui. Data cache rusak atau tidak kompatibel dihitung ulang. Cache tidak pernah menjadi bukti integritas.

Perubahan komentar dapat memperbarui posisi diagnostik tanpa emisi ulang bila hasil observabel termasuk debug info tetap sama. Perubahan implementasi privat menginvalidasi pemakai yang menyerap isinya. Gunakan granularitas paling sederhana yang memberi manfaat. Saat ragu, perluas invalidasi secukupnya.

**Target I/O.** Untuk build identik dengan keluaran valid, targetkan nol byte tulisan artefak Laras, termasuk temporary, log, indeks dan metadata cache eksplisit. Periksa sebelum membuat berkas sementara. Jangan mengorbankan integritas demi angka nol. Tulis perubahan secara atomik sesuai jaminan OS, pertahankan hasil baik sebelumnya saat gagal, dan jangan jalankan hasil usang. Ukur byte yang diminta ditulis, jumlah operasi dan puncak ruang sementara secara terpisah dari ukuran akhir. Bedakan penulisan compiler, subprocess toolchain dan OS. Rasio byte ditulis terhadap byte edit hanya bermakna bila edit lebih dari nol. Angka ini tidak mengukur penulisan fisik SSD.

## 07 — Filosofi verifikasi

**Keputusan D dibekukan pada 22 Desember 2026.** Setiap milestone wajib menggunakan verifikasi formal untuk klaim internal yang ditetapkan dalam cakupannya. Periksa batas eksternal secara terarah. Hindari pengujian yang menduplikasi bukti valid.

> Never test what has already been proven. Never assume what has not been established.

Unit keputusan adalah satu klaim dengan domain, asumsi, dan lapisan implementasi yang jelas. Dua pemeriksaan menjadi redundan hanya bila semuanya sama. Bukti atas IR tidak otomatis mencakup emisi instruksi, linker, atau perilaku OS.

| Urutan | Mekanisme | Batas jaminan |
|---|---|---|
| 1 | Cegah keadaan ilegal melalui konstruksi. | Tunjukkan invariant dan semua jalur pembentukan nilai yang relevan. |
| 2 | Buktikan secara statis. | Periksa kewajiban pada seluruh jalur yang relevan. Pastikan prasyarat dapat dipenuhi. |
| 3 | Pertahankan pemeriksaan runtime bila memadai. | Pemeriksaan menegakkan kondisi saat dijalankan. Status bukti statis tetap Unknown bila belum terbukti. |
| 4 | Amati batas eksternal secara terarah. | Periksa hanya asumsi yang memerlukan lingkungan nyata atau perilaku yang belum dicakup model. |

**Aturan penerimaan.** Klaim yang ditetapkan wajib terbukti secara statis hanya lulus dengan bukti valid. Guard tidak menggantikan kewajiban itu. Untuk klaim keselamatan yang mengizinkan guard, buktikan bahwa setiap jalur terkait mencapai pemeriksaan yang memadai sebelum operasi berisiko. Jika jaminan wajib tidak dapat ditegakkan, tolak kode aman yang bersangkutan. Terapkan empat status dan batas komputasi pada bagian Native formal verification.

- Tidak ada kewajiban menulis `assert` manual, memasang framework pengujian untuk program sederhana, atau mencapai persentase coverage tertentu.
- Unit test, integration test, property testing, smoke testing dan fault injection dipilih hanya bila menjawab klaim tersisa. Bukti pemulihan atas model disk penuh, misalnya, tetap bergantung pada kesesuaian model dengan filesystem target.
- Gunakan kembali bukti selama dependensi dan asumsi tetap valid. Buka hanya klaim yang terkena perubahan, contoh kegagalan nyata, atau cacat bukti konkret.

## 08 — Konvensi penamaan

**Keputusan D dibekukan pada 22 Desember 2026.** Gunakan satu konvensi kanonis di seluruh proyek Laras.

| Komponen | Konvensi | Contoh |
|---|---|---|
| Variabel | snake_case | `user_name` |
| Fungsi | snake_case | `find_user` |
| Method | snake_case | `is_empty` |
| Parameter | snake_case | `max_size` |
| Struct | PascalCase | `UserProfile` |
| Enum | PascalCase | `ConnectionState` |
| Varian enum | PascalCase | `NotFound` |
| Trait | PascalCase | `Readable` |
| Parameter tipe generik | PascalCase | `T`, `Key`, `Value` |
| Konstanta | SCREAMING_SNAKE_CASE | `MAX_SIZE` |
| Modul | snake_case | `file_system` |
| Berkas sumber | snake_case | `user_profile.laras` |
| Boolean | Predikat dalam snake_case | `is_valid`, `has_access` |

Perlakukan akronim sebagai kata biasa, misalnya `HttpServer`. Hindari singkatan yang tidak umum, awalan `I` untuk trait, dan Hungarian notation. Nyatakan visibilitas dengan keyword. Integrasikan pemeriksaan penamaan ke compiler. Bedakan aturan bentuk yang dapat diperiksa otomatis dari penilaian makna nama.

## 09 — Spesifikasi semantik

**Keputusan D dibekukan pada 22 Desember 2026.** Satu spesifikasi kanonis berversi menetapkan perilaku bahasa. Compiler dan verifier mengikuti aturan yang sama.

> Specify once. Implement consistently.

Untuk setiap perilaku yang sedang dibangun, nyatakan domain masukan, hasil yang sah, kondisi penolakan atau trap, serta contoh valid dan ilegal. Tetapkan aturan deterministik dan formalkan bagian kritis yang memerlukan ketepatan matematis. Gunakan aturan yang sudah ada bila memadai.

Jika implementasi berbeda dari aturan yang jelas, perbaiki implementasi. Jika aturan ambigu atau bertentangan dengan maksud yang disepakati, selesaikan hanya aturan terkait, catat revisinya, lalu perbarui bukti terdampak. Perilaku compiler saat ini tidak otomatis menjadi standar.

## 10 — Batas kepercayaan

**Keputusan D dibekukan pada 22 Desember 2026.** Minimalkan komponen yang harus dipercaya agar setiap klaim berlaku.

> Minimize trust. Make assumptions explicit.

Gunakan aturan inferensi sederhana dan deterministik. Pisahkan pencarian bukti dari pemeriksaannya hanya bila mengurangi bagian yang perlu dipercaya. Bila pemisahan diperlukan, pertahankan pemeriksa sekecil mungkin. Gunakan analisis yang ada jika memadai.

Nyatakan batas jaminan serta asumsi terhadap frontend, verifier, backend, seed bootstrap, toolchain eksternal, OS dan hardware sejauh relevan. Bukti atas IR bergantung pada kesesuaian IR dengan sumber dan hasil emisi. Kesamaan binary antargenerasi menunjukkan stabilitas build pada input tersebut. Kebenaran semantik memerlukan bukti tersendiri.

Berhenti pada batas kepercayaan yang dinyatakan. Jangan mewajibkan verifikasi rekursif atas verifier. Cacat konkret atau perubahan asumsi membuka kembali hanya klaim yang bergantung padanya.

## 11 — Model memori

**Keputusan D dibekukan pada 22 Desember 2026.** Ownership statis, borrowing yang dapat diinferensikan, dan sharing eksplisit.

> Memory safety with minimal programmer intervention.

- Setiap resource yang dimiliki memiliki satu owner utama. Pindah kepemilikan mengakhiri hak akses owner sebelumnya. Untuk shared ownership, abstraksi bersama mengelola resource dan setiap pemegang memiliki handle sendiri.
- Inferensikan pinjaman dan lifetime hanya bila dapat ditentukan secara unik. Minta hubungan eksplisit bila ambigu. Untuk wilayah memori yang tumpang tindih, izinkan banyak pembaca atau satu penulis eksklusif.
- Lepaskan resource secara deterministik sesuai scope dan aturan kepemilikan. Reference counting dan arena bersifat opsional. Gunakan weak references untuk memutus siklus kepemilikan kuat.
- Izinkan transfer antar-thread hanya bila memenuhi aturan keselamatan. Gunakan sequential consistency sebagai default operasi atomik. Isolasi raw pointer dan operasi berbahaya dalam batas `unsafe` eksplisit.

## 12 — Biaya kompilasi

**Keputusan D dibekukan pada 22 Desember 2026.** Proses pekerjaan secara inkremental sesuai kebutuhan dengan anggaran eksplisit.

> Computation must justify its cost.

Urutan keputusan adalah menghilangkan pekerjaan yang tidak perlu, memakai kembali hasil valid, memproses perubahan beserta dampaknya, menetapkan batas biaya, lalu mengoptimalkan pekerjaan tersisa.

Gunakan kembali bukti valid sesuai kebijakan RAM dan persistensi bagian 06. Saat anggaran analisis habis, kembalikan `Unknown` dan hentikan pencarian. Pertahankan guard yang memadai sesuai bagian 07. Jika bukti statis wajib belum tersedia, tolak bagian terkait dengan diagnostik konkret. Lewati optimasi yang terlalu mahal. Saat cache penuh, keluarkan hanya artefak yang dapat dibangun ulang. Dilarang menaikkan anggaran diam-diam, mengulang tanpa batas, atau melemahkan jaminan keselamatan.

### Sasaran eksperimen awal

Gunakan proyek kecil pada laptop kelas Intel Core i5-3320M sebagai acuan. Angka ini perlu divalidasi melalui pengukuran dan tidak menjadi jaminan performa atau syarat kelulusan rilis.

| Metrik | Sasaran |
|---|---|
| Overhead tooling saat menjalankan ulang tanpa perubahan, di luar waktu program | <20 ms |
| Umpan balik semantik lokal | <50 ms |
| Edit hingga mulai berjalan secara inkremental | <200 ms |
| Cold build program sederhana | <1 detik |
| Peak RAM compiler untuk program sederhana | <128 MiB |
| Batas cache default per proyek | ≤256 MiB |

## 13 — Evolusi bahasa

**Keputusan D dibekukan pada 22 Desember 2026.** Semantik stabil, perubahan terkendali, dan migrasi otomatis untuk perubahan yang aman.

> Evolve without unnecessary disruption.

Gunakan semantic versioning. Sebelum v1.0, perubahan eksperimental yang memutus kompatibilitas harus disertai dokumentasi migrasi. Setelah v1.0, batasi perubahan yang memutus kompatibilitas pada rilis major. Tandai fitur stabil sebagai deprecated sebelum menghapusnya.

Versi bahasa dapat dikunci melalui manifest bila diperlukan. Hindari pemeliharaan banyak dialek secara permanen. Otomatiskan migrasi hanya jika transformasi aman dan dapat ditentukan secara unik. Jelaskan kasus yang memerlukan keputusan manusia. Setiap fitur baru harus memberikan manfaat konkret tanpa menduplikasi mekanisme yang tersedia.

## 14 — Keamanan dependensi

**Keputusan D dibekukan pada 22 Desember 2026.** Kapabilitas eksplisit, integritas terverifikasi, dan hak akses minimum secara default.

> Trust explicitly. Grant minimally. Verify automatically.

- Kunci dependensi berdasarkan versi dan identitas konten. Verifikasi integritas secara otomatis. Dukung build offline setelah semua input tersedia.
- Jangan menjalankan install script secara default atau memperbarui dependensi diam-diam. Hitung kebutuhan kapabilitas langsung dan transitif. Minta persetujuan eksplisit sebelum memperluas izin.
- Tegakkan pembatasan melalui compiler, runtime, atau isolasi OS sesuai batas yang dijanjikan. Deklarasi manifest saja tidak membatasi proses. Nyatakan batas kepercayaan FFI dan dependensi native. Jangan menjanjikan isolasi yang tidak dapat ditegakkan.

## Arsitektur compiler dan verifikasi

**Keputusan D dibekukan pada 22 Desember 2026.** Ketiga keputusan arsitektur ini melengkapi 47 keputusan desain awal. Implementasi dapat berlangsung bertahap.

> One language, one semantic model, one toolchain.

Programmer menggunakan Laras untuk menulis program dan kontrak. Compiler, verifier, dan tooling resmi memakai aturan semantik yang sama. CLI `laras` menyatukan alur kerja. Compiler C eksternal dibatasi pada bootstrap dan backend C portabel bila dipilih. Alur native mandiri tidak memerlukan compiler C setiap kali build.

### Self-hosting

Compiler utama, pustaka standar, dan tooling resmi ditargetkan ditulis dalam Laras. Driver Rust adalah jalur historis selama transisi. Jalur mandiri berawal dari snapshot C. Compiler hasilnya kemudian mengompilasi kembali sumbernya sendiri.

Self-hosting tercapai ketika compiler Laras dapat membangun penerusnya dari sumber Laras dan penerus itu dapat mengulangi proses tersebut tanpa compiler Rust. Kemandirian bootstrap dari sumber merupakan syarat terpisah.

### Generated C bootstrap

Sumber Laras menjadi satu-satunya implementasi compiler yang dipelihara secara manual. Compiler yang sudah berfungsi menghasilkan snapshot C dari sumber compiler Laras. Perbaikan dilakukan di sumber Laras, lalu snapshot dihasilkan ulang untuk revisi yang sesuai.

| Tahap | Masukan dan proses | Hasil |
|---|---|---|
| 0 | Compiler C seperti GCC atau Clang mengompilasi snapshot C | Compiler awal Laras |
| 1 | Compiler awal mengompilasi sumber compiler Laras | Compiler native Laras |
| 2 | Compiler native mengompilasi ulang sumber yang sama | Compiler penerus yang dapat digunakan untuk build berikutnya |

Jalur ini harus dapat dijalankan tanpa Rust dan Cargo sebelum keduanya dilepas dari proses bootstrap. Pengembangan rutin menggunakan compiler Laras yang tersedia. Pengguna tidak perlu menghasilkan ulang snapshot atau mengompilasi C setiap kali menjalankan program.

### Regenerasi mandiri dan agnostik terhadap host • 24 Desember 2026

Membangun dari snapshot dan menghasilkan kembali snapshot adalah dua kemampuan berbeda. Keduanya wajib mandiri dari Rust, Cargo, binary Laras pra-instal dan layanan jaringan setelah sumber, snapshot awal dan toolchain C tersedia. Snapshot merupakan akar bootstrap yang dinyatakan. Regenerasi memakai compiler Laras yang dibangun lokal. Sumber compiler dan generator dipelihara dalam Laras. C hasil generasi tidak diedit manual.

1. Compiler C host membangun seed dari snapshot yang sudah tersedia. Seed membangun compiler Laras dari sumber. Compiler ini harus bisa menghasilkan snapshot penerus dengan emitter yang ditulis dalam Laras.
2. Gunakan satu resep regenerasi lintas host. Input kanonis meliputi revisi sumber yang dinyatakan, byte input terkontrol, nama logis, profil bootstrap, versi format, opsi semantik dan sumber adaptor yang dibutuhkan. Jangan memasukkan hash commit yang memuat snapshot itu sendiri, timestamp, host aktual, path absolut, urutan filesystem atau versi GCC lokal ke payload kanonis. Simpan provenance mesin dalam laporan lokal bila dibutuhkan.
3. Snapshot C portabel yang sama harus dapat dipakai di setiap host yang dinyatakan didukung. Pisahkan bagian khusus host melalui seleksi build yang eksplisit dan adaptor tipis dengan sumber yang dipin. Pemilihan adaptor tidak mengubah byte snapshot kanonis. Larang Linux syscall, ABI, ELF atau asumsi ukuran pointer host sebagai default tersembunyi dalam generator. Data target eksplisit untuk backend tetap sah.
4. Dengan input dan versi generator identik, regenerasi ulang harus menghasilkan byte C dan metadata kanonis yang identik. Bangun ulang dari snapshot baru tanpa seed lama untuk memastikan tidak ada siklus dependensi tersembunyi. Bandingkan antarhost pada input yang sama. PE, ELF dan Mach-O tidak wajib identik satu sama lain. Determinisme tidak membuktikan kebenaran seluruh compiler.
5. Regenerasi adalah operasi maintainer eksplisit, bukan efek samping build harian. Saat port baru dimulai, izinkan satu kali produksi seed portabel oleh host yang sudah didukung. Setelah itu, perangkat baru harus dapat membangun dan meregenerasi sendiri secara offline. Tidak diperlukan WSL, VM, MSVC, Zig atau mesin lain dalam penggunaan rutin pada host yang telah didukung.

### Native formal verification

Laras menyediakan verifikasi formal terbatas sebagai bagian dari analisis semantik. Kontrak ditulis dalam Laras dan diperiksa terhadap semua jalur yang relevan. Lean, Z3, dan bahasa spesifikasi terpisah tidak menjadi dependensi wajib. Pembuktian umum setara theorem prover penuh berada di luar cakupan keputusan ini.

| Properti | Mekanisme yang sesuai |
|---|---|
| Rentang nilai dan overflow | Analisis interval sesuai semantik aritmetika Laras |
| Hubungan nilai dan percabangan | Analisis kendala dan alur kontrol |
| Ownership dan lifetime | Graf dependensi, kendala akses, dan analisis region |
| Keberadaan nilai dan status resource | Pelacakan tipe per jalur dan transisi keadaan |
| Terminasi pada kasus terbatas | Fungsi peringkat yang terbukti menurun dan berbatas bawah |

| Hasil | Tindakan compiler |
|---|---|
| `Proven` | Boleh hilangkan pemeriksaan yang terbukti redundan selama asumsi tetap berlaku. |
| `Disproven` | Tolak kompilasi dan tunjukkan pelanggaran yang terbukti. |
| `Unknown` | Jika bukti belum cukup, pertahankan pemeriksaan runtime yang memadai. Jika jaminan wajib tidak dapat ditegakkan, tolak kode aman tersebut. |
| `Uncheckable` | Properti berada di luar kemampuan pemeriksa. Minta desain lain, bukti tambahan yang dapat diperiksa, atau isolasi tanggung jawab melalui batas unsafe eksplisit. Unsafe tidak membuktikan properti. |

Batasi biaya analisis lokal. Kehabisan anggaran menghasilkan `Unknown`. Periksa hanya kewajiban yang relevan bagi kontrak dan jaminan bahasa. Gunakan kembali bukti selama sumber yang relevan, dependensi, aturan semantik, dan asumsinya tetap valid.

## Ekosistem dan nilai bisnis

**Minimal language, capable standard library, modular official ecosystem.**

| Lapisan | Tanggung jawab |
|---|---|
| Inti bahasa | Mekanisme fundamental yang membutuhkan dukungan semantik bahasa. |
| Pustaka standar | Kebutuhan universal yang dapat digunakan lintas domain. |
| Paket resmi | Kemampuan umum untuk membangun produk, dipasang sesuai kebutuhan. |
| Ekosistem pihak ketiga | Integrasi dan kebutuhan khusus domain. |

Urutan kemampuan produk berikut terpisah dari hierarki filosofi. Daftar ini tidak mewajibkan setiap fitur tersedia sebelum rilis pertama.

| Prioritas | Kemampuan |
|---|---|
| P0 | Struct, enum, generics, validasi, array, slice, list, map, set, Result, Option, Unicode, interpolasi dan pemformatan string, JSON, encoding dan decoding, filesystem, environment, stream, C ABI, integrasi library eksternal, build, package manager, LSP, formatter. |
| P1 | TCP, HTTP client dan server, TLS, driver SQL, transaksi, async, task, cancellation, timeout, integrasi pustaka kriptografi tepercaya, logging, metrics, tracing, decimal, tanggal dan waktu, zona waktu, UUID, cross-compilation, single binary bila memungkinkan, CLI, konfigurasi dan parsing argumen. |
| P2 | GUI, ORM, web framework, dan dukungan sistem terdistribusi. |

ORM, web framework, dependency injection, GUI, autentikasi, SDK cloud, mesin database, dan framework machine learning dapat dibangun sebagai library di luar inti bahasa.

Tiga tolok ukur kegunaan awal adalah CLI dan developer tooling seperti TERSE, backend dan web service seperti KEXPO atau PPLK, serta systems software seperti PACE.

## Arah produk yang dibekukan • 25 Desember 2026

Laras adalah bahasa general purpose untuk eksplorasi interaktif, aplikasi bisnis, pemrograman sistem dan komputasi ilmiah. Pengguna dapat memulai dari satu ekspresi dan mengembangkan logika yang sama menjadi pustaka atau aplikasi native. Pengguna yang hanya membuat CLI kecil tidak perlu membawa GUI, jaringan, database atau scheduler.

**Yang tetap** mencakup perilaku bersama, batas tanggung jawab, arah kemampuan, Zed sebagai editor referensi pertama dan satu Playground terakhir. **Yang dapat berubah** mencakup ejaan baru, API, shortcut, representasi internal, paket penyedia dan angka performa. Daftar kemampuan di bawah merupakan arah pengembangan bertahap. Laras_Roadmap.md menetapkan hasil minimum setiap tahap. Nomor tahap 00–16 terpisah dari domain keputusan 01–14.

### Satu sumber aturan

```mermaid
flowchart TD
    A[File dan proyek] --> D[Frontend Laras]
    B[Unit REPL] --> D
    C[Dokumen editor] --> D
    D --> E[Model semantik bertipe]
    E --> F[Kontrak dan diagnostik]
    E --> G[Eksekusi interaktif]
    E --> H[Code generation]
    E --> I[Informasi untuk LSP]
```

Semua jalur memakai resolusi nama, tipe, ownership, urutan evaluasi, overflow, short-circuit, trap dan kewajiban bukti yang sama. Editor dapat menganalisis input parsial dengan hasil sementara yang ditandai. Eksekusi dan bukti memerlukan unit yang sah. Jangan mengeksekusi program untuk menghasilkan hover. Tree-sitter menangani struktur editor. Keputusan semantik tetap milik frontend Laras.

Contoh pembeda yang wajib dipertahankan adalah `0 == 1 and 1 / 0 == 0`. Operand kanan harus sah secara statis, tetapi tidak dieksekusi. Kondisi `1 == 2` tidak dapat dibuktikan benar. Premis yang tidak konsisten harus dilaporkan, tanpa memberi kesan bahwa fungsi telah diverifikasi. Gunakan status bagian 07 dan 12. Bukti statis wajib yang belum tersedia menghentikan operasi terkait.

### Bahasa dan representasi data

| Bidang | Arah yang dipertahankan |
|---|---|
| Ekspresi | Deklarasi ringkas, tipe publik eksplisit, destructuring, discard, scope, konstanta, alias dan tipe berbeda. Gunakan if/else dan match sebagai penghasil nilai tanpa ternary tambahan. |
| Fungsi | Parameter bernama dan default, function reference, lambda dengan capture eksplisit, tuple untuk hasil majemuk, method dan extension, komposisi, rekursi, fungsi murni serta evaluasi saat kompilasi bila dapat dibatasi. |
| Model data | Struct dan record bernilai, enum berpayload, Option, Result, generics, trait, static dispatch dan pola lengkap dengan guard, range, literal serta pola bertingkat. Deteksi cabang yang tidak terjangkau. |
| Kesalahan | Bedakan ketiadaan nilai, kegagalan yang dapat dipulihkan dan trap. Beri konteks, lokasi dan sebab. Pertahankan propagasi eksplisit, agregasi bila diperlukan dan jalur alokasi yang dapat gagal. |
| Tipe | Integer signed dan unsigned dengan lebar eksplisit termasuk kebutuhan 128 bit, ukuran platform, float, bool, Unicode scalar, string, unit dan never. Pisahkan pointer bertipe dan alamat mentah. |
| Nilai domain | Distinct ID, NonZero, rentang, probabilitas, persentase, satuan ukur dan refinement. Validasi konstruksi saat fakta statis belum cukup. Modelkan transisi seperti pesanan diajukan → dibayar → dikirim dengan keadaan sah. |
| Numerik | Decimal, presisi arbitrer, rasional, kompleks dan fixed point melalui pustaka sesuai kebutuhan. Money membawa mata uang, presisi dan aturan pembulatan. Konversi mata uang memerlukan kurs eksplisit. |
| Teks | UTF-8, slice, builder, interpolasi, raw dan multiline string, format, Unicode, grapheme, normalisasi dan locale. Bedakan byte, scalar dan karakter yang terlihat. |
| Metaprogramming | Fungsi bertipe, refleksi statis dan derivasi equality, hashing, serializer, validasi atau skema hanya atas permintaan. Batasi langkah dan efek. Hindari macro teks, akses jaringan tersembunyi dan regenerasi identik. |

### Pustaka dan alokasi

| Lapisan | Isi dan batas |
|---|---|
| `core` | Tipe, numerik, karakter, teks pinjaman, array, slice, tuple, range, iterator, Option, Result, perbandingan, hash, konversi, formatting ke buffer, memori, kontrak, atomik dan intrinsic sesuai target. Dapat dipakai tanpa OS, heap wajib atau runtime async. |
| `alloc` | Pemilik buffer dan string, List, Set, Map, kebijakan PACE native, strategi internal arena, pool, region, kapasitas tetap dan sharing eksplisit. Pelepasan deterministik, tanpa GC wajib. Optimasi stack, inline storage, zero-copy dan penghilangan salinan harus menjaga ownership. |
| `std` | Path dan filesystem native, stream dan buffer, environment, proses, terminal, sinyal, IPC, waktu, sinkronisasi dan jaringan. Tambahkan locking, atomic replace, temporary, mmap dan watcher sesuai dukungan host. Pisahkan kemampuan OS yang tidak setara. |
| Paket | Fitur domain dan integrasi vendor dapat berkembang terpisah. Sebutan `ext` mengelompokkan pustaka opsional tanpa mewajibkan namespace, registry atau repositori baru. |

**Koleksi.** Literal berukuran pasti seperti `[1, 2, 3]` menjadi array tetap tanpa konteks dinamis. Slice meminjam data. List dapat tumbuh, Set menjaga keunikan dan Map menghubungkan key ke value. Nyatakan tipe dinamis melalui konstruksi atau konteks tipe eksplisit. Operasi kemudian tidak mengubah tipe secara retroaktif. Lookup yang mungkin gagal menemukan key menghasilkan Option. Tetapkan kontrak equality, hash, urutan iterasi, invalidasi pinjaman dan kegagalan pertumbuhan sebelum menstabilkan API.

Gunakan iterator bersama untuk map, filter, flat_map, take, skip, fold, reduce, sum, product, find, contains, all, any, zip, chain, chunks dan windows. Buat materialisasi terlihat melalui collect atau konversi. Sort, group_by, partition, dedup, agregasi, union, intersection dan difference menyatakan kebutuhan penyimpanan. Gabungkan traversal hanya bila urutan efek dan trap tetap sama. Pertimbangkan spread dan elemen bersyarat bila tidak menduplikasi bentuk yang ada.

Koleksi khusus mencakup kapasitas kecil atau tetap, deque, stack, queue, priority queue, heap, bitset, ordered collection, sparse set, ring buffer, cache LRU, graph, tree dan trie. Pilih representasi paling ringan berdasarkan ukuran, akses, pertumbuhan dan biaya nyata. Matrix, tensor dan table masuk paket domain.

### REPL sebagai cara menggunakan Laras

- `laras repl` membuka sesi. Tanpa argumen, CLI boleh mengarahkan terminal interaktif ke sesi yang sama. Mode otomatis tidak boleh menggantung pipeline. Gunakan konfigurasi proyek, import, lock, kapabilitas dan target host yang sama dengan CLI.
- Ekspresi mencetak satu hasil. Deklarasi, assignment, fungsi, struct, enum, generics dan import bertahan dalam sesi sesuai dukungan bahasa. Gunakan parser bersama untuk unit lengkap, parsial dan salah. Dukung blok multiline, paste, indentasi, completion, dokumentasi, history dalam RAM, pencarian, warna opsional dan pencocokan delimiter.
- TTY memakai prompt utama dan lanjutan. Pipe mengeluarkan hasil bersih ke stdout dan diagnostik ke stderr. Terima UTF-8, LF dan CRLF. Flush setiap hasil. Ctrl+C membatalkan input tertunda tanpa mengonsumsi baris berikutnya. EOF memproses unit lengkap terakhir sekali dan menolak unit parsial. Pipe yang pernah gagal keluar nonnol sesudah memproses unit berikutnya.
- Evaluasi hanya unit baru. Pulihkan binding sah setelah kesalahan yang dapat dipulihkan. Jangan ulang efek, menjanjikan rollback I/O atau menyimpan history permanen secara default. Lepaskan scratch tanpa merusak nilai hidup. Tidak ada executable, cache atau file proyek per unit. Kode pengguna berjalan dengan izin proses.
- Pertahankan `:help`, `:reset`, `:quit`. Perluas bertahap ke daftar binding dan modul, history, load, save, ekspor sesi menjadi source, undo state lokal, reload kompatibel, snapshot, workspace terisolasi dan notebook opsional. Penyimpanan atau eksekusi startup memerlukan tindakan eksplisit.
- Sediakan inspeksi sesuai permintaan untuk tipe, nilai, ukuran, alignment, layout, angka biner dan hex, dokumentasi, sumber, scope, dependensi, kemampuan tipe, IR, assembly, register, stack, alokasi, borrow, lifetime dan call graph. Bedakan fakta statis, hasil runtime, estimasi dan hal yang belum diketahui.
- Eksplorasi kontrak, invariant, counterexample, asal nilai, bounds dan alasan optimasi memakai analisis compiler. Kalkulator satuan, tanggal, regex, JSON, statistik, matriks dan pengukuran waktu menggunakan pustaka terkait. Jangan membuat dialek kalkulator sendiri.

### LSP dan Zed

`laras-lsp` menggunakan Laras dan frontend compiler. Analisis dokumen berdasarkan versi buffer termasuk perubahan yang belum disimpan. Batalkan permintaan usang, gunakan ulang hasil valid, batasi RAM dan berhenti saat sesi berakhir. Jangan menulis cache per keystroke, mengeksekusi build untuk completion atau mewajibkan daemon permanen.

| Jalur | Kemampuan |
|---|---|
| Navigasi | Completion, hover, definition, references, rename, signature help, simbol file dan workspace, call hierarchy, folding, selection range, semantic tokens dan inlay hints. |
| Perbaikan | Diagnostik berlokasi, tipe aktual dan harapan, code actions, import, formatter kanonis, refactoring aman dan keluaran terstruktur. |
| Inspeksi | Layout, ownership, biaya import, salinan dan alokasi, kode tidak terjangkau, hasil compile-time, assembly, verifikasi dan profiling sesuai permintaan. |
| Zed | Editor referensi pertama. Asosiasi .laras, grammar Tree-sitter, highlight, bracket, indent, outline, injection bila perlu, snippet, task build/run, formatting dan koneksi ke server. Kirim baris, selection atau blok ke satu REPL aktif hanya atas aksi pengguna. |
| Integrasi lanjut | Debugger melalui protokol atau alat platform yang sesuai, evaluasi inline dan shortcut yang dapat dipetakan ulang. Shift+Enter, Ctrl+Enter, Ctrl+Shift+Enter, F5 dan Ctrl+Shift+B adalah kandidat yang harus cocok dengan keymap dan kemampuan editor. |

Pertahankan `laras` sebagai rumah compiler, pustaka, CLI, REPL dan LSP. Pisahkan adaptor editor atau grammar ketika jalur distribusinya menuntut. Nama yang disiapkan ialah `tree-sitter-laras`, `laras-zed`, `laras-playground`, `laras-packages` dan `laras-site`. Jangan membuat repositori kosong. Jika editor menuntut toolchain asing, isolasi pada adaptor sehingga bootstrap, penggunaan CLI dan LSP tidak bergantung padanya.

### Ekosistem general purpose

| Area | Ruang pengembangan |
|---|---|
| Data dan waktu | Parsing, regex, UTF-16 di batas API, Base64, hex, URL, JSON, CSV, TOML, XML dan format biner. YAML, MessagePack, CBOR, Protobuf dan Parquet sesuai kebutuhan. Pisahkan tanggal kalender, waktu lokal, instan, zona, offset, periode, durasi dan jam monotonik. |
| Aplikasi bisnis | Pelanggan, stok, pembayaran, diskon, pajak, kurs dan ledger. Typed query, projection, join, grouping, pagination dan streaming. Nyatakan perbedaan null, urutan dan transaksi SQL. SQLite, PostgreSQL dan MySQL melalui driver, parameter, pool, migrasi, transaksi dan operasi batch. |
| Layanan | DNS, socket, TCP, UDP, HTTP client/server, URL, WebSocket, SSE, multipart, proxy dan streaming. Gunakan implementasi TLS tepercaya. Nyatakan timeout, retry dan syarat idempotensi. |
| Operasional | Konfigurasi, secret, autentikasi, otorisasi berbasis peran, logging terstruktur, jejak transaksi, metrics, tracing, job, scheduler, queue, event, lokalisasi, email, template, PDF, spreadsheet, laporan, aturan bisnis dan workflow melalui paket. |
| Concurrency | Structured tasks, thread, async I/O, worker pool, cancellation, deadline, bounded parallelism, backpressure, channel bertipe, broadcast, actor, stream, select, atomik, mutex, semaphore dan barrier. Analisis race dan deadlock hanya dalam batas yang dinyatakan. |
| Pengiriman | CLI untuk lock, explain, inspect, install, publish dan doctor sesuai kebutuhan. Semver, workspace, vendoring, registry publik atau privat, Git, path, cache bersama, offline, deduplikasi dan integritas. Mulai dari paket lokal. |
| Sistem | ABI dan FFI C, library statis dan dinamis, kemampuan target eksplisit, freestanding, embedded, kontrol layout, SIMD, AoS/SoA. Kontrak tanpa alokasi, I/O, spill atau batas stack memerlukan bukti dalam domain target yang jelas. |
| Data ilmiah | Aljabar linear, broadcasting, statistik, probabilitas, sampling, integrasi numerik, optimasi, coordinate search, autodiff, dataframe, plotting, prediksi dan backend GPU opsional. |
| Aplikasi | CLI, TUI, otomasi, web, desktop, mobile, GUI, WASM, game, pendidikan, perangkat embedded, layanan terdistribusi, RPC, replikasi dan pemulihan kegagalan. Watch, hot reload yang kompatibel, debugger dan profiler tumbuh dari kebutuhan aktual. |

### Playground • proyek terakhir

Satu **Business Simulator** retail menghubungkan seluruh tahap. Mulai dari kalkulasi lokal, pertahankan model produk, pelanggan, supplier, cabang, karyawan, gudang, pesanan, pembayaran, pengiriman dan ledger yang sama saat menambah antarmuka. Gunakan data sintetis dan jalur lokal tanpa layanan berbayar. Modul `core` bisnis tetap milik aplikasi dan terpisah dari pustaka bahasa.

Setiap topik menghubungkan aturan bahasa, dokumentasi API, eksperimen REPL dan penerapan dalam proyek. Satu alur dapat memperlihatkan beberapa kemampuan sekaligus. Playground menunjukkan integrasi, keterbacaan dan biaya pemakaian nyata. Ia tidak menggantikan pembuktian formal, memicu audit ulang atau menjadi syarat rilis sebelum tahap 16.

## Tujuh uji konflik

Angka berikut adalah skenario hipotetis untuk menerapkan hierarki, bukan hasil pengukuran atau target performa.

| Konflik | Keputusan |
|---|---|
| 1. Safety menambah waktu kompilasi atau biaya runtime | Pertahankan safety. Pilih mekanisme dengan biaya keseluruhan terendah yang memenuhi jaminan. |
| 2. Tanpa GC, program dua kali lebih sulit ditulis | Pertahankan kebebasan dari GC wajib. Sederhanakan ownership dan sediakan abstraksi pengelolaan memori. |
| 3. Kompilasi 10× lebih cepat dengan executable 20% lebih lambat | Terima untuk pengembangan jika semantik tetap sama. Optimalkan build distribusi. |
| 4. Fitur kompleks menyederhanakan 80% kode aplikasi | Terima jika semantik tetap jelas, konsisten, dan biaya dapat diprediksi. |
| 5. Sintaks eksplisit membuat kode tiga kali lebih panjang | Hilangkan pengulangan fakta yang pasti. Pertahankan keputusan eksplisit. |
| 6. Interoperabilitas memerlukan pengecualian | Isolasi pengecualian pada batas FFI dan unsafe. Pertahankan jaminan kode aman. |
| 7. Lima tahun pembangunan menghemat satu tahun kerja | Tolak strategi itu jika penghematan tersebut satu-satunya manfaat. Berikan nilai nyata selama bahasa berkembang. |

**Ukuran keberhasilan utama Laras adalah waktu dari ide hingga implementasi yang benar, dapat dijalankan, dan berguna.**
