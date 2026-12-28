# Laras • Roadmap general purpose

## Jalur aktif B01–B12 • Integrasi produk

Kontrak ini melengkapi M1–M16 dan S00–S20. Status lama adalah riwayat. Setiap baris membutuhkan konsumen nyata, kasus negatif dan pemeriksaan dampak. Seluruh B masih terbuka hingga bukti masing-masing tersedia.

| Batch | Input utama | Hasil wajib dan pemeriksaan |
|---|---|---|
| B01 | Baseline | Frontend bersama, semantic model, typed IR, diagnostics, proof checker. Bandingkan simbol, tipe, span dan efek dari input identik. Tolak lowering IR cacat dan bukti palsu. |
| B02 | B01 | Struct, payload enum, exhaustive match, destructuring, multiple assignment, generics, trait default, constraints, Result, Option, propagation, iterators, closures, conditional compilation, ownership dan effects. Tambahkan named/default arguments, shorthand dan update struct, interpolation, multiline string, range/slice, alias dan nominal type, with, bounded constant evaluation, checked conversion, embed. Buktikan eksekusi dan penolakan relevan untuk setiap fitur. Tanpa comprehension. |
| B03 | B01–02 | Core num, bool, char, str, slice, array, option, result, iter, cmp, hash, fmt, mem, convert. PACE terhubung ke alokasi aktual. Periksa overflow, UTF-8, alignment, lease, reuse, rollback dan exhaustion. |
| B04 | B03 | List, Set, Map, Queue, owned string, io, fs, path, env, process, time, math, random, bytes, error, log, cli. Periksa collision, pertumbuhan, invalidasi, lazy filter/map dengan penghitung panggilan, early stop dan collect. |
| B05 | B01–04 | Backend native Linux dan Windows x64. Build tanpa compiler C, Rust atau Python pada PATH. Regenerasi G2 dan G3 identik, perubahan input mengubah perilaku, program salah ditolak. Pisahkan bootstrap pemulihan. |
| B06 | B02–05 | Migrasi seluruh source aktif, pisahkan compile_unit dan parse_block dengan state fase, hapus duplikasi setelah parity dan regenerasi. Pertahankan fixture historis yang dipin. |
| B07 | B01–06 | new, run, build, check, fmt, lint, fix, doc, repl, verify, bench, clean, doctor. Larasdoc HTML/JSON, contoh executable, link dan hover untuk seluruh API publik. Formatter idempoten, fix aman, diagnostik incremental dan cancellation. |
| B08 | B03–04 | JSON, CSV, TCP/UDP, HTTP client/server, URL, encoding, regex, sync, thread, task, channel, config, decimal, money. Uji round trip nyata, input rusak, timeout, cancellation dan cleanup. Tier 3 mencakup database, SQL, SQLite, TLS teruji, kompresi, arsip, serialisasi, FFI, WASM, SIMD dan profiling. Pisahkan package resmi bila sesuai dan laporkan status masing-masing. |
| B09 | B05–08 | Pindahkan tooling Python ke Laras. Susunan target compiler/{frontend,semantic,ir,backend,diagnostics,driver}, library/{core,alloc,std}, tooling/{lsp,doc,fmt,repl,verify}, bootstrap, extensions/zed, examples, playground, docs. Hapus hanya jalur dengan pengganti teruji. |
| B10 | B09 | Linux x64 bersih. Uji install, build, eksekusi ELF dan regenerasi, alias path, cache lintas target dan jumlah write pada build berulang. |
| B11 | B07,B09 | Windows x64 native dan Zed aktual sesuai HELIUM.md. Rekam hasil setiap fitur dan konsumsi resource. |
| B12 | B10–11 | Satu Playground bisnis lokal dengan CLI interaktif, pengguna, inventori, transaksi persisten, API HTTP, JSON/CSV, concurrency, log, errors, docs, profiling dan cleanup. Stok 5, dua pembelian simultan masing-masing 4 menghasilkan satu sukses, stok 1 sesudah restart dan satu transaksi. Cocokkan CLI, HTTP dan ekspor di kedua OS. |

Urutan input berlaku untuk penutupan. Siapkan bagian independen lebih awal. Pelaksana aktif menangani seluruh jalur yang tersedia. HELIUM.md adalah referensi pengujian platform historis. Penundaan B11 tidak dapat dianggap lulus.

## Jalur setelah B12 • CVN lebih dahulu • 28 Desember 2026

**PLANNED.** Urutan ini menggantikan prioritas produk terdahulu. Seluruh kriteria B01–B12, termasuk WASM B08 dan inventori B12, tetap wajib. Tabel berikut memisahkan hasil produk dari perluasan target. Gunakan ulang kemampuan yang sudah terbukti.

| Urutan | Hasil yang dapat dipakai | Bukti selesai |
|---|---|---|
| 1. Fondasi minimum | Jalankan satu proyek CVN dari checkout bersih lewat CLI Native. Pakai workspace, package manager, lockfile dan build deterministik yang ada. | Sumber dan dependensi yang sama menghasilkan perilaku yang sama. Input berubah memengaruhi hasil. Build tanpa perubahan menghindari penulisan ulang. |
| 2. CVN pertama | CLI menerima satu keluarga rumus, konteks dan data. Tampilkan sumber, struktur operasi, penjelasan kontekstual, visual sederhana dan kode Laras yang dapat dijalankan. | Jalankan contoh di bawah dari input nyata hingga hasil. Variasikan nama, data dan konteks. Bandingkan kode hasil kompilasi dengan perhitungan acuan yang independen. |
| 3. Perluasan CVN | Tambah cakupan rumus berdasarkan kebutuhan. Impor dan ekspor subset Typst/LaTeX dengan metadata semantik. | Uji round trip makna, prioritas operator, binding, unit, identitas simbol dan pelaporan kehilangan informasi. Tandai bagian dinamis yang tidak dapat diinterpretasikan. |
| 4. Distribusi | Gunakan WASM untuk playground interaktif dan C untuk portabilitas saat ada konsumen. Keduanya dapat dikembangkan terpisah dari CLI. | Jalankan artefak aktual pada host yang dituju. Periksa hasil, kegagalan dan batas akses. Kegagalan satu target tidak menurunkan syarat target lain. |

### Contoh penerimaan CVN

Masukan berupa jumlah nilai dibagi banyaknya nilai, dengan indeks 1 sampai n, n sama dengan jumlah elemen dan n positif. Untuk 70, 80, 90, tampilkan asal 240, pembagi 3 dan rata-rata 80 beserta satuan. Uji 1 dan 2 untuk memperoleh 1,5 dalam domain rasional tanpa pembagian integer diam-diam. Tolak pembagi nol, panjang berbeda dan satuan tak kompatibel. Bila simbol belum terikat, pertahankan ekspresi simbolik dan jelaskan konteks yang kurang. Jangan mengarang arti simbol. Uji pemahaman pengguna terpisah dari kesetaraan numerik.

### Kualifikasi tiga target

Gunakan sumber dan IR tervalidasi yang sama untuk fitur bersama. Native menghasilkan ELF/PE dan mempertahankan regenerasi G2/G3. C menghasilkan sumber mandiri dari compiler Laras, lalu kompilasi hasilnya dengan toolchain C yang tersedia untuk pengujian terpisah. WASM menghasilkan modul tervalidasi yang diinstansiasi dan dijalankan dengan impor yang tercatat. Bandingkan tiap hasil dengan ekspektasi independen, termasuk batas integer, overflow, short-circuit, urutan efek, lifetime dan cleanup. Periksa penolakan fitur tanpa dukungan, tanpa publikasi output baru. Catat target, ABI, host, toolchain dan batas cakupan. Pisahkan cache antar target.

### Eksperimen GPMDI di atas PACE

Gunakan satu beban nyata dengan pola akses berubah. Mulai dengan representasi tetap sebagai kontrol dan satu alternatif yang kompatibel. Bandingkan setiap operasi dengan model referensi independen. Uji mutasi, alias aktif, kegagalan alokasi di tengah migrasi, rollback dan pergantian pola berulang. Untuk persistensi tambahkan penghentian paksa dan pemulihan. Ukur latensi ekor, throughput, puncak byte PACE, biaya migrasi dan write amplification. Tetapkan batas penerimaan sebelum pengukuran. Pertahankan status eksperimental jika manfaat bersih atau integritas belum terbukti. Promosi default memerlukan keputusan terpisah.

### Cadangan jangka panjang

