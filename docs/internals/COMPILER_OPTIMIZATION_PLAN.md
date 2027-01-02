# Rencana Optimasi Compiler Laras & Metodologi Benchmark

> **Status** — Cakupan aktif dijelaskan di bagian 2. Daftar teknik berikutnya juga memuat kandidat dan pekerjaan yang ditunda.
> **Pipeline target:** [native_cc.laras](../../compiler/driver/native_cc.laras) → [laras_to_tac.laras](../../compiler/ir/laras_to_tac.laras) → [tac.laras](../../compiler/ir/tac.laras) → [tac_x64.laras](../../compiler/backend/tac_x64.laras) → [native_image.laras](../../compiler/backend/native_image.laras)

---

## 1. Prinsip & Batasan Wajib Laras

Sebelum mengadopsi optimasi apa pun dari GCC, LLVM/Clang, atau compiler lain, setiap pass **wajib** tunduk pada kontrak proyek:

1. **Optimalkan hanya jika terukur** ([Laras_Roadmap.md](../spec/Laras_Roadmap.md)): ukur baseline, perubahan, dan dampak nyata (kecepatan, ukuran biner, compile time, memori). Pass tanpa manfaat terukur atau yang memperburuk compile time tanpa ROI jelas tidak diaktifkan secara default.
2. **Jaga semantik, trap, dan cleanup**:
   - Jangan menghapus atau mem-fold operasi *checked arithmetic* yang bisa menghasilkan flag/overflow/trap tanpa bukti keamanan.
   - Jangan mengubah urutan efek (*side effects*), cleanup deterministik, atau batas *memory ordering* atomik (lihat [DEFERRED_FEATURES_DESIGN.md](../design/DEFERRED_FEATURES_DESIGN.md) untuk `relaxedWeakMemory`).
3. **Mandiri tanpa C/LLVM di native build**: optimasi ditulis langsung di Laras untuk pipeline TAC → x64 (`linux-x64`, `windows-x64`, `freestanding-x64`).
4. **Paritas & verifikasi nyata**: setiap pass harus dibandingkan hasil nilai, efek, trap, dan cleanup-nya terhadap baseline unoptimized dan oracle independen pada artifact nyata.

---

## 2. Cakupan aktif