Setelah kebutuhan CVN terbukti, pilih satu produk berikut berdasarkan pengguna dan komponen yang dapat dipakai ulang. Jalur bisnis mencakup runtime async, web framework, akses SQLite, aplikasi inventori full-stack lalu database sendiri. Jalur visual mencakup matematika, window/input, rendering dan teks, UI deklaratif lalu game engine. Scientific computing dan visualisasi dapat memakai fondasi CVN. Tidak ada kewajiban membangun seluruh jalur sekaligus.

## Jalur sebelumnya • Pematangan M6–M16 • 27 Desember 2026

Status awal seluruh M6–M16 adalah **PLANNED**. Ini keputusan arah dan kriteria selesai, tanpa klaim implementasi. Pertahankan M1–M5, S00–S20 dan seluruh 78 kewajiban lama. Kode yang sudah ada dapat memenuhi kriteria baru jika perilaku dan bukti masih berlaku. Jangan menunda kewajiban lama ke tahap baru. H13–H16 mengatur konflik terbaru atas sintaks, trait dan memori. Nomor M dan nomor tahap S berbeda.

### Cara membaca dependensi

Kolom input menunjukkan kontrak teknis yang dibutuhkan untuk menutup pekerjaan terkait. Persiapkan atau kerjakan bagian independen saat inputnya tersedia. Satu Helium dapat berpindah ke bagian siap tanpa menunggu desktop atau perangkat lain. Pertahankan satu penulis per antarmuka. Periksa perubahan dan dampak transitifnya, termasuk layout, target, destructor, efek dan aturan bukti. Gunakan kembali bukti yang tetap sah. Jangan membuka audit global di setiap tahap. M16 memerlukan hasil M1–M15 yang berlaku untuk kandidat rilis.

### Hasil wajib per milestone

| Tahap | Input | Hasil dan pembeda kelulusan |
|---|---|---|
| M6 · Bahasa | Frontend, flow, IR dan konsumen M1–M3 | Trait nominal, impl, default method, constraint berkelompok, static dispatch dan dynamic eksplisit, iterator dan target resolution. Jalankan algoritma Reader pada dua tipe. Tolak trait hilang, impl ambigu dan efek berlebih. Uji formatter dua kali, import modul vs anggota dan target silang. Pastikan generic menjalankan tubuh sebenarnya dengan fungsi yang hasilnya berbeda dari parameter pertama. |
| M7 · Core dan memori | M6 dan backend native | Core tanpa OS atau heap wajib, primitive alloc dan PACE lokal. Jalankan kontrol angka, layout dan resource di bawah. Buktikan melalui inspeksi simbol dan eksekusi bahwa program skalar tidak menarik engine koordinasi. |
| M8 · Collections | M6–M7 | Array, Slice, Tuple, List, Map, Set, iterator lazy dan operasi koleksi. Uji kosong, pertumbuhan, collision, invalidasi borrow, kapasitas gagal, drop dan urutan efek. Gunakan pada token, indeks simbol dan modul compiler. Ukur alokasi intermediate dan perubahan kapasitas. |
| M9 · Standard library | M7–M8 | Matangkan text, IO, OS dan operasi dasar aplikasi pada dua host. Baca file melalui Reader yang sama dengan buffer. Uji partial IO, UTF-8 salah, izin ditolak, path alias, timeout dan cleanup. Larasdoc dan CLI memakai implementasi publik ini. |
| M10 · Evaluasi statis | M6–M7 | const wajib dievaluasi, termasuk tabel dan layout target. Tolak efek nondeterministik, overflow dan pekerjaan melebihi batas. Buktikan hasil tidak dibuat ulang saat startup. Reflection atau static iteration memerlukan kasus aktual dan keputusan terpisah. Tanpa derive, auto, procedural macro atau comptime baru. |
| M11 · Interoperabilitas | M6–M7, ABI M3 | Batas FFI yang eksplisit, calling convention, ownership, error dan layout. Periksa round-trip data serta penolakan ABI yang tidak cocok pada Windows dan Linux x64. Isolasi library opsional. Pastikan build dan operasi standalone tetap mandiri. |
| M12 · Concurrency | M7–M9 | Task terstruktur, thread, cancellation, timeout, channel, sinkronisasi, backpressure serta PACE bersama sesuai kebutuhan konsumen. Uji konflik lease, handle lama, pembatalan saat antre dan worker berhenti. Pastikan konsumen sekuensial tidak membayar startup worker. |
| M13 · Networking | M9, M12 | TCP, UDP, DNS, HTTP dan protokol yang sudah diwajibkan. Client dan server aktual pada loopback, fragmentasi, peer terputus, timeout, pembatalan dan pemulihan tanpa kebocoran. Uji offline untuk jalur yang tidak perlu network. |
| M14 · Tooling profesional | M6, M9 dan M4 | Debugger, profiler, source map, trace efek, runtime allocation, inspeksi dependency, Larasdoc dan Zed. Temukan trap dari source, ukur alokasi aktual, bedakan estimasi statis dari pengamatan. Replay LSP otomatis, uji UI Zed asli ketika adapter, grammar, instalasi atau versi editor terdampak. |
| M15 · Ekosistem | M9, M13 dan package manager M4 | Workspace, resolusi deterministik, lockfile, checksum, vendoring, dependency lokal, instalasi offline, deprecation dan migration. Bangun ulang proyek dari cache bersih yang dipasok paket lokal. Tolak konflik versi dan paket rusak. Uji migrasi dua kali tanpa perubahan kedua. |
| M16 · Produksi | M1–M15 | Dari instalasi baru, buat proyek, temukan API, edit, diagnosis, perbaiki, debug, build, distribusikan dan jalankan Business Simulator. Periksa kompatibilitas source, API, ABI yang dijanjikan, efek, dependency serta rollback. Ukur startup, build, idle, alokasi dan write amplification terhadap baseline bernama. Windows dan Linux x64 native tetap utama. Pisahkan AArch64 QEMU dari perangkat fisik. Keputusan publikasi tetap terpisah. |

### M7 · Pematangan core dan adaptasi PACE

Core mencakup primitive, numeric, arithmetic, comparison, conversion, Option, Result, iterator, slice, array, tuple, memory, pointer, layout, marker, function, formatting ke buffer, contract, effect dan intrinsic. Satu sumber aturan untuk konstanta, interpreter, frontend dan native. Untuk setiap keluarga integer periksa signedness, MIN/MAX/BITS, checked, saturating, wrapping, overflowing, shift, rotate, hitung bit, endian, clamp, parsing radix, formatting dan konversi. Pembeda u8 maksimum ditambah satu memberi trap runtime biasa, None untuk checked, 255 untuk saturating, 0 untuk wrapping dan nilai 0 beserta flag benar untuk overflowing. Uji pembagi nol dan MIN / -1 terpisah.

| Langkah | Konsumen dan bukti |
|---|---|
| M7 · Primitive | Pin revisi PACE rujukan, petakan kategori akuntansi dan batas lisensi. Uji size/alignment, nol, pertumbuhan tanpa korupsi, aritmetika ukuran overflow dan kegagalan alokasi. Frontend dan aplikasi tidak perlu memilih allocator. |
| M7 · Budget lokal | Uji satu byte di bawah, tepat dan di atas batas setelah memasukkan metadata. Rekonsiliasi U + C + R + A = L sesudah operasi, kegagalan parsial, pelepasan dan pemulihan. Ukur RSS terpisah. |
| M8 · Koleksi | Uji List bertumbuh melewati kapasitas, Map collision dan Set duplikat. Pertahankan nilai lama saat reservasi ditolak. Cek jumlah alokasi, biaya sementara saat realloc dan penghancuran tepat sekali. |
| M12 · Koordinasi | Uji generasi lama setelah reuse, aturan wrap, borrow bersama dan eksklusif, rollback reservasi beberapa resource, cancellation dan worker terbatas. Aktivasi hanya untuk konsumen terkait. |
| M16 · Distribusi | Bandingkan executable skalar, List lokal dan konsumen paralel. Catat dependency aktual, waktu startup, byte terkelola puncak, metadata, RSS serta kasus gagal pada kedua OS. |

### M8–M13 · Kedalaman std

Lapisan alloc memiliki buffer, String dan koleksi pemilik. std menyediakan akses yang konsisten tanpa menyalin implementasi core atau alloc. Dasar mencakup collections, string/Unicode, fs, path, io/stream, time, process, env, math dan random. Pisahkan random ber-seed dari sumber acak OS. Kelompok aplikasi mencakup JSON, CSV, encoding, net, HTTP, sync, thread, async, log, CLI, config dan compression. Untuk tiap API yang dirilis, dokumentasikan platform dan biaya. Kapabilitas yang belum tersedia harus menghasilkan diagnosis eksplisit. Daftar kandidat domain 01–17 tetap berlaku.

Paket resmi terpisah dapat menampung driver database, GUI, web framework, ORM, Decimal, Money, lokalisasi, gambar, audio, scientific computing, machine learning, dataframe, PDF, spreadsheet dan game. Jangan memasukkan semuanya ke runtime inti. Kewajiban yang sudah ada untuk database, GUI, aplikasi dan target tambahan tetap berlaku.

### Matriks kematangan per API publik

Setiap baris API mencatat (1) entry point nyata, (2) kontrak dan tipe, (3) input kosong dan batas, (4) error serta recovery, (5) ownership dan drop, (6) efek, (7) alokasi, (8) kompleksitas dan asumsi, (9) dokumentasi dan contoh, (10) bukti sesuai risiko, (11) konsumen nyata, (12) portabilitas per target. Gunakan metadata model semantik dan bukti yang sudah ada. Tidak perlu ledger kedua. Ketidakberlakuan suatu dimensi butuh alasan. Stub, folder, jumlah commit dan contoh tanpa hasil tidak menutup baris.

Satu fungsi yang dimatangkan harus mengurangi pekerjaan konsumen. Gunakan compiler untuk koleksi, Larasdoc untuk teks dan indeks, LSP untuk cancellation, package manager untuk IO, dan Business Simulator untuk integrasi. Komponen lain dapat memakai skenario editor terminal, parser JSON, server HTTP, client SQLite, generator situs dan library numerik tanpa menjadikan semua demo proyek wajib terpisah.

### Pembagian fokus awal

Core dan std 40%, fitur bahasa 20%, pengalaman developer 15%, aplikasi nyata 15%, optimasi dan pengembangan alat verifikasi 10%. Ini alokasi perencanaan yang dapat disesuaikan. Correctness wajib lintas pekerjaan. Satu model semantik memberi data untuk compiler, help, Larasdoc, LSP, debugger, profiler dan agent. Observasi runtime harus ditandai terpisah dari inferensi.


## Kontrak lanjutan M1–M5 • c17f1c0 • 27 Desember 2026

Branch laras-independent pada c17f1c04e94a793a25a74b7989072f403c80405f. Paket c17f1c0 memakai metode irisan kecil dengan kontrak stabil, pembanding dan integrasi bertahap. M1–M5 tetap kontrak penutupan. Pelaksanaan boleh berjalan lintas track ketika prasyarat teknis siap. Penutupan formal mengikuti urutan S00–S20. Jangan memaksa perubahan tak terkait menunggu pemeriksaan UI. Filosofi H1–H16 mengikat.

### Posisi awal dan sasaran

Dari 39a94d4 ada 225 commit pada 30 file. Rentang compile_unit turun dari 2.251 menjadi sekitar 1.003 baris. parse_block masih menerima 20 parameter. Jalur native dan TAC sudah ada. Klaim bootstrap dan corpus terbatas pada artefak yang dilaporkan. Scan rekursif startup telah dinonaktifkan. Cek identitas server yang benar-benar diluncurkan editor. Tidak ada promosi otomatis.

| Milestone | Hasil | Bukti penutup utama |
|---|---|---|
| M1 S00–04 | Source aman, frontend dan diagnosis dapat dipahami | Recovery generasi, alias, binding dan flow, contoh pengguna nyata, Zed containment |
| M2 S05–08 | Struct, core, tipe, ownership, efek dan IR | Layout, mutasi bertingkat, aritas, cleanup, validasi operand dan guard |
| M3 S09–11 | Backend native mandiri, verifikasi native | ELF dan PE dijalankan, regenerasi, penolakan bukti palsu, semantik terjaga |
| M4 S12–17 | std, CLI, REPL, formatter, Zed, Larasdoc, paket | Instalasi bersih, replay protokol, UI aktual, perubahan API → docs dan hover, tooling S16 lengkap |
| M5 S18–20 | Aplikasi dan Playground | Network, DB, concurrency, target tambahan, pemulihan dan distribusi Business Simulator |

Urutan prioritas bila sama-sama siap: P0 paritas tipe, operand, bukti dan identitas server. P1 typed struct dan mutasi. P2 multiple binding, assignment, tuple. P3 Token, Symbol, Type dan Instruction. P4 frontend bersama, IR dan efek. P5 migrasi konsumen compiler. P6 kernel dan reuse bukti. P7 hapus jalur redundan sesudah paritas dan recovery. P8 library dan produk. Replay LSP, dokumentasi dan contoh berjalan sejak kontrak masing-masing siap. P0–P8 bukan sembilan gerbang baru.

### Pembagian pekerjaan

| Track | Pemilik logis | Kontrak yang diterbitkan |
|---|---|---|
| A | Language | Grammar, tipe, aturan assignment, resource dan efek |
| B | Compiler | Source snapshot, typed IR, layout, executable |
| C | Verification | Kewajiban, saksi, verdict, dependensi bukti |
| D | Core dan std | API publik, ownership, error dan biaya |
| E | Developer tools | Query, diagnostic, LSP, Zed, REPL |
| F | Dokumentasi | Simbol, contoh, link, indeks dan provenance |
| G | Aplikasi | Skenario bisnis dan output yang dapat diamati |

Satu penulis untuk setiap perubahan antarmuka bersama. Jalur terpisah dalam repo yang sama cukup. Catat waktu perubahan, waktu verifikasi terkait, pekerjaan yang digunakan ulang dan alasan invalidasi. Tidak perlu mengejar jumlah commit.

### Inventaris fitur 01–17

**Inti** berarti mandat desain dan implementasi pada konsumen yang ditentukan paket. **Kandidat** berarti simpan ide dan gunakan jika sudah diwajibkan kontrak lama atau dipilih kemudian. **Eksperimen** berarti evaluasi terpisah. Status kandidat tidak menurunkan kewajiban lama. Contoh ejaan tidak mengesahkan sintaks ganda. Seluruh usulan memiliki rumah di bawah ini.