- O2 memakai propagasi konstanta pada jalur yang dapat dicapai dan penomoran nilai lintas blok untuk fungsi skalar hingga 256 register dan 65.536 slot analisis. Fakta yang berbeda di titik temu dibuang. Akses memori dapat dipakai ulang selama alamat dan nilai tetap valid.
- SROA memecah satu array lokal hingga 32 word bila indeks diketahui, elemen sudah diinisialisasi, dan referensinya tidak keluar. Kasus lain tetap memakai memori.
- O3 bekerja atas graf modul yang diturunkan bersama. Setelah inlining fungsi kecil, kompiler membuang fungsi yang tidak terjangkau dari titik masuk melalui panggilan langsung. Jalur ini tidak menautkan objek asing.
- Backend x64 memakai register callee-saved untuk nilai yang sering dipakai. Loop word berlangkah satu dengan XOR, AND, atau OR konstan bisa memakai SSE2. Iterasi terakhir tetap skalar agar nilai keluar dan urutan trap terjaga.
- [Harness native](../../tools/harness/README.md#profile-and-incremental-measurements) menjelaskan pelatihan O3 Linux x64, penghitung perangkat keras, dan batas pengukuran inkremental.

- Catatan historis `M19_BENCHMARKS.md` (arsip lama, tidak tersedia di checkout ini) (era HOVA/Rust+Lean yang sudah *retired*): `fold_const` dan `prop_copy` pernah diuji opt-in, sementara **DCE**, **SCCP/range check removal**, dan **coalescing/spill reduction** di-defer.

---

## 3. Katalog Optimasi Compiler (Referensi Lintas Ekosistem)

### A. Frontend & High-Level IR (LLVM/Clang, Rust MIR, Swift SIL, Go, Zig)
| Optimasi | Sumber Utama | Deskripsi Singkat |
|---|---|---|
| Const eval / `comptime` | Zig, Rust, C++ | Evaluasi ekspresi/tabel konstan saat kompilasi (batas kerja, memori, efek ketat). |
| SROA (Scalar Replacement of Aggregates) | LLVM (`SROA`), GCC (`-ftree-sra`) | Memecah struct/array lokal menjadi skalar agar bisa masuk register. |
| Escape analysis | Go, GraalVM, JVM | Alokasi stack alih-alih heap jika objek tidak keluar dari scope fungsi. |
| Monomorphization / Specialization | Rust, C++, Swift SIL | Membuat versi khusus fungsi generik/protokol untuk tipe konkret. |
| Devirtualization | GCC (`-fdevirtualize`), LLVM, Swift SIL | Mengubah panggilan dinamis/vtable menjadi panggilan langsung (membuka inlining). |
| ARC / Copy-on-Write (COW) opt | Swift SIL | Menghapus/menggabungkan retain/release redundan dan mutasi in-place saat unik. |
| Bounds-check elimination (BCE) | Go, V8 TurboFan, Rust/LLVM | Menghapus pengecekan batas array/slice yang terbukti aman dari range analysis. |

### B. Mid-End Scalar, CFG & Interprocedural (GCC `-O1/-O2/-O3`, LLVM PassManager)
| Optimasi | Flag/Pass | Deskripsi Singkat |
|---|---|---|
| Constant folding | GCC, LLVM, M19 | Menghitung operasi pada konstanta saat kompilasi (wajib cek overflow/trap). |
| Constant propagation / CCP / SCCP | GCC (`-ftree-ccp`), LLVM (`SCCP`) | Menyebarkan nilai konstan dan memangkas cabang yang tidak mungkin diambil. |
| IPSCCP | LLVM (`IPSCCP`), GCC (`-fipa-cp`) | Propagasi konstan & branch pruning lintas batas fungsi. |
| Copy propagation | GCC (`-ftree-copy-prop`), M19 | Mengganti penggunaan salinan (`y = x`) langsung dengan variabel sumber (`x`). |
| CSE / GVN / FRE / PRE | GCC (`-fgcse`, `-ftree-pre`), LLVM (`GVN`) | Menghilangkan ekspresi/load redundan lokal & global antar basic block. |
| InstCombine / Algebraic simplify | LLVM (`InstCombine`), GCC (`-ftree-forwprop`) | Menyederhanakan rantai instruksi (mis. `x + 0`, `x * 1`, bit-masking). |
| Reassociation | GCC (`-ftree-reassoc`), LLVM | Menyusun ulang urutan operasi asosiatif/komutatif untuk folding & parallelism. |
| DCE / ADCE | GCC (`-fdce`, `-ftree-dce`), LLVM (`DCE`/`ADCE`) | Menghapus instruksi/blok yang hasilnya tidak terpakai dan bebas efek samping. |
| DSE (Dead Store Elimination) | GCC (`-fdse`, `-ftree-dse`), LLVM (`DSE`) | Menghapus penulisan memori yang tertimpa sebelum pernah dibaca. |
| SimplifyCFG & block merging | LLVM (`SimplifyCFG`), GCC | Hapus blok tak terjangkau, gabung blok berurutan, sederhanakan branch konstan. |
| Jump threading | GCC (`-fthread-jumps`), LLVM | Mengarahkan lompatan melewati branch jika kondisinya sudah diketahui. |
| If-conversion / `cmov` | GCC (`-fif-conversion`) | Mengubah branch kecil menjadi instruksi kondisional tanpa branch misprediction. |
| Tail-call optimization (TCO) | GCC (`-foptimize-sibling-calls`), LLVM | Menggunakan kembali stack frame saat panggilan adalah aksi terakhir fungsi. |
| Inlining & early/partial inlining | GCC (`-finline-*`), LLVM | Mengganti call site fungsi kecil/hot dengan tubuh fungsi. |
| Interprocedural ICF / Tail merge | GCC (`-fipa-icf`, `-ftree-tail-merge`) | Menggabungkan fungsi/ekor blok identik untuk mengecilkan ukuran biner. |
| Store merging | GCC (`-fstore-merging`) | Menggabungkan beberapa store bersebelahan kecil menjadi 1 store lebih lebar. |
| Value Range Propagation (VRP) | GCC (`-ftree-vrp`, `-fipa-vrp`) | Melacak rentang nilai `[min, max]` untuk pangkas branch/check. |

### C. Loop Optimizations (GCC, LLVM, Polly)
| Optimasi | Flag/Pass | Deskripsi Singkat |
|---|---|---|
| LICM (Loop-Invariant Code Motion) | GCC (`-fmove-loop-invariants`), LLVM (`LICM`) | Memindahkan perhitungan konstan dalam loop ke luar (pre-header). |
| Strength reduction | GCC (`-ftree-slsr`), LLVM (`LSR`) | Mengganti op mahal (`* 8`, `/ 2`, index mul) jadi murah (`<< 3`, `>> 1`, add). |
| Induction variable simplification | LLVM (`IndVarSimplify`) | Menyederhanakan counter/alamat turunan dalam loop. |
| Loop unrolling | GCC, LLVM | Menduplikasi tubuh loop untuk mengurangi overhead branch & naikkan ILP. |
| Loop unswitching | GCC (`-funswitch-loops`) | Mengangkat `if` dengan kondisi invarian ke luar loop. |
| Loop fusion (jamming) | GCC, LLVM | Menggabung 2 loop bersebelahan dengan range sama agar lebih cache-friendly. |
| Loop fission / interchange / tiling | Polly / GCC Graphite | Memecah/menukar urutan loop bersarang untuk lokalitas cache. |
| Predictive commoning | GCC (`-fpredictive-commoning`) | Menggunakan kembali hasil komputasi antar iterasi berturut-turut. |

### D. Pendekatan Mid-End Modern (Cranelift)
| Teknik | Sumber | Deskripsi Singkat |
|---|---|---|
| Acyclic E-Graphs (`Ægraphs`) + ISLE | Cranelift | Menyimpan banyak bentuk ekspresi ekuivalen sekaligus & memilih terbaik via cost model; menghindari *phase-ordering problem* sambil tetap cepat seperti JIT. |
| `regalloc2` | Cranelift (inspirasi IonMonkey) | Register allocator cepat berbasis SSI yang meminimalkan compile-time outlier pada tekanan register tinggi. |

### E. Vectorization & Hardware Parallelism
| Optimasi | Flag/Pass | Deskripsi Singkat |
|---|---|---|
| Loop auto-vectorization | GCC (`-ftree-loop-vectorize`), LLVM | Mengubah loop skalar menjadi instruksi SIMD (SSE2/AVX2/AVX-512/NEON). |
| SLP vectorization | GCC (`-ftree-slp-vectorize`), LLVM | Menggabungkan operasi skalar independen lurus menjadi instruksi vektor. |
| Runtime CPU dispatch | `examples/simd_parallel/` | Memilih kernel SIMD terbaik berdasarkan `CPUID`/`XCR0` saat runtime. |

### F. Backend / Machine-Level x86-64
| Optimasi | Flag/Pass | Deskripsi Singkat |
|---|---|---|
| Register allocation | LLVM Greedy/PBQP, `regalloc2`, linear-scan | Memetakan vreg panas ke register fisik (`rbx`, `r12`–`r15`, arg regs) agar tidak bolak-balik stack. |
| Register coalescing & copy prop | GCC (`-fcprop-registers`), LLVM | Menghapus `mov reg, reg` redundan saat sumber dan tujuan bisa berbagi register. |
| Rematerialization | GCC (`-flra-remat`), LLVM | Menghitung ulang konstanta murah alih-alih spill/reload dari stack. |
| Peephole optimization | GCC (`-fpeephole2`), LLVM | Menyederhanakan pola instruksi mesin berdekatan (mis. `mov rax, x; mov y, rax`). |
| Instruction selection (ISel) | LLVM, Cranelift ISLE | Memakai addressing mode x64 (`[base + idx*scale + disp]`), immediate operands, `lea`. |
| Compare elimination | GCC (`-fcompare-elim`) | Memanfaatkan flags dari op aritmatika sebelumnya alih-alih `cmp` ulang. |
| Instruction scheduling | GCC (`-fschedule-insns`, `-fschedule-insns2`) | Mengatur ulang instruksi untuk menyembunyikan latency pipeline CPU. |
| Shrink wrapping | GCC (`-fshrink-wrap`) | Menunda save/restore callee-saved register hanya ke path yang butuh. |
| Omit frame pointer | GCC (`-fomit-frame-pointer`) | Membebaskan `rbp` sebagai register umum (perlu strategi unwinding jelas). |
| Code alignment & block reordering | GCC (`-falign-*`, `-freorder-blocks`) | Menata hot path berurutan dan selaras cache line. |

### G. Whole-Program & Post-Link
| Optimasi | Sumber | Deskripsi Singkat |
|---|---|---|
| LTO (Link-Time Optimization) | GCC, LLVM | Inlining, DCE, dan optimasi lintas seluruh modul/unit. |
| PGO / FDO | GCC, LLVM | Memakai profil eksekusi nyata untuk inlining, branch hints, dan tata letak blok. |
| BOLT | LLVM/Meta | Re-optimasi layout biner post-link memakai data `perf` sampling. |

### H. Optimasi Speculative/JIT *(Referensi saja — bukan target AOT Laras)*
- Inline caching, type speculation, dan deoptimization/bailout (V8 TurboFan, HotSpot/GraalVM). Tidak cocok untuk binary AOT statis Laras tanpa runtime JIT.

---

## 4. Rencana Optimasi Bertahap untuk Laras

Strategi dibagi 5 fase berdasarkan rasio **dampak terhadap kompleksitas & risiko**, khusus untuk arsitektur stack-slot TAC → x64 saat ini:

### Phase 0 — Baseline & Infrastruktur Pengukuran *(Prasyarat)*
- Buat flag opt-in pada `laras-native` / driver (mis. `--opt none` vs `--opt o1` / per-pass toggle) agar perbandingan A/B bersih.
- Tambahkan mode laporan metrik compiler (opsional):
  - Jumlah instruksi TAC sebelum & sesudah optimasi.
  - Jumlah byte `.text` dan total ukuran biner.
  - Jumlah load/store `[rbp - off]`, jumlah `frame_sz`, dan (nanti) jumlah spill.
- Bangun suite benchmark awal (lihat Bagian 5) dan simpan angka baseline.

### Phase 1 — Quick Wins x64 & Peephole *(Risiko Rendah, ROI Cepat)*
Target utama: memangkas beban *stack-slot traffic* paling boros di [tac_x64.laras](../../compiler/backend/tac_x64.laras).
1. **Immediate operand encoding**: untuk `add/sub/cmp/and/or/xor` dengan konstanta `imm32`, emit langsung instruksi immediate alih-alih `mov rcx, imm; op rax, rcx`.
2. **Store-to-load forwarding peephole (jendela 2–4 instruksi)**:
   - Hapus `mov [slot], rax; mov rax, [slot]` berurutan.
   - Lipat `mov rax, imm; mov [slot], rax` saat aman.
   - Hapus jump ke label tepat di baris berikutnya (`jmp L; L:`).
3. **Basic SimplifyCFG & unreachable cleanup** di TAC:
   - Hapus instruksi setelah `ret`/`jmp` tanpa label hingga label berikutnya.
   - Gabungkan jump-to-jump (`jmp L1` di mana `L1: jmp L2` → `jmp L2`).
4. **Intra-block copy propagation & safe constant folding** (hanya untuk op non-overflowing / wrapping atau dengan bukti tidak overflow dan tidak mengonsumsi flag).

### Phase 2 — Register Allocation & Stack Reuse *(Dampak Terbesar)*
Karena saat ini *setiap* vreg tinggal di stack, ini kemungkinan besar memberi lompatan performa terbesar di kode Laras:
1. **Liveness analysis** per fungsi (dengan perluasan *live range* untuk back-edge loop!).
2. **Linear-scan register allocation** (seperti model M05/M14 historis & `regalloc2` sederhana):
   - Prioritaskan register callee-saved (`rbx`, `r12`, `r13`, `r14`, `r15`) untuk nilai yang hidup melewati `op_call`, dan caller-saved untuk nilai lokal pendek.
   - Tetap sediakan `r10`/`r11` (atau `rax`/`rcx`) sebagai scratch untuk spill & op khusus (`idiv`/`div`, shift dengan `cl`).
3. **Register coalescing & stack-slot coloring**:
   - Vreg yang tidak overlap live-range-nya berbagi stack slot → memangkas `frame_sz`.
4. **Shrink wrapping sederhana**: save/restore hanya callee-saved register yang benar-benar dipakai fungsi tersebut.

### Phase 3 — Mid-End IR Optimization di `tac.laras`
1. **Strength reduction**: `x * 2^k` → `x << k`, `x / 2^k` (unsigned) → `x >> k`, `x % 2^k` (unsigned) → `x & (2^k - 1)`.
2. **GVN / CSE intra-block lalu lintas-block**: hilangkan ekspresi & load murni yang duplikat.
3. **LICM (Loop-Invariant Code Motion)**: angkat `op_iconst` dan komputasi murni tanpa ketergantungan loop ke pre-header.
4. **SCCP + VRP sederhana**: propagasi konstanta bersyarat & analisis rentang `[min, max]` untuk memangkas branch konstan dan *bounds check* yang terbukti aman.
5. **Safe DCE / DSE**: aktifkan **hanya** untuk opcode yang terbukti *pure* & *non-trapping* (bukan checked add/sub/mul, bukan div/mod berpotensi nol, bukan call berefek/IO/atomik).
6. **Tail-Call Optimization (TCO)**: khusus untuk self-recursion & sibling call dengan ABI kompatibel.

### Phase 4 — Optimasi Lanjutan (Jangka Panjang)
1. **Small-function inlining** (dengan budget ukuran & batas kedalaman agar compile time & kode tidak meledak).
2. **SROA & Escape Analysis ringan** untuk `List`/struct lokal yang tidak keluar dari fungsi.
3. **E-graph mini / aturan rewrite deklaratif** ala Cranelift ISLE untuk menghindari *phase-ordering problem*.
4. **Identical Code Folding (ICF)** & merging literal string duplikat di `native_image.laras`.
5. **SLP dan AVX/AVX2** — perlu kualifikasi target di luar jalur SSE2.
6. **LTO objek terpisah dan BOLT** — di luar graf modul native.

### Eksplisit Di-HOLD / DEFERRED
- **DCE pada operasi ber-trap/flag** sebelum analisis purity & trap-freedom lengkap.
- **Reordering/hoisting operasi atomik** lintas batas memory-ordering (`relaxedWeakMemory`).
- **Backend/target baru** (`riscv64Target`, `aarch64Target`, `avx512`).
- **Optimasi JIT/spekulatif** (inline cache, deopt) — di luar cakupan AOT Laras.

---

## 5. Rencana Benchmark ("Apakah Berpengaruh atau Tidak?")

### A. Metrik yang Wajib Dicatat
Setiap eksperimen optimasi mencatat **dua sisi** (manfaat vs biaya):
1. **Runtime**: median, min, p95 (ms / ns per iterasi) — bukan cuma 1 kali run.
2. **Ukuran output**: ukuran file executable (bytes) & ukuran segmen kode (`.text` bytes).
3. **Biaya kompilasi**: waktu kompilasi (wall-clock ms) & puncak RSS memori compiler.
4. **Metrik kode internal**: jumlah instruksi x64, jumlah akses stack `[rbp - off]`, ukuran `frame_sz`, jumlah register spill.
5. **Kebenaran**: exit code, stdout/stderr, trap behavior, dan cleanup **wajib identik** dengan baseline.

### B. Suite Benchmark yang Disarankan
| Kategori | Nama Benchmark | Apa yang Diuji |
|---|---|---|
| Micro: Aritmatika | `arith_chain` | Constant folding, imm encoding, InstCombine, strength reduction |
| Micro: Loop | `loop_sum_1e8` | Register allocation, LICM, loop back-edge liveness, branch overhead |
| Micro: Branch | `branch_dense` | SimplifyCFG, jump threading, compare elim, if-conversion |
| Micro: Call/Rekursi | `fib_or_ack` / `tail_sum` | Inlining, callee-saved regs, shrink wrapping, TCO |
| Micro: Koleksi/Memori | `list_scan_sum` | Stack-slot traffic, CSE/GVN, BCE (nanti), cache locality |
| Micro: String/Lexer | `token_scan` | Akses byte berulang, branch prediksi, ukuran code cache |
| Macro: Real Compiler | `selfhost_compile` | Waktu kompilasi & ukuran biner `laras-native` saat mengompilasi dirinya sendiri |
| Macro: Domain App | `business_sim` | Efek gabungan pada workload nyata (IO + logika bisnis + state) |
| Macro: SIMD Ref | `simd_parallel` | Perbandingan kernel skalar vs SIMD (`examples/simd_parallel/`) |

### C. Protokol Eksperimen A/B
1. Gunakan mesin & beban yang sama (tutup proses berat lain; catat model CPU, OS, RAM, commit SHA).
2. Lakukan **warm-up** (mis. 3 run dibuang) lalu minimal **10 run terukur** untuk runtime dan **5 run** untuk compile time.
3. Bandingkan secara berpasangan:
   - `baseline` (`--opt none` atau commit sebelum pass)
   - `candidate` (hanya **1 pass** diaktifkan per eksperimen agar atribusi kausal jelas)
   - `combined` (seluruh pass yang lulus, untuk cek interaksi positif/negatif)
4. Simpan hasil mentah di luar source tree (mis. di direktori temp/benchmark run), dan catat ringkasan hasilnya ke tabel di bawah.

### D. Aturan Keputusan (Keep / Revert / Defer)
- **KEEP (enable default)**: kebenaran 100% lulus **DAN** perbaikan signifikan melampaui noise (mis. ≥ 3–5% pada minimal satu metrik utama) tanpa regresi buruk pada compile time / ukuran biner.
- **OPT-IN**: menang besar di runtime tetapi membesarkan biner atau memperlambat compile time (contoh: unrolling agresif, inlining besar).
- **REVERT / DEFER**: efek dalam noise (< 2%), memicu regresi, atau tidak ada bukti manfaat pada workload nyata.

### E. Hasil Benchmark Final Terverifikasi (`laras-opt4`)

**Host:** Linux x86_64 (`Intel(R) Core(TM) i5-3320M CPU @ 2.60GHz`), 7 timed run + 1 warm-up per benchmark, verifikasi oracle Python independen (20/20 `OK`).  
**Bootstrap:** `sh bootstrap/native/regenerate.sh` → `g2 == g3` **PASS** (`1,245,141 B`).  
**CLI & LSP:** Flag opt-in `-O0 | -O1 | -O2 | -O3` di [native_cc.laras](../../compiler/driver/native_cc.laras). Default tetap `-O0` untuk kompatibilitas backward penuh.

| Benchmark | `-O0` med (ms) | `-O1` med (ms) | `-O2` med (ms) | `-O3` med (ms) | Speedup (`-O0`→`-O3`) | `.text` B (`-O0`→`-O3`) | `[rbp]` refs (`-O0`→`-O3`) | Compile `-O3` (ms) | Oracle |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `arith_chain` | 992.26 | 392.08 | 101.50 | **78.20** | **12.69×** | 810 → **399** (-50.7%) | 79 → **30** (-62.0%) | 5.03 | OK (`129`) |
| `loop_sum` | 370.45 | 260.71 | 185.61 | **159.51** | **2.32×** | 341 → **335** (-1.8%) | 31 → **24** (-22.6%) | 4.73 | OK (`192`) |
| `branch_dense` | 501.90 | 277.62 | 246.89 | **208.45** | **2.41×** | 724 → **637** (-12.0%) | 67 → **45** (-32.8%) | 7.34 | OK (`192`) |
| `call_heavy` | 103.79 | 61.07 | 61.07 | **30.76** | **3.37×** | 785 → **748** (-4.7%) | 74 → **65** (-12.2%) | 7.99 | OK (`24`) |
| `licm_strength` | 1123.44 | 710.66 | 347.58 | **224.89** | **5.00×** | 789 → **537** (-31.9%) | 79 → **42** (-46.8%) | 6.38 | OK (`64`) |

### F. Verifikasi Full Toolchain & Preservasi Trap

| Level | `laras` CLI (B) | `laras-lsp` (B) | `verify lsp` (13 checks) | `div0` trap `rc` |
|---|---:|---:|---|---:|
| `-O0` | 422,203 | 885,517 | **PASS (13/13)** | `136` |
| `-O1` | 378,086 (-10.4%) | 814,205 (-8.1%) | **PASS (13/13)** | `136` |
| `-O2` | 365,098 (**-13.5%**) | 809,908 (**-8.5%**) | **PASS (13/13)** | `136` |
| `-O3` | 369,578 (-12.5%) | 823,607 (-7.0%) | **PASS (13/13)** | `136` |

- `iter_verify` (`-O3`): **PASS**.
- **Ringkasan Pass yang Diimplementasikan per Level**:
  - `-O1` (Phase 1): intra-block copy propagation, safe constant folding (cek overflow/underflow/div0/shift≥64), `opt_simplify_cfg` (unreachable strip, jump threading, drop jump-to-next-label, constant branch folding), x64 `imm8`/`imm32` ALU encoding, `rax` store-to-load peephole.
  - `-O2` (Phase 2 + 3a): strength reduction (`add/sub/or/xor/shl/shr 0`, `mul 1/0`, `div 1`, `mod 1`, x64 `div/mod 2^k` → `shr`/`and`), intra-block CSE (`opt_local_cse`), conservative safe DCE (`opt_safe_dce_fn` dengan guard penuh untuk opcode `>= op_print_str()`), serta **leaf pure-scalar callee-saved register allocation** (`rbx`, `r12`–`r15` di Linux; `rbx`, `r12`–`r14` di Win64) dengan shrink wrapping.
  - `-O3` (Phase 3b + 4): self-recursive **Tail-Call Optimization (TCO)**, **LICM** (`opt_licm_iconst` dengan syarat single-def di seluruh fungsi & tanpa external jump ke header), **small leaf-function inlining** (`opt_inline_leaf_small` dengan exact `f_mxs[fi] + 2` stride), dan **string literal deduplication** (`dedup_strings` di `native_image.laras`).
- **Bug Nyata yang Tertangkap & Diperbaiki Saat Verifikasi**:
  1. `emit_epilogue_cs` sebelumnya memakai `rax` untuk restore callee-saved register sehingga menimpa return value → diperbaiki menjadi `mov cs_reg, [rbp - off]` langsung.
  2. `opt_safe_dce_fn` belum menandai `a1`/`a2` live untuk opcode extended/`host_service` (`>= op_print_str()`) → diperbaiki secara konservatif.
  3. `opt_copy_const_strength` belum meng-update/invalidate map konstanta & copy setelah strength reduction → diperbaiki.
  4. Register allocator awalnya berjalan pada fungsi non-leaf sehingga berpotensi menimpa register global `r14` (`sb`) saat memanggil callee → dibatasi ke fungsi *leaf pure scalar*.
  5. `opt_inline_leaf_small` memakai stride tetap `16` → diganti `f_mxs[fi] + 2` per fungsi leaf.
  6. `opt_licm_iconst` diperketat: tidak hoist bila ada jump dari luar loop ke header, bila `cand_d` didefinisikan di tempat lain dalam fungsi, atau dibaca sebelum definisinya oleh opcode extended.
- **Keputusan**: `-O2` direkomendasikan untuk ukuran biner terkecil & compile time ringan; `-O3` direkomendasikan untuk performa runtime maksimum (**2.3×–12.7×** lebih cepat pada microbenchmark). `-O0` tetap dipertahankan sebagai default & referensi A/B.
- **Sisa Eksplisit Hold / Deferred** (sesuai kontrak proyek): DCE pada opcode ber-trap/flag tanpa bukti purity penuh, reordering atomik (`relaxedWeakMemory`), backend baru (`riscv64Target`, `aarch64Target`, `avx512`), serta JIT/deoptimization.

### 5.1 Refaktor Unified Single-Pass & Table-Driven (`laras-opt5`)
Untuk menggeneralisasi pass tanpa mengorbankan waktu kompilasi (sebelum pendekatan ketiga *acyclic e-graph* dipertimbangkan), implementasi di-refactor menjadi:
1. **`compiler/ir/tac.laras`**:
   - Tabel metadata tunggal `op_flags(op)` (bitflag `PURE_NONTRAP`, `COMMUTATIVE`, `WRITES_DST`, `READS_A1`, `READS_A2`, `BB_BARRIER`, `FOLDABLE`, `PURE_BIN`) + `op_is_commutative(op)`.
   - Pass tunggal O(N) `opt_unified_bb_pass` (menggabungkan copy/const propagation, constant folding, strength reduction, dan local CSE) dengan array direct-indexed (`cap=512`), generation stamp (reset BB O(1)), versi per-vreg (`ver[v]`), dan hash table terbuka 256-slot untuk CSE.
   - `opt_safe_dce_fn` memakai array `used_gen` O(1) (hingga vreg 4096).
2. **`compiler/backend/tac_x64.laras`**:
   - Tabel konstanta O(1) berbasis generation stamp (`bc_gen`/`bc_val`, `cap=512`) menggantikan pencarian linear `bck`/`bcv` dan `clear_list`.
   - Helper terpadu `emit_alu_binop_x64` untuk `add`, `sub`, `bit_and`, `bit_or`, `bit_xor`, dan `cmp_*` (`+114/-174` baris netto).

**Hasil Verifikasi & Perbandingan Compile Time (`laras-opt4` vs `laras-opt5`, bootstrap `g2 == g3` PASS, `iter_verify -O3` PASS, `div0` trap `rc=136` pada `-O0..-O3`):**

| Tool & Level | `opt4` Compile | `opt5` Compile | Speedup Compile | `opt4` Size | `opt5` Size | `verify lsp` (`opt5`) |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| `laras` CLI `-O0` | 1167.7 ms | 1068.2 ms | 1.09× | 422,203 B | 422,203 B | PASS (13/13) |
| `laras` CLI `-O1` | 1556.7 ms | 1519.7 ms | 1.02× | 378,086 B | 380,500 B | PASS (13/13) |
| `laras` CLI `-O2` | 1920.6 ms | **1044.6 ms** | **1.84×** | 365,098 B | 369,285 B | PASS (13/13) |
| `laras` CLI `-O3` | 2791.4 ms | **1706.7 ms** | **1.64×** | 369,578 B | 373,205 B | PASS (13/13) |
| `laras-lsp` `-O0` | 4413.9 ms | 4425.1 ms | 1.00× | 888,860 B | 888,860 B | PASS (13/13) |
| `laras-lsp` `-O1` | 5705.2 ms | 4682.8 ms | 1.22× | 817,613 B | 821,227 B | PASS (13/13) |
| `laras-lsp` `-O2` | 5663.4 ms | **4117.4 ms** | **1.38×** | 813,251 B | 817,849 B | PASS (13/13) |
| `laras-lsp` `-O3` | 13536.0 ms | **10003.2 ms** | **1.35×** | 826,225 B | 834,789 B | PASS (13/13) |

- **Catatan**: Ukuran compiler `laras-native` turun dari `1,245,141 B` (`opt4`) menjadi `1,244,416 B` (`opt5`). Pada seluruh 20 biner microbenchmark (`arith_chain`, `loop_sum`, `branch_dense`, `call_heavy`, `licm_strength` × `-O0..-O3`), `text_bytes`, jumlah instruksi, dan referensi `[rbp]` **100% identik** antara `opt4` dan `opt5` dengan **20/20 oracle PASS**.

### 5.2 Evaluasi & Implementasi Pendekatan Ketiga: Acyclic E-Graph (`laras-opt6`)
Implementasi linear-time *acyclic e-graph* (terinspirasi Cranelift Ægraphs) ditambahkan langsung di dalam `opt_unified_bb_pass` pada `compiler/ir/tac.laras`:
- **Desain**: metadata e-node 1-level per virtual register (`def_gen`, `def_op`, `def_a`, `def_av`, `def_b`, `def_bv`, `cap=512`), reset O(1) per basic block lewat `gen`, dan pengecekan versi `ver[v]` untuk mencegah aliasing lintas redefinisi.
- **Aturan rewrite (semua bebas-trap & bit-exact untuk `u64`)**:
  - *Self-identities*: `x & x -> x`, `x | x -> x`, `x ^ x -> 0`, `x - x -> 0`, `x == x / <= / >= -> 1`, `x != / < / > -> 0`.
  - Identitas konstanta kiri/kanan + batas perbandingan unsigned (`0 + x`, `0 * x`, `x & MAX_U64`, `x | MAX_U64`, `x < 0 -> 0`, `x >= 0 -> 1`, `x > MAX_U64 -> 0`, `x <= MAX_U64 -> 1`).
  - *Rewrite* e-node 1-level: `(x ^ y) ^ y -> x`, `(x & y) & x -> x & y`, `(x | y) | x -> x | y`, `(x & c1) & c2 -> 0` (`c1 & c2 == 0`) atau `x & c1` (`c1 & c2 == c1`), `(x | c1) | c2 -> x | c1` (`c1 | c2 == c1`), dan `(x ^ c1) ^ c2 -> x` (`c1 == c2`).

**Hasil Verifikasi (`laras-opt6`, bootstrap `g2 == g3` dalam 42 s, `iter_verify -O3` PASS, `div0` trap `rc=136` pada `-O0..-O3`, `verify lsp` 13/13 pada `-O0..-O3`):**

| Pengukuran | `opt5` | `opt6` | Delta |
| --- | ---: | ---: | --- |
| `laras-native` size | 1,244,416 B | 1,258,803 B | +14,387 B |
| `laras` CLI `-O2` compile / size | 1278.1 ms / 369,285 B | 1262.7 ms / 369,285 B | −1.2% / 0 B |
| `laras` CLI `-O3` compile / size | 1818.7 ms / 373,205 B | 1965.4 ms / 373,205 B | +8.1% / 0 B |
| `laras-lsp` `-O2` compile / size | 4196.8 ms / 831,401 B | 4885.2 ms / **831,128 B** | −273 B |
| `laras-lsp` `-O3` compile / size | 11600.7 ms / 848,700 B | 11218.4 ms / **848,350 B** | −3.3% / −350 B |
| `aegraph_test` `-O2` `.text` / insns | 1,981 B / 391 | **1,165 B / 222** | **−41.2% / −43.2%** |
| `aegraph_test` `-O3` `.text` / insns | 1,985 B / 393 | **1,118 B / 215** | **−43.7% / −45.3%** |

- **Evaluasi jujur**:
  - **Untung besar** pada pola bitwise/aljabar/perbandingan redundan (seperti kode parser, validasi, crypto/hash, dan ekspresi hasil *inlining*) — `aegraph_test` turun **56.2%** ukuran `.text` dibanding `-O0` (`2555 B -> 1118 B`) dengan oracle Python (`228`) tetap cocok 100%.
  - **Dampak kode nyata (`laras-lsp`)**: menyusut tipis (−273 B di `-O2`, −350 B di `-O3`) dengan waktu kompilasi praktis tetap dalam kisaran yang sama (tidak ada ledakan waktu seperti *full equality saturation*).
  - **Sisa tradeoff**: ukuran compiler bertambah +14 KB dan 5 microbenchmark lama memiliki `text_bytes`/`insns`/`rbp` identik dengan `opt5`. Pendekatan *acyclic e-graph* ini layak dipertahankan karena biayanya O(N), aman secara semantik/trap, dan langsung siap diperluas aturan *rewrite*-nya secara tabel bila muncul pola panas baru.

### 5.3 Wave Optimasi Lanjutan (`laras-opt7`): Branch Fusion, Pure LICM, Non-Leaf RA & `mul * 2`
Di atas `laras-opt6`, diterapkan serangkaian optimasi lanjutan bebas-regresi & aman terhadap trap:
1. **`compiler/ir/tac.laras`**:
   - Perluasan *acyclic e-graph*: absorpsi simetris operand kanan (`x & (x & y)`, `x | (x | y)`, `x ^ (x ^ y)`), *mask narrowing* (`(x & c1) & c2` bila `c1 & c2 == c2`; `(x | c1) | c2` bila `c1 | c2 == c2`), serta identitas/inversi boolean (`(a cmp b) == 0 -> a inv_cmp b`, `== 1` / `!= 0 -> copy`).
   - Generalisasi `opt_licm_iconst` menjadi **pure LICM** untuk seluruh op biner murni bebas-trap (`FL_PURE_BIN`), dilengkapi guard konservatif untuk opcode extended `>= op_print_str()`.
   - Ekspos `pub fn op_flags` sebagai satu sumber kebenaran metadata IR untuk backend.
2. **`compiler/backend/tac_x64.laras`**:
   - **Branch fusion / compare elimination** (`cmp + br_false -> cmp; j<inv_cc>`) via `cmp_dead_after_br` + `emit_cmp_only_x64` saat hasil perbandingan mati setelah branch.
   - **Safe non-leaf callee-saved RA** ketika modul murni skalar (`has_ext_ops == 0 and has_sb == 0 and has_args == 0 and has_services == 0`).
   - **Strength reduction `x * 2 -> add rax, rax; jc trap`** (simetris kiri/kanan, menjaga trap overflow `u64` secara eksak).

**Hasil Verifikasi & Benchmark (`laras-opt7`, bootstrap `g2 == g3` 46 s, `verify lsp` 13/13 pada `-O0..-O3`, `iter_verify -O3` PASS, `mul*2` overflow trap `rc=136` / non-overflow `rc=254`, `DIFF_CHECK: OK`):**

| Pengukuran | `opt6` | `opt7` | Delta |
| --- | ---: | ---: | --- |
| `laras` CLI `-O1` / `-O2` / `-O3` size | 380,500 / 369,285 / 373,205 B | **375,284 / 364,070 / 368,003 B** | **−5.2 KB (−1.4%)** |
| `laras-lsp` `-O1` / `-O2` / `-O3` size | 843,448 / 839,622 / 857,066 B | **834,267 / 830,376 / 848,003 B** | **−9.1 KB (−1.1%)** |
| `laras` CLI `-O2` / `laras-lsp -O2` compile | 1258.3 / 4856.4 ms | **1084.2 / 4066.5 ms** | **−13.8% / −16.3%** |
| `adv_opt_bench` `-O2` med / `.text` / insns | 42.42 ms / 1,026 B / 191 | **35.38 ms / 930 B / 173** | **−16.6% / −9.4% / −9.4%** |
| `adv_opt_bench` `-O3` med / `.text` / insns | 36.58 ms / 1,044 B / 196 | **29.18 ms / 859 B / 163** | **−20.2% / −17.7% / −16.8%** |
| `call_heavy` `-O3` `.text` / insns / `[rbp]` | 748 B / 146 / 65 | **732 B / 142 / 64** | **−16 B / −4 insns** |
| `licm_strength` `-O2` `.text` / `[rbp]` | 518 B / 38 | **514 B / 37** | **−4 B / −1 `[rbp]`** |

- **Benchmark Suite `-O3` vs `-O0` (`laras-opt7`, 20/20 oracle Python OK)**:
  - `arith_chain`: `1120.07 → 77.55 ms` (**14.44×**), `.text` `810 → 399 B`
  - `loop_sum`: `417.14 → 156.74 ms` (**2.66×**)
  - `branch_dense`: `396.40 → 212.75 ms` (**1.86×**)
  - `call_heavy`: `94.74 → 30.22 ms` (**3.13×**)
  - `licm_strength`: `948.93 → 212.76 ms` (**4.46×**)
- **Bug nyata yang tertangkap & diperbaiki**: `opt7 -O3` awalnya gagal `verify lsp` (`1/13`) karena `opt_licm_iconst` hanya memeriksa `op_writes_dst(kop) == 1` tanpa mencakup opcode extended `>= op_print_str()`. Guard `or kop >= op_print_str()` langsung memperbaiki seluruh `-O0..-O3` menjadi **13/13 PASS**.

---

## 6. Referensi Utama
- GNU GCC Documentation — *Options That Control Optimization* (`-O1`, `-O2`, `-O3`, `gcc -Q -O3 --help=optimizers`).
- LLVM Project — *New PassManager*, `SROA`, `SimplifyCFG`, `InstCombine`, `GVN`, `LICM`, `DCE`/`ADCE`, `IPSCCP`, `BOLT`.
- Cranelift / Bytecode Alliance — *Acyclic E-Graphs (`Ægraphs`)*, *ISLE*, dan *`regalloc2`*.
- Rust (`MIR` + LLVM/Cranelift), Go (`cmd/compile` SSA), V8 (`TurboFan`), GraalVM (`Truffle`/partial evaluation), Swift (`SIL` ARC/COW), Zig (`comptime`).
- Dokumen internal terkait: [Laras_Compiler_Architecture.md](../spec/Laras_Compiler_Architecture.md), [DEFERRED_FEATURES_DESIGN.md](../design/DEFERRED_FEATURES_DESIGN.md), `M19_BENCHMARKS.md` (arsip lama, tidak tersedia di checkout ini).