1. **Variable & expression · A/B**. Inti deklarasi jamak eksplisit dan inferensi, parallel assignment, swap, destructuring tuple, discard binding dan multiple return. Kandidat compound assignment, pemisah dan suffix numerik, chained comparison dengan evaluasi tengah tunggal, membership, range terbuka di akhir dan inklusif, if expression, fallback opsional. Hindari dua ejaan destructuring untuk satu maksud.
2. **Type system · A/C**. Inti alias, distinct, refinement integer terbatas, generic, struct, tuple, sum/product type dan enum bertag. Constraint trait mengikuti M6. Kandidat associated type, named tuple, never, opaque, recursive via indirection, non-zero, const generic, inferensi kontekstual, narrowing exhaustif dan phantom type.
3. **Data modeling · A/B**. Inti nested struct, field mutable bertipe, peminjaman dan layout eksplisit di batas ABI. Kandidat default field, field shorthand, struct update, destructuring, private dan read-only field, method, static method, konstanta terkait, composition, generic struct dan implementasi trait untuk equality, ordering, serialization. Tidak mengutamakan inheritance kompleks.
4. **Functions · A/D**. Inti multiple return dan kontrak. Kandidat first-class function, higher-order, lambda, closure, explicit capture, named/default/variadic argument, generic function, anonymous function, rekursi, tail-call optimization, purity, evaluasi saat kompilasi dan chaining. Purity yang digunakan H10 tetap wajib.
5. **Flow · A/C**. Inti match exhaustif dan kontrol aliran yang dipakai compiler. Kandidat guard, pola struct/tuple/range/enum/nested, early return, loop expression, iterasi bersyarat, indexed dan reverse, labeled break, deteksi cabang tak terjangkau.
6. **Error dan resource · A/C/D**. Inti Result, Option, propagasi error, cleanup deterministik, ownership dan kewajiban linear. Kandidat error context, typed error, chaining, optional chaining, exhaustive handling, must-use, konversi error dan allocation failure yang dapat dipulihkan. Alternatif defer/with tidak diadopsi. Lihat H9.
7. **Collections · D**. Inti Array, Slice, List, Set, Map dan Tuple. Utamakan array untuk ukuran tetap. Kandidat Deque, Queue, Stack, BinaryHeap, BitSet, SortedMap, SortedSet, SmallList, RingBuffer, Arena, lazy iterator, map, filter, sum dan loop fusion bila urutan efek terjaga.
8. **Text · D**. Inti UTF-8, byte dan batas slicing. Kandidat interpolation, multiline, raw/byte string, normalisasi Unicode, grapheme, builder, parsing dan formatting angka, search, regex sebagai pustaka, encoding, case conversion dan zero-copy view. Bedakan unit indeks.
9. **Memory · A/C**. Inti ownership, borrow, lifetime, affine dan linear, bounds, checked arithmetic dan unsafe boundary. Kandidat escape analysis, region, strategi internal PACE, layout inspection, allocation tracing dan estimasi stack.
10. **Contracts · C**. Inti requires, ensures, invariant loop dan tipe, assertion, efek, counterexample, certificate, cache, validation dan guard elimination hanya bila terbukti. Kandidat termination untuk domain terdukung, aturan kontrak trait dan cakupan verifikasi per properti.
11. **Effects · A/B/C**. Inti H10 dengan inference transitif, larangan linear, pure, ringkasan dan trace terpisah, asal efek dan laporan perubahan API. Simpan detail fs, net, clock, random, IO dan proses. Tidak perlu algebraic effect handlers.
12. **Concurrency · D/G**. Kandidat thread, task, async/await, structured concurrency, channel, mutex, read-write lock, atomic, cancellation, timeout, pool, parallel iterator, race prevention, diagnosis deadlock terbatas, backpressure dan scheduler deterministik. Runtime opsional untuk program sekuensial. S18 tetap mengikat.
13. **Libraries · D/G**. Core mencakup primitive, option, result, memory, numeric, comparison, iterator, contract. std mencakup collections, string, math, time, random, fs, path, IO, process, env, sync, thread, async, net, HTTP, JSON, CSV, encoding, compression, database, logging, terminal dan platform. Kandidat paket bisnis Decimal, Money, DateTime, Duration, UUID, validation, serialization, transaction, pagination, configuration, localization dan structured logging. Pisahkan paket mahal dari inti.
14. **Toolchain · E/F**. Satu CLI. Inventaris perintah new, init, run, build, check, verify, fmt, lint, fix, doc, repl, explain, inspect, bench, profile, debug, add, remove, update, tree, clean dan doctor. Pertahankan satu cara per intensi. Hindari perintah placeholder.
15. **Developer experience · E**. Inti replay LSP, kompatibilitas editor aktual, explain dan inspection. Kandidat inspect type, cost, alloc, impact, proof, hint tipe/parameter/ownership/alokasi/efek, inline diagnostic, semantic highlighting, code action, extract variable/function, inline, rename, organize imports, generate docs dan match arms, implementation lookup, call hierarchy, dependency visualization dan performance warnings. Hitung informasi mahal sesuai permintaan.
16. **Larasdoc · F**. Inti laras doc dengan --open, --check, --verify, --json, --offline. HTML, indeks offline, link simbol, contoh terverifikasi, source navigation, hover dan informasi kontrak berasal dari satu model. Kandidat signature search, coverage, perbandingan versi, spesifikasi bahasa terhubung, editor interaktif yang memperlihatkan tipe, IR, assembly, overflow dan diagnosis. Isolasi eksekusi.
17. **Eksperimen lintas track**. Resource budget yang dapat dibuktikan, unit-aware types, semantic diff, automatic impact analysis tingkat produk, compile-time processing berbatas dan architecture inspection untuk siklus, god function, jumlah parameter, duplikasi otoritas, alokasi tersembunyi, API tak terjangkau dan coupling. Analisis dampak kerja tetap wajib meskipun fitur CLI eksperimennya belum dirilis.

### Ukuran kematangan

Satu proyek konsumen harus bisa dibuat, dicari API-nya, diedit, didiagnosis, diperbaiki, dijalankan dan didistribusikan. Ukur waktu sampai diagnosis benar, biaya idle, jumlah proses, write amplification, validitas contoh dan kegagalan yang lolos. Pisahkan bukti masing-masing target. Persentase otomatisasi bukan pengganti observasi yang dibutuhkan.

### Urutan implementasi verifikasi

V01 data diagnosis dan V02 semantik di M1. V03 enumerasi kewajiban, V04 kernel minimal, V05 replay saksi, V06 CFG dan V07 memori di M2. V08 cache terikat konteks, V09 validasi translasi dan V10 replay checker self-host di M3. M4–M5 memakai hasilnya di produk. V01–V10 adalah pekerjaan pengembangan. V0–V5 dalam filosofi adalah kelas bukti per klaim. Kemampuan yang belum didukung tetap UNKNOWN dengan kebijakan H4. UNKNOWN wajib yang belum ditangani mencegah penutupan.

### Cara maju

Kerjakan irisan yang siap dalam satu sesi Helium Medium. Jika perangkat tidak tersedia, lanjutkan pekerjaan yang seluruh dependensi teknisnya tersedia. Urutan promosi tetap ketat. Blokir hanya keturunan yang benar-benar membutuhkan hasil yang hilang. Uji perubahan beserta dampaknya. Ulangi pemeriksaan luas hanya ketika akar kepercayaan berubah atau pada integrasi akhir. Controller, reviewer kedua, GitHub Actions dan audit berulang tidak diperlukan. Pengukuran aktual pada target yang dijanjikan tetap wajib.

### Riwayat pada 39a94d4

Pada checkpoint ini terdapat jalur scan workspace rekursif saat startup, pengecekan per perubahan, tunggu proses tanpa deadline, fungsi compile_unit monolitik dan checker berbasis pola source. Belum ada atribusi CPU dari laptop pengguna. Mulai dengan merekam kondisi awal dan memperbaiki jalur aktif. Klaim sukses lama bersifat lokal terhadap kasusnya.

---

## Arsip spesifikasi teknis dan urutan lama


## Jalur terdahulu • cce0833 → L6 • 25 Desember 2026

**Status FAIL untuk kandidat cce0833, produksi HOLD.** Status lama dan bagian “Fokus sekarang” di bawah merupakan riwayat. Gunakan namespace AUD.F01–08 untuk audit ini dan S00.F01–07 untuk temuan tahap 00 sebelumnya. Semua kewajiban lama tetap ditelusuri. Jalankan stabilisasi dan kendali acceptance dahulu. Bangun fitur bahasa, Core dan alloc yang diperlukan untuk menulis ulang compiler secara natural sebelum cutover. Tingkat berikut bersifat kumulatif, pengembangan prasyarat dapat mendahului promosi.

| Level | Bukti minimum untuk promosi |
|---|---|
| L0 | Paket bersih menjalankan binary pengguna tanpa runtime bahasa eksternal di kedua host x64. Uji instalasi dan penghapusan tanpa merusak proyek. |
| L1 | Build compiler dan regenerasi dari sumber serta seed tepercaya tanpa Rust atau Cargo. Cocokkan pin, native successor, C dan metadata pada jalur pemulihan. |
| L2 | Bangun produk lengkap dan tooling dari checkout bersih offline tanpa Python, Lean, Lake, Rust, JS atau Bun. Hilangkan injeksi host lewat build_cli.py. C toolchain masih boleh sampai L5. |
| L3 | Satu source compiler modular. Semua generasi G0–G3 memenuhi corpus, variasi dan kontrak semantik. G2/G3 identik pada input kanonis. Mutasi source menghasilkan perubahan terprediksi dan fixed point baru. CLI memakai penerus tanpa E1. |
| L4 | Core, alloc, std, driver, REPL, LSP, integrasi Zed, diagnostik, verifikasi, benchmark, dokumentasi dan packaging memakai Laras. Hapus Python dari tree utama setelah pengganti dan kontrol negatif lulus. |
| L5 | Emit dan link PE x64 serta ELF x64 sendiri pada matriks empat host-target. Eksekusi pada OS tujuan. Tambahkan ELF AArch64 dan replay QEMU sesudah x64. Buktikan relokasi, ABI, import, startup, trap dan regenerasi native tanpa toolchain C eksternal. |
| L6 | Dalam isolasi, jalankan siklus edit compiler → build → regenerasi → verifikasi → debug → dokumentasi → distribusi → instalasi baru → rebuild. Semua 00–15 dan ARM terpenuhi, lalu Playground 16 dari paket terpasang. Periksa transisi Lean, TCB dan independensi acceptance. Produksi tetap keputusan terpisah. |

### Urutan pelaksanaan dan temuan

| Urutan | Kewajiban |
|---|---|
| W0 | S00, AUD.F03 perbaiki klasifikasi kegagalan, AUD.F05 filesystem, lindungi writer, pin dan data pengguna. Reproduksi satu kali. |
| W1–W3 | AUD.F04 tipe dan konstanta, AUD.F06 struktur data generik, AUD.F08 readability. Kerjakan E2.00–11 dan dependensi Core/alloc sesuai ORDER.tsv. W2 menyiapkan replay paritas, penutupan menunggu W3. |
| W4–W5 | AUD.F01 paritas dan E2.12, AUD.F02 cutover, bootstrap, std, build driver, cache dan target x64. Bangun tooling yang masih diperlukan sebelum promosi L2–L3. |
| W6–W7 | CLI, REPL, LSP, Zed, verifikasi native, seluruh konsumen dan kemampuan 04–15. AUD.F07 tetap terbuka sampai proyek bisnis berjalan. |
| W8 | Backend native kedua x64, kemudian ARM melalui QEMU. Selesaikan SPEC. Validasi L5 dan workflow L6 sebelum proyek akhir. |
| W9 | FINAL sebagai proyek terakhir. Tutup AUD.F07, jalankan satu replay independen kandidat, simpulkan L6. |

Urutan rinci 39 unit Solid Rectangle berlaku untuk dependensi per fitur. Level mengukur hasil gabungan. Jadwal tidak mengizinkan melewati kewajiban. Jangan menghitung file, commit, unit parsial atau keberhasilan simulator sebagai persentase selesai. Jika perubahan tidak memengaruhi bukti lama, gunakan kembali dengan provenance yang masih cocok.

---

**Dibekukan 25 Desember 2026** · [Filosofi dan keputusan desain](Laras_Philosophy.md) · [Baseline d2ec192](https://github.com/dzul-x64/laras/commit/d2ec192c55d2a70623dfc8ec8169f3d887ebdbb1)

**Fokus sekarang — tahap 00.** Lindungi source dan hentikan pembuktian palsu lebih dahulu. Lanjutkan ke semantik bersama, pustaka, REPL dan editor. Satu proyek Playground menutup perjalanan setelah tahap 00–15. Status produksi tetap **HOLD**.

Nomor tahap menyatakan urutan kemampuan, tanpa menjanjikan nomor rilis atau tanggal. Bacalah satu baris aktif dan kontrak terkait. Katalog filosofi menyimpan arah fitur jangka panjang. Implementasi tambahan mengikuti kebutuhan pengguna dan tidak menambah syarat penutupan tahap yang sudah berjalan.

## 00 • Stabilisasi F01–F07

Dasar pengamatan ialah hasil eksekusi pada revisi di atas, tanpa klaim tentang revisi sesudahnya. `main` dan `laras-independent` saat itu sinkron. Linux x64 sudah membangun seed → G1 → G2 tanpa Rust, dengan G1 dan G2 identik, serta meregenerasi C dan metadata identik. Perubahan sysroot ditolak. Pertahankan bukti R01 Linux selama input dan asumsi relevan tetap sama. R03 masih memerlukan bukti aktivasi pasangan saat interupsi. Build PE dari Linux teramati. Eksekusi Windows belum dibuktikan oleh pengamatan itu.

| ID dan kaitan | Temuan pada baseline | Hasil wajib untuk menutupnya |
|---|---|---|
| **F01 · R02, R03** | Target PE menimpa source melalui alias ./safe.laras, keluar 0. | Terapkan pemeriksaan identitas dan kepemilikan sebelum compiler eksternal menulis. Lindungi source, compiler, sysroot, manifest, dependensi, metadata dan file pengguna pada semua penulis. Gunakan staging unik, aktivasi aman dan pemulihan saat gagal. Tunjukkan alias langsung, parent, hardlink, symlink, junction dan case sesuai host pada scratch. Dua penulis, interupsi dan kegagalan metadata kedua mempertahankan input serta generasi lengkap yang sah. Periksa identitas, mode dan isi, termasuk izin eksekusi hasil valid. |
| **F02 · R06** | vcgen memberi DISCHARGED pada ensures 1 == 2 sementara check menolak input. | Jalur verifikasi memakai frontend dan kontrak bertipe yang sama. Source ilegal ditolak sebelum pembuktian. Pada sintaks sah bedakan benar, salah, anggaran habis dan konstruksi di luar dukungan. Jangan menyimpulkan benar dari pencocokan teks, premis kontradiktif atau ketiadaan contoh salah. Jaga guard dan tolak kewajiban statis yang belum terpenuhi. |
| **F03 · R07** | REPL mengevaluasi ruas kanan yang dilewati native. Ctrl+C merusak baris berikut. | Untuk and/or bandingkan ruas yang dilewati dan yang wajib berjalan dengan native. Jaga urutan efek dan trap. Batalkan blok pada TTY lalu evaluasi 6 * 7 menjadi 42 tepat sekali. Pertahankan binding sah setelah error. Tuntaskan kontrak sesi di bawah pada dua host. |
| **F04 · R01, R03–R05** | PowerShell menghasilkan dua ELF dari seed yang sama. PE silang belum dijalankan di Windows. | Windows 11 x64 menghasilkan G1.exe lalu G1 membangun G2.exe yang berjalan lokal. Regenerasi C dan metadata identik antarhost dari input yang sama. Buktikan empat jalur pada matriks di bawah. Pisahkan adaptor host dan target, tolak konflik target sebelum emisi. |
| **F05 · R08** | Dua build PE identik masing-masing menulis 1.017.991 byte melalui 897 operasi dan hash berbeda. Lock identik ditulis ulang. | Hilangkan compile, link, temporary dan rewrite redundan sebelum tahap mahal. Hit valid tidak menulis artefak, termasuk lock, C dan metadata. Buktikan invalidasi aman serta biaya perubahan sesuai bagian I/O. Ukur secara terpisah output pengguna dan operasi alat. |
| **F06 · R06, R07** | Nol .rs dan Cargo, tetapi --bogus diterima dan starter lama 0.5 gagal. | Petakan 54 path Rust lama dari c2be738 ke perilaku, konsumen dan pengganti Laras atau alasan pensiun yang sah. Pulihkan semua kemampuan aktif, profil 0.5/0.6, fmt, vcgen, lock dan alat. Tolak argumen sisa dan konflik. Satu model untuk laras.mod dan laras.toml, tolak keduanya bersamaan. Jalankan file dan proyek tanpa sysroot manual. Edit lokal tanpa relock, pertahankan trust input. Dokumentasikan atau hapus langkah transisi Python dan injeksi C, tanpa fallback Rust. |
| **F07 · R09, R10** | 777 file, 14 branch remote, tanpa tag atau Release. Arsip yang disebut README belum tersedia. | Inventaris dan lindungi riwayat, checkout, unduhan dan data pengguna. Bersihkan artefak, catatan, prompt dan referensi usang. Integrasikan ke main dan hapus hanya ref yang sudah aman sesuai batas di bawah. Sediakan dua paket aktual dan dokumentasi sesuai hasil. |

**Urutan kerja.** F01 dan F02 memblokir distribusi yang bergantung pada hasil tersebut. Kerjakan F03 bersama perbaikan frontend F06. Kerjakan F04–F05 dari jalur build yang sudah aman. Inventaris F07 boleh berjalan sejak awal. Finalisasi paket dan ref setelah kandidat stabil. Jangan menunggu mesin eksternal untuk pekerjaan independen.

### Bukti minimum yang dipakai bersama

| Host pembangun | Target Linux x64 | Target Windows x64 |
|---|---|---|
| Linux x64 | Bootstrap dan eksekusi ELF lokal | Hasilkan PE32+, cocokkan digest setelah transfer, jalankan di Windows |
| Windows x64 | Hasilkan ELF, cocokkan digest setelah transfer, jalankan di Linux | Bootstrap dan eksekusi PE32+ lokal |

- **Bootstrap.** Gunakan sumber bersih S, lalu commit pasangan snapshot, metadata dan pin yang merujuk S. Input generator pada kandidat akhir harus sama dengan S. Dari snapshot baru bangun ulang tanpa seed lama, Git, jaringan, Rust atau cache setelah toolchain tersedia. Perubahan diagnostik yang relevan pada salinan harus memengaruhi produk. Satu seed yang membangun dua keluaran hanya menunjukkan determinisme tahap itu. WSL Debian boleh untuk Linux. Windows berjalan native tanpa WSL atau MSVC, dengan LLVM-MinGW UCRT sesuai kebutuhan. Periksa path Unicode dan spasi, argumen, status keluar dan cleanup.
- **REPL awal.** Jalankan TTY dan pipe pada paket aktual. Periksa ekspresi, binding, mutasi, fungsi multiline, reset, quit, efek tercetak sekali, import proyek, EOF lengkap dan parsial, Ctrl+C, kesalahan sintaks, tipe, borrow, immutable dan trap. Pipe bersih, lanjut setelah error dan keluar nonnol bila pernah gagal. Jaga nilai lama dan ukur banyak unit tanpa artefak per baris. Tahap 05 menambah pengalaman eksplorasi di atas perilaku ini.
- **I/O.** Catat cold, identik, komentar, edit privat, perubahan antarmuka, target atau alat, hasil hilang atau rusak, dan penulis bersamaan. Ukur pemanggilan alat, waktu, puncak RAM dan scratch, operasi tulis, byte dan metadata yang tersedia. Ukuran file akhir tidak membuktikan nol kerja. Angka proses tidak mengukur keausan SSD. Simpan di RAM lebih dahulu. Gunakan kembali hanya bila input relevan termasuk compiler, SDK, ABI, flags, sysroot, linker dan output aktual cocok.
- **Cleanup.** Pisahkan file tracked, artefak lokal, worktree, perubahan belum dikomit, stash, branch lokal dan remote. Arsipkan pekerjaan unik dalam bundle terverifikasi di luar repo. Lindungi ref aktif, default, PR dan pekerjaan orang lain. Targetkan satu main untuk cabang redundan yang telah terintegrasi dan sah dihapus. Periksa ulang SHA remote sebelum tindakan. Jangan reset, force-push atau menghapus berdasarkan nama. Jika akses laptop atau remote tidak tersedia, tandai bagian tersebut BLOCKED.
- **Distribusi.** Dari kandidat bersih yang sama kemas executable, sysroot, versi, profil, kebutuhan OS dan alat, checksum eksternal, README, lisensi dan NOTICE. Uji arsip Linux dan Windows tanpa checkout sebagai pengguna biasa pada path Unicode berspasi. Jalankan version, help, new, check, run, build, binary, edit, REPL dan uninstall dengan proyek tetap utuh. Publikasi hanya bila diotorisasi. Bedakan paket lokal dan URL yang benar-benar dapat diunduh.

## 01–16 • Urutan kemampuan

Setiap tahap menambahkan satu hasil pengguna yang dapat diperagakan. Gunakan hasil yang sudah tersedia bila memenuhi kontrak. Detail fitur dan batas biaya mengikuti [Laras_Philosophy.md](Laras_Philosophy.md).

| Tahap | Kemampuan | Bukti selesai yang dapat diamati |
|---|---|---|
| 01 | Semantic Foundation | Satu perubahan aturan bertipe digunakan compiler, verifier dan REPL. File dan sesi sepadan dalam nilai, efek, diagnosis dan trap. Hapus aturan ganda yang masih aktif. |
| 02 | Core | Modul kecil memakai angka, string, array, slice, iterator, Option dan Result tanpa OS atau heap wajib. Alokasi terpisah dan cleanup deterministik. |
| 03 | Collections | Satu contoh memakai List untuk urutan, Set untuk keunikan dan Map untuk lookup opsional. Tunjukkan pertumbuhan, pinjaman dan biaya materialisasi. Array tetap tidak dialihkan diam-diam ke heap. |
| 04 | Language ergonomics | Transformasi data bertipe memakai generic, lambda dengan capture eksplisit, destructuring, match lengkap dan propagasi error. Cabang hilang atau capture ilegal ditolak. |
| 05 | REPL interaktif | Edit multiline, completion, riwayat RAM, bantuan, inspeksi tipe dan nilai, load serta ekspor sesi menjadi file berjalan. Sesi tidak mengulang efek. Inspeksi mahal sesuai permintaan. |
| 06 | Standard library | Aplikasi yang sama membaca stream, memproses path, menulis atomik, memakai waktu dan menjalankan proses pada dua host dengan error yang jelas. |
| 07 | LSP dan Zed | Buka proyek .laras di Zed. Edit buffer tanpa save, lihat diagnosis dan completion baru, navigasi, rename, format, kirim selection ke REPL lalu jalankan task. Gunakan integrasi nyata sebagaimana dirinci di bawah. |
| 08 | Application data | Impor CSV, validasi data bertipe, hitung Decimal dengan pembulatan yang ditentukan, proses waktu dan ekspor JSON yang dapat dibaca kembali. |
| 09 | Paket dan registry | Resolusi dependensi lokal, Git dan registry melalui CLI, lock berbasis identitas, cache bersama dan rebuild offline. Tolak perubahan isi atau perluasan izin tanpa persetujuan. Gunakan penyedia sederhana tanpa layanan publik wajib. |
| 10 | Networking | Client dan server HTTP bertukar data melalui TCP, mengirim pembaruan WebSocket dan menangani putus koneksi serta timeout. Gunakan TLS tepercaya bila dibutuhkan. |
| 11 | Aplikasi bisnis | Model pesanan bertipe dan query berparameter menyimpan transaksi konsisten. Kegagalan di tengah operasi memulihkan saldo serta stok. Satu driver SQL cukup untuk demonstrasi. |
| 12 | Concurrency | Dua pesanan bersaing atas stok terakhir. Maksimal satu berhasil. Gunakan task terstruktur, channel terbatas, cancellation dan pelepasan resource. |
| 13 | Advanced tooling | Temukan satu hambatan aktual dengan debugger, profiler dan inspector IR atau assembly. Kaitkan hasil dengan source serta perubahan biaya tanpa overhead profiling wajib. |
| 14 | Ekspansi platform | Dahulukan Linux ARM64 lalu macOS ARM64, lanjutkan Android ARM64 dan WASM sesuai target yang dinyatakan. Buktikan build dan eksekusi pada lingkungan masing-masing. Bedakan dukungan target dari host self-hosted. Catat batas SDK. iOS, BSD, RISC-V, WASI dan bare metal berkembang sesuai kebutuhan. |
| 15 | Ekosistem khusus | Demonstrasikan GUI kecil, perhitungan ilmiah dan prediksi berbasis data, serta jalur embedded terbatas. Pisahkan paket dan buktikan CLI biasa tidak memuat runtime fitur yang tidak digunakan. |
| 16 | **Playground akhir** | Setelah tahap 00–15 selesai, jalankan satu Business Simulator yang menghubungkan seluruh tahap dengan skenario yang dapat diulang dari data awal sampai laporan. |

### Tahap 07 • Pengalaman editor sejak pertengahan roadmap

Mulai dari asosiasi .laras, grammar Tree-sitter, warna, indentasi, bracket dan outline. Hubungkan laras-lsp ke analisis yang sama dengan CLI. Perubahan dokumen yang cepat harus membatalkan hasil usang. Cocokkan lokasi diagnostik Unicode, hover, definition, references, rename lintas file, completion, signature help, code action dan format dengan hasil CLI. Tidak ada build atau penulisan cache per tombol.

Gunakan task untuk build dan run. Aksi eksplisit mengirim baris, blok atau selection sekali ke sesi aktif. Jika API extension terbatas, gunakan mekanisme task atau terminal yang didukung dan buktikan alurnya. Jangan menganggap shortcut usulan sebagai fitur yang sudah tersedia. Debugger dan inspeksi biaya lanjutan menggunakan tahap 13.

### Tahap 16 • Satu proyek, dua belas langkah belajar

Gunakan pelanggan, produk, cabang dan ID pesanan yang sama sepanjang proyek. Mulai lokal dengan data sintetis, satu mata uang dan pembulatan yang dinyatakan. Bangun hanya modul yang dipakai. Pembelajaran dipecah menjadi langkah kecil dalam satu workspace.

| Langkah | Penerapan | Tahap terkait |
|---|---|---|
| 1 | Instal paket, buka Zed, hitung tiga barang seharga Rp15.000 per unit menjadi Rp45.000. | 00, 02, 07 |
| 2 | Bentuk katalog produk, indeks pelanggan, himpunan izin dan daftar item. | 02, 03 |
| 3 | Validasi jumlah dan status pesanan, tangani pembayaran dan pengembalian tanpa keadaan ilegal. | 01, 04 |
| 4 | Impor persediaan CSV, simpan transaksi, ekspor JSON dan laporan waktu lokal. | 06, 08, 11 |
| 5 | Periksa stok dan tipe di REPL, ekspor perhitungan yang sama menjadi source. | 01, 05 |
| 6 | Pisahkan pustaka domain, pasang dependensi dan akses layanan pesanan melalui API. | 09, 10 |
| 7 | Simulasikan dua pembelian stok terakhir, pembayaran gagal dan retry tanpa duplikasi. | 11, 12 |
| 8 | Bangun dashboard untuk toko, gudang, supplier, karyawan, pengiriman dan laporan. | 10, 15 |
| 9 | Prediksi permintaan dari riwayat dan bandingkan dengan acuan sederhana pada data terpisah. | 08, 15 |
| 10 | Profiling satu operasi, inspeksi layout, alokasi dan assembly. Optimalkan hanya jika terukur. | 02, 13 |
| 11 | Putuskan koneksi satu cabang, sambungkan kembali, selesaikan konflik dan cocokkan ledger. | 10, 11, 12 |
| 12 | Jalankan alur pada target yang sudah didukung, termasuk client mobile, dashboard WASM dan pemindai embedded sesuai kemampuan platform. | 14, 15, 16 |

**Penutup.** Dengan stok awal tiga, penjualan tiga unit senilai Rp45.000 tanpa pajak atau diskon menyisakan nol. Pengiriman ulang permintaan yang sama tidak menambah penjualan. Pembayaran gagal pada transaksi terpisah tidak mengubah ledger. Setelah sinkronisasi, CLI, REPL, API dan dashboard membaca jumlah yang sama. Tautkan aturan, API, percobaan REPL dan modul proyek dalam dokumentasi. Catat hambatan nyata pada keterbacaan, diagnostik, latensi edit, RAM, disk dan portabilitas. Tidak ada evaluator tambahan.

## Aturan selesai dan berhenti

1. Gunakan kontrak perilaku yang relevan sebelum perubahan. Catat satu bukti ringkas per klaim dengan revisi atau digest, input, asumsi, host/target, hasil yang diharapkan dan hasil aktual. Satu observasi boleh mendukung beberapa klaim yang sama cakupannya.
2. Verifikasi formal native mengikuti bagian 07 dan 09–14. Gunakan bukti lokal terhadap aturan yang benar-benar dijalankan. Tetapkan batas langkah. Saat habis, hasilnya Unknown. Pertahankan guard yang memadai atau tolak bila bukti statis wajib. Eksekusi hanya membuktikan pengamatan konkret seperti loader, interaksi terminal atau perilaku filesystem.
3. DONE berarti seluruh hasil wajib tahap terpenuhi. FAIL memerlukan kontradiksi konkret. BLOCKED berarti akses atau bukti eksternal yang diperlukan belum tersedia. Perbaiki kegagalan yang dapat ditangani dan lanjutkan pekerjaan independen. Jangan menjadikan keluaran kosong, exit 0 atau klaim README sebagai bukti tunggal.
4. Setelah selesai, berhenti. Buka hanya klaim terdampak perubahan input, contoh gagal konkret atau bukti cacat. Jangan membuat tahap audit evaluator, DDC, framework verifikasi baru, solver umum atau benchmark menyeluruh. Kualifikasi produksi terpisah. Temuan kosmetik tetap di backlog.
5. Tahap berikut tidak berlaku surut. Perubahan sintaks mengikuti migrasi bagian 13. Pertahankan nama, keamanan dependensi, batas memori dan aturan biaya yang sudah dibekukan. Jangan menambah milestone untuk setiap paket atau editor.

## Acuan versi lama • tidak dijalankan ulang

Pemetaan ini mempertahankan cakupan teknis v0.14–v0.18. Gunakan hasil yang sudah terbukti dan tutup kekurangan melalui tahap 00. Jika teks historis menyebut jalur Rust, berlaku kebijakan aktif tanpa Rust.

| Milestone | Hasil pengguna | Kewajiban internal terarah | Pengamatan selesai |
|---|---|---|---|
| v0.14 • Regenerasi mandiri | E1 menghasilkan C dan metadata dari sumber compiler sendiri melalui jalur Laras. | Representasi operasi yang dipakai E1 mempertahankan lebar, checked arithmetic, bounds, kontrol dan efek. Konstruksi tak didukung ditolak sebelum publikasi. | Seed lama → E1 baru → snapshot baru → seed baru → E1 penerus → regenerasi identik pada Linux x64 tanpa Rust atau Cargo. |
| v0.15 • Portabilitas | Emitter C bersama, deskripsi target dan operasi host terpisah. Cakupan program umum tumbuh dari kebutuhan nyata. | Pilihan target tunggal, ABI dan layout konsisten. Input kanonis terlepas dari identitas host. | Starter dan sumber compiler berjalan melalui backend C pada host pertama. Satu snapshot tanpa ketergantungan Linux di jalur umum siap dipakai port Windows. |
| v0.16 • Windows x64 | Windows 11 membangun dan meregenerasi secara lokal via LLVM-MinGW UCRT. CLI menemukan sysroot. | Adapter Win32 menjaga ukuran, kepemilikan handle, path dan propagasi kegagalan. | Dari checkout bersih Windows, hasilkan PE yang menjalankan starter. Ulangi regenerasi dari seed baru. Cocokkan C dan metadata dengan Linux pada input yang sama. Tanpa WSL, MSVC atau Rust. |
| v0.17 • Build lintas perangkat | Windows dan Linux x64 menghasilkan target masing-masing dan silang saat toolchain sesuai tersedia. | Tidak ada kebocoran SDK host. Lock dependensi portabel, fingerprint lokal dan invalidasi mengikuti input tahap. | Bangun proyek yang sama pada dua host tanpa relock sumber. Periksa format dan jalankan di OS tujuan. Hilangkan penulisan artefak identik dan ukur edit. |
| v0.18 • Distribusi | Paket per host, satu CLI dan quickstart yang benar. | Pertahankan seluruh fungsi aktif dalam Laras. | Instalasi tanpa checkout pada host yang diklaim. Cek URL publik hanya bila rilis diotorisasi. Pertahankan dukungan lama sampai migrasi didokumentasikan. |
| Lanjutan | Linux ARM64, macOS ARM64, kemudian Android ARM64 bila dibutuhkan. | Spesialisasi sesuai ABI, SDK dan format. | Bukti per target sesuai tingkat dukungan. Tunda backend native tambahan sampai ada manfaat terukur. |

## Lampiran historis • v0.9–v0.13

Pertahankan kewajiban lama sesuai cakupannya. Langkah seed Rust dan posisi awal di bawah merujuk pada main a98074f. Jangan menjalankan ulang tahapan historis untuk memulai pekerjaan baru.

## Posisi awal

Kajian ini membaca kode dan dokumentasi pada commit yang sama. Build dan eksekusi ELF tidak dijalankan ulang. Hasil lokal E1 berasal dari laporan repository. Status alpha dan production HOLD tetap berlaku.

| Acuan filosofi | Bukti pada HEAD | Implikasi |
|---|---|---|
| Self-hosting | [README E1](https://github.com/dzul-x64/laras/blob/a98074f6b1fbe72ee8eaf712a377a748fba99b3d/bootstrap/E1/README.md) melaporkan C2 identik dengan C3 untuk sumber E1 dan sysroot tertentu. | Sudah ada titik awal untuk subset. Kesamaan ini belum mencakup CLI rilis atau membuktikan kebenaran compiler. |
| Satu toolchain dan model semantik | [Workspace Rust](https://github.com/dzul-x64/laras/blob/a98074f6b1fbe72ee8eaf712a377a748fba99b3d/compiler/Cargo.toml) dan [E1](https://github.com/dzul-x64/laras/blob/a98074f6b1fbe72ee8eaf712a377a748fba99b3d/bootstrap/E1/src/app/main.laras) punya jalur kompilasi berbeda. [Profil 0.6](https://github.com/dzul-x64/laras/blob/a98074f6b1fbe72ee8eaf712a377a748fba99b3d/compiler/crates/cli/src/v06.rs) memuat fitur di luar subset E1. | Bekukan subset yang dipakai compiler. Cegah perbedaan perilaku pada irisan yang didukung. Jangan port seluruh crate atau menyamakan profil dengan versi rilis. |
| 4.1–4.10 dan 06 | [CLI](https://github.com/dzul-x64/laras/blob/a98074f6b1fbe72ee8eaf712a377a748fba99b3d/compiler/crates/cli/src/main.rs) dan [starter](https://github.com/dzul-x64/laras/blob/a98074f6b1fbe72ee8eaf712a377a748fba99b3d/compiler/crates/cli/src/alpha.rs) memakai laras.mod, check-project dan build-project. | Prioritaskan satu alur edit dan run. Executable sementara cukup untuk awal. |
| 4.25–4.26 | [Driver proyek](https://github.com/dzul-x64/laras/blob/a98074f6b1fbe72ee8eaf712a377a748fba99b3d/compiler/crates/cli/src/project.rs) mengikat sumber, manifest, sysroot, compiler dan ld dalam lock lokal. | Bedakan perubahan sumber dari perubahan input tepercaya. Jangan memanggil lock diam-diam. |
| 05 dan verifikasi | [Manifest E1](https://github.com/dzul-x64/laras/blob/a98074f6b1fbe72ee8eaf712a377a748fba99b3d/bootstrap/E1/laras.mod) dan [sysroot](https://github.com/dzul-x64/laras/blob/a98074f6b1fbe72ee8eaf712a377a748fba99b3d/compiler/sysroot/linux/linux.laras) menargetkan Linux x86-64. E1 menulis ELF langsung dan memiliki pemeriksaan terbatas. | Pertahankan pemeriksaan yang ada. Pisahkan akses Linux dan emisi ELF ketika disentuh. Belum ada dasar untuk menyatakan seluruh kontrak formal terbukti. |

## Urutan pengiriman

### v0.9.x • Tetapkan baseline yang bisa diulang

Gunakan satu checkout bersih Linux x86-64. Bangun seed Rust dari commit di atas satu kali, lalu gunakan kembali. Ambil S dari bootstrap/E1/src/app/main.laras dan direktori sysroot dari compiler/sysroot/linux. Setelah meninjau input, buat lock lokal sekali untuk manifest E1. Jangan mengandalkan lock dari mesin lain.

| Tahap | Operasi |
|---|---|
| C1 | Driver Rust membangun proyek E1 melalui build-project. |
| C2 | C1 membaca S dari stdin, direktori sysroot dibuka pada fd 3, stdout ditangkap sebagai ELF. |
| C3 | Ulangi dengan C2 dan input yang sama. Beri izin eksekusi pada hasil yang akan dijalankan. |

**Kewajiban statis minimum.** Pilih satu operasi aritmetika checked yang benar-benar dipakai E1. Tunjukkan pada jalur lowering terkait bahwa hasil berada dalam rentang atau alur menuju trap sebelum hasil overflow dipakai. Batasi klaim pada operasi dan lapisan itu. Kesamaan C2 dan C3 mengukur stabilitas build.

**Hasil produk yang wajib diamati.** C2 dan C3 identik byte demi byte, C3 membangun program kecil yang benar-benar dijalankan dengan output dan exit code sesuai, serta satu input salah ditolak tanpa ELF valid pada batas CLI. Catat SHA, identitas sysroot, hasil perbandingan, durasi dan ruang disk. Jika gagal, isolasi transisi pertama yang berbeda. Jangan membuka evaluasi B0–B5.

### v0.10 • Kirim alur satu perintah

Pertahankan driver lama sebagai jalur kompatibilitas. Batasi perubahan Rust pada adaptor yang dibutuhkan untuk mengirim alur baru. Gunakan satu representasi manifest internal. Proyek baru memakai laras.toml, proyek lama tetap bisa membaca laras.mod. Jika keduanya hadir, laporkan konflik. Pisahkan fingerprint sumber lokal dari persetujuan toolchain, sysroot, dependensi dan kapabilitas.

**Kewajiban statis minimum.** Pada keputusan izin menjalankan program, buktikan bahwa build gagal atau perubahan input tepercaya yang belum disetujui tidak dapat mencapai peluncuran. Edit sumber biasa tetap menginvalidasi hasil build. Kaitkan bukti dengan percabangan driver aktual, termasuk bila adaptor masih Rust.

**Hasil produk yang wajib diamati.** `laras run hello.laras` bekerja tanpa proyek. Setelah `laras new app` dan masuk direktori, `laras run` langsung bekerja. Edit lokal terlihat pada run berikutnya tanpa relock. Perubahan input tepercaya tidak disetujui otomatis. Kode keluar, stdout dan stderr diteruskan, executable sementara dibersihkan. Catat waktu run dingin, run ulang, satu edit, dan ukuran cache.

### v0.11 • Buat E1 mampu membangun driver Laras

Mulai dengan driver terkecil dalam Laras yang menerima argumen, membaca sumber dan menulis hasil. E1 saat ini mengandalkan stdin, stdout dan fd 3. Lengkapi operasi file, proses anak dan resolusi sysroot hanya ketika dibutuhkan. Tangani input yang melampaui kapasitas secara eksplisit. Pantau SRC_CAP, MAXSYM, MAXLBL dan MAXFIX sebelum memperbesar compiler. Jika perlu modul, implementasikan impor dan visibilitas minimum untuk sumber compiler terlebih dahulu.

**Kewajiban statis minimum.** Untuk pembacaan dan penulisan buffer driver, buktikan offset dan panjang tetap dalam kapasitas atau operasi ditolak sebelum akses. Gunakan bentuk panjang ≤ kapasitas − offset setelah offset ≤ kapasitas agar pemeriksaan tidak overflow.

**Hasil produk yang wajib diamati.** compiler turunan E1 membangun driver itu dan driver dapat membangun serta menjalankan starter tanpa memanggil driver Rust. Program dengan aritmetika terperiksa, slice dan penanganan error mempertahankan perilaku pada irisan profil. Fitur di luar subset ditolak secara jelas.

### v0.12 • Self-hosting untuk produk Linux x86-64

Gabungkan driver dan compiler Laras menjadi distribusi yang dapat membangun sumber dirinya sendiri. Sertakan sysroot dan perintah inti new, check, build, run. Pakai satu jalur semantik untuk check dan build. Buat daftar kompatibilitas fitur alpha yang benar-benar didukung. Pertahankan jalur lama untuk fitur yang belum setara tanpa fallback Rust diam-diam.

**Kewajiban statis minimum.** Untuk operasi checked yang digunakan compiler produk, tunjukkan bahwa setiap operasi yang lolos check tetap memiliki guard pada jalur build kecuali tersedia bukti statis yang sah. Verifier wajib berjalan pada compiler Laras tanpa memanggil Rust.

**Hasil produk yang wajib diamati.** di lingkungan tanpa Rust, Cargo, driver lama atau cache build, binary Laras sebelumnya membangun sumber compiler produk menjadi L1. L1 membangun sumber yang sama menjadi L2. L2 berhasil menjalankan alur v0.10 dan membangun kembali compiler. Bandingkan keluaran deterministik dengan input tetap dan periksa perilaku nyata. Ini adalah self-hosting produk untuk profil yang dinyatakan. Jangan mengganti default alpha jika alur yang dijanjikan masih mengalami regresi.

### v0.13 • Bootstrap dari sumber tanpa seed binary Laras

Tambahkan generator snapshot C hanya untuk konstruksi yang dipakai sumber compiler. Hasilkan snapshot dari revisi yang diketahui, sertakan instruksi regenerasi dan identitas input. Jangan rawat implementasi C kedua secara manual. Pertahankan aturan overflow, bounds, layout dan ABI yang digunakan subset.

**Kewajiban statis minimum.** Untuk operasi aritmetika checked yang diterjemahkan ke C pada subset bootstrap, buktikan bahwa setiap aturan emisi mempertahankan hasil valid dan jalur trap tanpa memicu undefined behavior C. Kaitkan dengan template emisi aktual. Catat asumsi lebar tipe dan ABI. Kesamaan binary tidak menggantikan bukti ini.

**Hasil produk yang wajib diamati.** dari checkout bersih tanpa Rust maupun binary Laras sebelumnya, compiler C membangun snapshot menjadi seed, seed membangun compiler native, lalu compiler native mengulang build. Jalankan contoh produk dan cocokkan hasil tahap native yang setara dengan jalur v0.12. Catat toolchain C dan alat sistem yang tetap diperlukan. Jalur ini membuktikan kemampuan rebuild dalam lingkungan tersebut. Kepercayaan independen terhadap seed adalah klaim terpisah.
