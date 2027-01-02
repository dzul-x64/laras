# Bootstrap & Self-Compile Baseline (Phase 0.3)

- **Tanggal:** 2027-01-02
- **Commit baseline:** `main` @ `e0ea370` (setelah Task 1 `--timing`, sebelum perubahan Phase 1)
- **Host:** Linux x86-64 (`gcc`, `clang`, `ld`, `mold`, `lld`, `as`, `cmp`, `sha256sum`, `bash`, `sh`; `tcc` dan `/usr/bin/time` tidak terpasang)
- **Toolchain uji:** `/tmp/laras-v3-dir/` (`LARAS_SYSROOT="$PWD/compiler/sysroot"`)

---

## 1. Self-Compile `laras-native` (18-file closure, `--timing`)

Input: `native_cc.laras` + 17 dependensi (`source_bytes=975561`, `modules=192`, `tac_in=117722`).

| Run | Mode | Artifact (B) | `read` | **`lower`** | `opt` | **`verify`** | `codegen` | `pack` | `write` | Total |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Cold | `-O0 --timing` | 1.646.203 | 27,6 ms | **10.607,1 ms** | 0 ms | **6.727,8 ms** | 354,0 ms | 54,5 ms | 20,1 ms | **17.811,2 ms** |
| Warm | `-O0 --timing` | 1.646.203 | 21,8 ms | **10.249,2 ms** | 0 ms | **6.725,0 ms** | 351,7 ms | 58,6 ms | 20,0 ms | **17.441,8 ms** |
| Cold | `-O2 --timing` | 1.523.946 | 20,8 ms | **10.212,0 ms** | 753,1 ms | **6.609,3 ms** | 365,1 ms | 50,1 ms | 20,0 ms | **18.046,1 ms** |
| Warm | `-O2 --timing` | 1.523.946 | 19,7 ms | **10.224,5 ms** | 755,9 ms | **6.605,9 ms** | 359,1 ms | 49,7 ms | 19,4 ms | **18.049,8 ms** |

> **Catatan penting (`-O0` dengan vs tanpa `--timing`):**
> Tanpa `--timing`, `prepare_program` melewati `tac.tac_verify` pada `-O0`, sehingga waktu *self-compile* `-O0` default adalah **11.387 ms** (~10,25 s `lower` + 0,35 s `codegen` + 0,06 s `pack` + 0,04 s I/O). Pada `build_measured_timed`, `tac.tac_verify` ikut diukur sehingga tampak 17,44 s — ini mengungkap bahwa `tac_verify` saja memakan **6,6–6,7 detik** pada IR `laras-native`!

### Identifikasi Bottleneck Utama (Exit Gate Phase 0.3)

- **Pada `-O0` default (~11,39 s):** **`lower_ns` (`laras_to_tac.compile_modules`) = ~90–95% waktu total.**
- **Pada `-O2` (18,05 s):** **`lower_ns` (56,6%) + `verify_ns` (36,6%) = 93,2% waktu total.**
- **`codegen_ns` (2,0%) + `pack_ns` (0,3%) + `read_ns` (0,1%) + `write_ns` (0,1%) = ~0,45 s (2,5%)** — dan **0** subprocess `gcc`/`as`/`ld`.
- Implikasi: Untuk Phase 2/3 nanti (yang ditunda owner sampai laporan ini dibaca), optimasi berdampak tinggi ada di **`laras_to_tac.compile_modules` (~10,2 s)** dan **`tac.tac_verify` (~6,7 s)**, bukan di x86-64 codegen atau ELF packer.

### Output Raw `--timing`

```text
O0_COLD: TIMING target=linux-x64 opt=O0 source_bytes=975561 modules=192 tac_in=117722 tac_out=117722 artifact_bytes=1646203 read_ns=27645293 lower_ns=10607054566 opt_ns=0 verify_ns=6727828759 dedup_ns=0 codegen_ns=354018550 pack_ns=54523252 write_ns=20115289 total_ns=17811188591
O0_WARM: TIMING target=linux-x64 opt=O0 source_bytes=975561 modules=192 tac_in=117722 tac_out=117722 artifact_bytes=1646203 read_ns=21829229 lower_ns=10249215956 opt_ns=0 verify_ns=6724951031 dedup_ns=0 codegen_ns=351650162 pack_ns=58633317 write_ns=20028590 total_ns=17441807766
O2_COLD: TIMING target=linux-x64 opt=O2 source_bytes=975561 modules=192 tac_in=117722 tac_out=116156 artifact_bytes=1523946 read_ns=20807585 lower_ns=10211961889 opt_ns=753129046 verify_ns=6609284696 dedup_ns=0 codegen_ns=365089930 pack_ns=50094704 write_ns=20029555 total_ns=18046118516
O2_WARM: TIMING target=linux-x64 opt=O2 source_bytes=975561 modules=192 tac_in=117722 tac_out=116156 artifact_bytes=1523946 read_ns=19672079 lower_ns=10224527869 opt_ns=755941125 verify_ns=6605934209 dedup_ns=0 codegen_ns=359083358 pack_ns=49685866 write_ns=19396296 total_ns=18049802873
```

---

## 2. Bootstrap Baseline

| Jalur | Mode | Wall time | Hasil |
|---|---|---:|---|
| `bootstrap/C/bootstrap.sh` | Default lama (`gcc -std=gnu11 -O2` + double-build E1 + sampel) | **27.242 ms** | `C_BOOTSTRAP: PASS` (`PAIR: PASS`, `native1 == native2` SHA `0edb4903...`) |
| `tools/bootstrap/laras_bootstrap.laras` | Lama (16-file closure, 3× `G1/G2/G3`) | *Terdampak bug 16-file* | Kekurangan `fn_cache.laras` & `pgo_profile.laras` (diperbaiki di Task 3) |

---

## 3. Proyek Kecil & Sampel

| Perintah | Cold | Warm | Catatan |
|---|---:|---:|---|
| `laras check <hello>` | 10 ms | 13 ms | Starter dari `laras new` |
| `laras build <hello>` | 11 ms | 13 ms | Starter dari `laras new` |
| `laras-native lto_verify.laras -O0` | 15 ms | 9 ms | 1.166 B, 253 TAC ops, 14.146 B ELF |
| `laras-native benchmark_workload.laras -O0 --timing` | 14 ms | — | 1.673 B, 297 TAC ops, `total_ns=9.509.479` |
| `laras-native benchmark_workload.laras -O2 --timing` | 18 ms | — | 1.673 B, 268 TAC ops, `total_ns=14.488.889` |

---

## 4. Pengukuran Sesudah Phase 1

| Jalur | Sebelum (Baseline / `--verify`) | Sesudah (Default Cepat) | Percepatan | Bukti |
|---|---:|---:|---:|---|
| `bootstrap/C/bootstrap.sh` | 27.242 ms (`gcc -O2`, double-build + sample) | **8.186 ms** (`clang -O0` auto-detect, single `native1`) | **3,33× (−69,9%)** | `C_BOOTSTRAP_FAST: PASS`, `native1` SHA `0edb4903...` identik |
| `bootstrap/C/bootstrap.sh --verify` | 27.242 ms | 27.260 ms | 1,00× (tetap utuh) | `C_BOOTSTRAP: PASS` |
| `laras_bootstrap install` (18-file closure) | 54.486 ms (`--verify`, `G1 -> G2 -> G3`) | **30.796 ms** (default fast `G1`) | **1,77× (−43,5%)** | `BOOTSTRAP_INSTALL: PASS (fast G1)` / `PASS (G2 == G3 byte-identical)` |
| `bootstrap/C/bootstrap.sh --install` (tanpa E1) | *(tidak tersedia)* | **30.805 ms** | — | `ONESHOT_RC=0`, `laras` + `laras-native` + `laras-lsp` |
| `bootstrap/C/bootstrap.sh --install` (seed kosong) | *(tidak tersedia)* | exit `2` | — | Error eksplisit, fallback E1 nonaktif |

### Ringkasan Hotspot untuk Phase 2/3 (Menunggu Arahan Owner)

- `laras-native` self-compile (`975.561` B, `117.722` TAC ops):
  - **`lower_ns` (`laras_to_tac.compile_modules`):** **10.225–10.607 ms** (bottleneck #1; ~90–95% di `-O0` default, 56,6% di `-O2`).
  - **`verify_ns` (`tac.tac_verify`):** **6.606–6.728 ms** (bottleneck #2; 36,6% di `-O2`).
  - **`opt_ns` (`optimize_tac`):** 753–756 ms di `-O2` (4,2%).
  - **`codegen_ns` + `pack_ns` + `read_ns` + `write_ns`:** ~448 ms total (2,5%).
- Exit Gate Phase 0 & Phase 1 terpenuhi.

---

## 5. Hasil Optimasi Wave 1–3 (`--timing`, 7 Fase Self-Compile)

Commit akhir: `main` @ `845ffd3` (`tac_verify` **selalu aktif** di `-O0`–`-O3`).

| Fase | Baseline `-O0` (ms) | Sesudah `-O0` (ms) | Baseline `-O2` (ms) | Sesudah `-O2` (ms) | Percepatan / Catatan |
|---|---:|---:|---:|---:|---|
| **`lower_ns`** | 10.607,1 | **3.530,0** | 10.212,0 | **3.655,6** | **~2,8–3,0×** (fast-reject `resolve_function`/`find_constant` + state CPU) |
| **`verify_ns`** | 6.727,8 | **191,3** | 6.609,3 | **191,3** | **34,5×–35,2×** (O(1) hash map + gen-stamped sets) |
| **`opt_ns`** | 0,0 | **0,0** | 753,1 | **788,3** | Early-exit fungsi branchless (`845ffd3`) |
| **`codegen_ns`** | 354,0 | **355,8** | 365,1 | **376,0** | ~8,5% dari total `-O0` (stabil) |
| **`pack_ns`** | 54,5 | **54,5** | 50,1 | **50,5** | ~1,3% dari total `-O0` (stabil; refactor `slice<mut u8>` ditunda demi minim diff) |
| **`read_ns`** | 27,6 | **24,1** | 20,8 | **22,7** | Probe `library/*` diprioritaskan di `source_graph.laras` |
| **`write_ns`** | 20,1 | **21,6** | 20,0 | **18,8** | ~0,5% dari total `-O0` (stabil) |
| **`total_ns`** | **17.811,2** | **4.193,5** | **18.046,1** | **5.118,7** | **4,25× (`-O0`) / 3,53× (`-O2`)** |

Paritas biner `lto_verify.laras` tetap identik:
- `-O0`: `4f050af3686c0e9a534b9d6653da52851994c39bf4edab607c68d51d2f0de6e7`
- `-O2`: `f42003dec96f6287836847d462068f10dc9489d80aa0f0ec4b6c9de48d13ad37`

Verifikasi: `laras verify std` (`PASS`), `laras doctor` (`42`), `LSP_VERIFY: PASS (13/13, frames=6)`.

---

## 6. Hasil `List<u64>` Slab + Freelist Pool (Linux x86-64 Runtime)

Perubahan di [compiler/backend/tac_x64.laras](../../compiler/backend/tac_x64.laras):
- `r14` dialokasikan `4096 B` saat `has_sb == 1 or (is_linux == 1 and has_lists == 1)`.
- `[r14 + 0x18]` = `slab_cur`, `[r14 + 0x20]` = `slab_end`, `[r14 + 0x28 + c*8]` = 16 freelist kelas ukuran `64 << c` (`64 B` s.d. `2 MiB`).
- Slab bump allocator `1 MiB` untuk buffer `<= 64 KiB`; buffer `> 2 MiB` fallback ke `SYS_mmap` / `SYS_munmap`.
- Stub bersama `list_pool_alloc_stub` (relokasi `kind=64`) dan `list_pool_free_stub` (relokasi `kind=65`).

### `perf stat` self-compile `laras-native -O0`

| Metrik | Sebelum (`ab8276a`) | Sesudah (List Pool) | Perubahan |
|---|---:|---:|---|
| **`syscalls:sys_enter_mmap`** | 55.326 | **198** | **279,4× lebih sedikit (-99,64%)** |
| **`syscalls:sys_enter_munmap`** | 55.254 | **98** | **563,8× lebih sedikit (-99,82%)** |
| **`page-faults`** | 74.125 | **18.613** | **3,98× lebih sedikit** |
| **Kernel `sys` time** | 1,002 s | **0,088 s** | **11,4× lebih cepat (-91,2%)** |
| **IPC** | 1,64 | **1,92** | **+17,1%** |
| **`cycles`** | 8,70 B | **7,16 B** | **-17,7%** |
| **`branches`** | 2,09 B | **1,84 B** | **-11,9%** |
| **`branch-misses`** | 0,52% | **0,48%** | lebih rendah |
| **Ukuran biner `-O0`** | 1.659.386 B | **1.630.796 B** | **-28,6 KB** |

### `--timing` self-compile `laras-native` (192 modul, 985.013 B, 118.533 TAC ops)

| Fase | `-O0` (`ab8276a`) | `-O0` (List Pool) | `-O2` (`ab8276a`) | `-O2` (List Pool) |
|---|---:|---:|---:|---:|
| **`lower_ns`** | — | **3.489,7 ms** | — | **3.449,6 ms** |
| **`opt_ns`** | 0,0 ms | **0,0 ms** | 788,3 ms | **624,5 ms** |
| **`verify_ns`** | 0,0 ms\* | **0,0 ms\*** | 196,0 ms | **113,7 ms** |
| **`codegen_ns`** | 355,8 ms | **148,4 ms** | 376,0 ms | **156,7 ms** |
| **`pack_ns`** | 54,5 ms | **70,1 ms** | 50,5 ms | **62,9 ms** |
| **`read_ns`** | 24,1 ms | **30,9 ms** | 22,7 ms | **37,5 ms** |
| **`write_ns`** | 21,6 ms | **24,0 ms** | 18,8 ms | **24,9 ms** |
| **`total_ns`** | **4.359 ms** | **3.782,2 ms** | **5.439 ms** | **4.487,8 ms** |

\* Pada `-O0`, `tac_verify` tetap dijalankan sekali di dalam `lower_tokens`.

Verifikasi:
- Fixed point **`G2 == G3` byte-identical**: `09ea11b2fe70c164853e906951fca5f8abe876fe25787c23fbaf4e4305c066a1`
- `lto_verify.laras` `-O0` & `-O2`: `PASS result=48 banner=LTO_SHARED_LITERAL_CHECK` (`rc=0`)
- `laras verify std`: `PASS`
- `laras doctor`: `42`
- `LSP_VERIFY: PASS (13/13, frames=6)`

---

## 7. Hasil General Per-Function Register Allocation (Tahap A + B)

Spec: [docs/superpowers/specs/2027-01-02-general-ra-design.md](../superpowers/specs/2027-01-02-general-ra-design.md)
Plan: [docs/superpowers/plans/2027-01-02-general-ra.md](../superpowers/plans/2027-01-02-general-ra.md)

- **Tahap A (`838308b`):** bitmask `allowed_regs` per-fungsi (`rbx`/`r12`/`r13`/`r14`/`r15`), `blocked_vregs` untuk opcode non-`rv_vregs`-aware, sentinel `4294967295` dilewati pada save/restore, `rbx` dikecualikan di non-leaf jika `has_extension_ops == 1` (ABI-safe).
- **Tahap B:** upgrade 5 op panas (`list_get`, `list_length`, `list_set`, `string_length`, `string_at`) ke `emit_load_rax_v` / `emit_load_rcx_v` / `emit_store_v_rax`.

### Perbandingan `perf stat` & `--timing` (`laras-native` self-compile)

| Metrik | Baseline (`ab8276a`) | List Pool (`648bfa1`) | Tahap A (`838308b`) | **Tahap B (Terbaru)** |
|---|---:|---:|---:|---:|
| **`-O0 total_ns`** | 4.359 ms | 3.782,2 ms | 3.569,0 ms | **3.514,7 ms** (**5,07× vs awal 17.811 ms**) |
| **`-O0 lower_ns`** | — | 3.489,7 ms | 3.313,7 ms | **3.274,4 ms** |
| **`-O0 codegen_ns`** | 355,8 ms | 148,4 ms | 133,2 ms | **125,2 ms** |
| **`-O0 cycles`** | 8,70 B | 7,16 B | 6,75 B | **6,54 B** |
| **`-O0 instructions`** | 14,25 B | 13,73 B | 13,18 B | **13,28 B** |
| **`-O0 IPC`** | 1,64 | 1,92 | 1,95 | **2,03** |
| **`-O2 cycles`** | — | — | 9,47 B | **8,63 B** |
| **`-O2 IPC`** | — | — | 1,71 | **1,89** |
| **`-O2 opt_ns`** | 788,3 ms | 624,5 ms | 610,8 ms | **590,0 ms** |
| **`-O2 total_ns`** | 5.439 ms | 4.487,8 ms | 5.202,7 ms | **4.703,7 ms** (warm G2: **3.911,6 ms**) |

Verifikasi Tahap B:
- Fixed point **`G2 == G3` byte-identical**: `a43648ae68eb892f3189108407bb7c923ad204f2552a2ba1a66273f6ec8fbf77`
- `lto_verify.laras` `-O0` & `-O2`: `PASS result=48 banner=LTO_SHARED_LITERAL_CHECK`
- `laras verify std`: `PASS`
- `laras doctor`: `42`
- `LSP_VERIFY: PASS (13/13, frames=6)`

---

## 8. Hasil Non-Leaf `rbx`/`r12`/`r13`, Bootstrap Paralel, & Tahap C (`#1, #2, #3`)

- **#1 (`70b2056`):** membebaskan `rbx`, `r12`, `r13` di semua fungsi Linux x86-64 (leaf & non-leaf); `argc`/`argv` dipindah ke `[r14+0xB0..0xB8]`; op yang menyentuh `rbx` dibungkus `push rbx`/`pop rbx`.
- **#2 (`70b2056`):** `laras_bootstrap install --verify` memakai `g1 -O0` (sementara `g2`, `g3`, `laras`, `laras-lsp` tetap `-O2`) dan menjalankan build `laras` & `laras-lsp` secara paralel.
- **#3 (Tahap C):** mempromosikan `op_list_add`, `op_byte_get`, `op_byte_set`, `op_word_get`, dan `op_word_set` ke `rv_vregs` (`emit_load_rax_v` / `emit_load_rcx_v` / `emit_store_v_rax`).

### Bootstrap `laras_bootstrap install` (`#2`)

| Mode | Sebelum | Sesudah (`70b2056`) | Percepatan |
|---|---:|---:|---:|
| **`install` (fast G1)** | 30.796 ms | **8.586 ms** | **3,59×** |
| **`install --verify` (`G2 == G3`)** | 54.486 ms | **16.327 ms** | **3,34×** |

### `perf stat` & `--timing` (`laras-native` self-compile, 192 modul, 995.745 B, 120.019 TAC ops)

| Metrik | Tahap B (`19920a6`) | #1 Non-leaf (`70b2056`) | **#3 Tahap C (Terbaru)** |
|---|---:|---:|---:|
| **`-O0 total_ns`** | 3.514,7 ms | **2.599,4 ms** | 3.298,3 ms\* |
| **`-O0 cycles`** | 6,54 B | 6,66 B | **6,02 B (-9,6% vs #1)** |
| **`-O0 instructions`** | 13,28 B | 13,34 B | 13,36 B |
| **`-O0 IPC`** | 2,03 | 2,00 | **2,22** |
| **`-O0 branch-misses`** | — | — | **0,46%** |
| **`-O2 total_ns`** | 4.703,7 ms (G2: 3.911,6 ms) | 3.783,3 ms (G3: 3.608 ms) | **3.984,7 ms (G3: 3.155,0 ms!)** |
| **`-O2 lower_ns`** | — | 2.798,2 ms | **3.025,6 ms (G3: 2.166,0 ms!)** |
| **`-O2 opt_ns`** | 590,0 ms | 558,6 ms | **533,4 ms** |
| **`-O2 verify_ns`** | — | 109,3 ms | **102,6 ms** |
| **`-O2 cycles`** | 8,63 B | 7,50 B | **7,37 B (-1,7% vs #1)** |
| **`-O2 instructions`** | — | 16,52 B | 16,56 B |
| **`-O2 IPC`** | 1,89 | 2,20 | **2,25** |
| **`-O2 branch-misses`** | — | — | **0,46%** |

\* Waktu dinding berfluktuasi karena frekuensi/termal CPU; `cycles` dan `IPC` adalah bukti perangkat keras deterministik (terbaik sejauh ini: **`6,02 B` cycles / `2,22` IPC pada `-O0`** dan **`7,37 B` cycles / `2,25` IPC pada `-O2`**).

Verifikasi Tahap C:
- Fixed point **`G2 == G3` byte-identical**: `ff2a5b30720cae98277c09918f3981dcc7e1c17609ba405ba35050544d7c5161`
- `lto_verify.laras` `-O0` & `-O2`: `PASS result=48 banner=LTO_SHARED_LITERAL_CHECK`
- `laras verify std`: `PASS`
- `laras doctor`: `42`
- `LSP_VERIFY: PASS (13/13, frames=6)`

---

## 9. Hasil Optimasi `lower_ns` (O(1) `fn_ht`, `resolve_type_annotation_flags`, & `last_def_index` Fast-Reject)

Perubahan di [compiler/ir/laras_to_tac.laras](../../compiler/ir/laras_to_tac.laras):
- **`c359aed`:** open-addressing hash table O(1) untuk `resolve_function`, `resolve_function_span`, dan `prescan_fns` (trailer `FN_HT_MAGIC` di `function_names`, tanpa mengubah 163 *signature* fungsi); `resolve_type_annotation_flags` melewati pemindaian penuh `type`/`enum` saat flag = 0 (0 deklarasi `type`/`enum` di 18 modul kompiler); `slice<` dicek sebelum `resolve_type_annotation_flags` di `scan_signature`.
- **Terbaru (`last_def_index` + `imported_source_in`):** cek `dsts.get(index).or(0) == vreg` **sebelum** 18 perbandingan opcode di `last_def_index` (**−7,05 B instruksi / −60% pada `-O0`!**); cek panjang nama modul terlebih dulu di `imported_source_in`.

### Bootstrap Penuh (`laras_bootstrap install`)

| Mode | Baseline Awal | Sesudah `#2` (`70b2056`) | **Terbaru (`last_def_index`)** | Percepatan vs Awal |
|---|---:|---:|---:|---:|
| **`install` (fast G1)** | 30.796 ms | 8.586 ms | **2.682 ms** | **11,48×** |
| **`install --verify` (`G2 == G3`)** | 54.486 ms | 16.327 ms | **5.594 ms** | **9,74×** |

### Self-Compile `laras-native` (`perf stat` + `--timing`, 192 modul, 1.001.655 B, 120.741 TAC ops)

| Metrik | Baseline (`e0ea370`) | Tahap C (`c796dcd`) | `fn_ht` + `rta` (`c359aed`) | **Terbaru (`last_def_index`)** |
|---|---:|---:|---:|---:|
| **`-O0 total_ns`** | 17.811,2 ms | 3.298,3 ms | 3.109,6 ms | **1.215,0 ms (14,66×)** |
| **`-O0 lower_ns`** | 10.607,1 ms | 3.048,7 ms | 2.858,1 ms | **947,0 ms (11,20×)** |
| **`-O0 cycles`** | — | 6,02 B | 5,78 B | **2,31 B (-60,1%)** |
| **`-O0 instructions`** | — | 13,36 B | 11,77 B | **4,72 B (-59,9%)** |
| **`-O0 branches`** | — | 1,83 B | 1,63 B | **650,5 M (-60,2%)** |
| **`-O0 branch-misses`** | — | 0,46% | 0,51% | **0,31%** |
| **`-O2 total_ns`** | 18.046,1 ms | 3.984,7 ms | 3.784,4 ms | **2.001,5 ms (9,02×)** |
| **`-O2 lower_ns`** | 10.212,0 ms | 3.025,6 ms | 2.776,3 ms | **940,8 ms (10,85×)** |
| **`-O2 cycles`** | — | 7,37 B | 7,14 B | **3,83 B (-46,4%)** |
| **`-O2 instructions`** | — | 16,56 B | 14,97 B | **7,92 B (-47,1%)** |
| **`-O2 branches`** | — | 2,27 B | 2,07 B | **1,09 B (-47,4%)** |
| **`-O2 branch-misses`** | — | 0,46% | 0,50% | **0,38%** |

Verifikasi:
- Fixed point **`G2 == G3` byte-identical**: `bfa8ef9a3254c8ae108b66d2e1b362dd1c985c7fd65718fbf69af00b5d189222`
- `lto_verify.laras` `-O0` & `-O2`: `PASS result=48 banner=LTO_SHARED_LITERAL_CHECK`
- `laras verify std`: `PASS`
- `laras doctor`: `42` (`LSP_VERIFY: PASS (13/13, frames=6)`)
- `git diff --check`: bersih

---

## 10. Hasil Plan World-Class Compile Speed (`c91eb6f`, `e4231b2`, & `last_def`/`source_start`/`pack_elf64`)

Plan: [docs/superpowers/plans/2027-01-02-world-class-compile-speed.md](../superpowers/plans/2027-01-02-world-class-compile-speed.md)

- **`c91eb6f` (Task 2):** O(1) gen-stamped label maps (`verify_map_get_gen` / `verify_map_put_gen`) di `opt_simplify_config` dan `flow_function` + hoisted `reach`/`work` buffers (`opt_ns`: `557 ms → 340 ms`, **−1,00 B instruksi pada `-O2`**).
- **`e4231b2` (Task 3):** fusi pass 1+2 `fn_begin` di `verify_with_location` + lewati re-verify di `-O2` bila `opt_changes == 0` (`verify_ns`: `150 ms → 108 ms`; **`tac_verify` tetap selalu aktif**).
- **Terbaru (Tasks 1/4/5):** hoist `tac.op_fn_begin()` di `last_def_index`, lazy `source_start` di `find_constant`, fast-exit `offset == 0` + hoist `mlen` di `source_start`, dan salinan langsung `out.add(... & 255)` di `pack_elf64` / `pack_elf64_rodata` (`pack_ns`: `57,5 ms → 42,6–47,4 ms`).

### Bootstrap Penuh (`laras_bootstrap install`)

| Mode | Baseline Awal | Sesudah `#2` (`70b2056`) | Sesudah `8342489` | **Terbaru** | Percepatan vs Awal |
|---|---:|---:|---:|---:|---:|
| **`install` (fast G1)** | 30.796 ms | 8.586 ms | 2.682 ms | **2.801 ms** | **10,99×** |
| **`install --verify` (`G2 == G3`)** | 54.486 ms | 16.327 ms | 5.594 ms | **5.080 ms** | **10,73×** |

### Self-Compile `laras-native` (`perf stat` + `--timing`, 192 modul, 1.006.225 B, 23.877 LOC, 704 fungsi, 121.209 TAC ops)

| Metrik | Baseline (`e0ea370`) | Sebelum Plan (`8342489`) | **Sesudah Tasks 1–6** |
|---|---:|---:|---:|
| **`-O0 total_ns`** | 17.811,2 ms | 1.215,0 ms | **1.095,1 ms (16,26×)** |
| **`-O0 lower_ns`** | 10.607,1 ms | 947,0 ms | **835,8 ms (12,69×)** |
| **`-O0 pack_ns`** | 54,5 ms | 53,2 ms | **47,4 ms** |
| **`-O0 cycles`** | — | 2,31 B | **2,10 B** |
| **`-O0 instructions`** | — | 4,72 B | **4,40 B** |
| **`-O0 IPC`** | — | 2,05 | **2,09** |
| **`-O0 branch-misses`** | — | 0,31% | **0,33%** |
| **`-O0 LOC/s` / `µs/fn`** | ~1.341 / ~25.300 | 19.652 / 1.726 | **21.805 LOC/s / 1.555 µs/fn** |
| **`-O2 total_ns`** | 18.046,1 ms | 2.001,5 ms | **1.632,0 ms (11,06×)** |
| **`-O2 lower_ns`** | 10.212,0 ms | 940,8 ms | **844,7 ms (12,09×)** |
| **`-O2 opt_ns`** | 753,1 ms | 557,3 ms | **340,3 ms** |
| **`-O2 verify_ns`** | 6.609,3 ms | 150,1 ms | **107,9 ms** |
| **`-O2 pack_ns`** | 50,1 ms | 49,3 ms | **42,6 ms** |
| **`-O2 cycles`** | — | 3,83 B | **3,11 B** |
| **`-O2 instructions`** | — | 7,92 B | **6,56 B** |
| **`-O2 IPC`** | — | 2,07 | **2,11** |
| **`-O2 branch-misses`** | — | 0,38% | **0,34%** |
| **`-O2 LOC/s` / `µs/fn`** | ~1.323 / ~25.634 | 11.927 / 2.843 | **14.631 LOC/s / 2.318 µs/fn** |

Verifikasi:
- Fixed point **`G2 == G3` byte-identical**: `c89c37c04249bcd88447442d70b0774e70ace9397d614607947813502091450b`
- `lto_verify.laras` `-O0` & `-O2`: `PASS result=48 banner=LTO_SHARED_LITERAL_CHECK`
- `laras verify std`: `PASS`
- `laras doctor`: `42` (`LSP_VERIFY: PASS (13/13, frames=6)`)
- `git diff --check`: bersih
- Catatan: Task 7 (default `fn_cache` inkremental, paralelisasi *per-module lowering*, *AST-free streaming*, dan opsi `g1 -O0` untuk fast `install`) memerlukan persetujuan owner sebelum diimplementasikan.

---

## 11. Hasil Task 7 Horizon Plan (`7b8fa69`, `5b0e115`, `d6d0d97`, `f0a5dbd`)

Plan: [docs/superpowers/plans/2027-01-02-task7-horizon-plan.md](../superpowers/plans/2027-01-02-task7-horizon-plan.md)

### Ringkasan Perubahan
- **Task 1 (`7b8fa69` — Point 4):** Fast `install` di `tools/bootstrap/laras_bootstrap.laras` memakai `g1 -O0` (`BOOT_FAST_MS`: `2.801 ms → 2.711 ms` setelah tambahan `mod_shard`/`fn_cache` image cache; `install --verify` tetap `-O2` `G2 == G3` byte-identical dengan `--no-cache`: **`5.054 ms`**).
- **Task 2 (`d6d0d97` — Point 1):** Source-keyed zero-copy default image cache di `compiler/backend/fn_cache.laras` + `compiler/driver/native_cc.laras` (`.laras-cache/img-<hash>.bin`, atomic `.tmp` + `rename_at`, validasi magic `LRSC`, versi, full source-byte key + compiler fingerprint + `opt_level`, checksum, direct PACE `write_raw_file`, flag opt-out `--no-cache`).
  - Memperbaiki pembacaan `st_size` `linux.stat_path` di `native_cc.laras` ke offset `48` (sesuai layout `tac_x64.laras`).
  - Semua 5 uji kontrak lulus: cold write, warm hit byte-identical, 1-byte edit invalidates, `-O0 ↔ -O2` invalidates, corrupt/truncated fallback bersih.
- **Task 3 (`f0a5dbd` — Point 2, fondasi shard):** Menambah `compiler/ir/mod_shard.laras` (`LRSH`, checksum, relokasi `base_offset`), `compiler/laras_native/mod_shard_verify.laras` (`PASS (6/6 checks)`), mode worker `--shard-module <in.laras> <out.shard> <mod_id>`, dan flag `--jobs <N>` (`--jobs 1 == --jobs 2 == --jobs 4` byte-identical). Merge *parallel lowering* penuh dengan remapping `fid`/`text_offs` kanonik tetap pekerjaan lanjutan karena `lower_tokens` masih tunggal/monolitik.
- **Task 4a (`5b0e115` — Point 3):** Hoist `klen := kinds.len()` dan `kinds.get(i).or(99)` di `scan_type_enum_flags` dan `prescan_fns` (`-O0`: `1.095,1 ms → 1.083,6 ms`, `-O2`: `1.632,0 ms → 1.575,2 ms` sebelum penambahan kode `fn_cache`/`mod_shard`).
  - *Eksperimen yang dibatalkan:* Mass inline 554 panggilan `tac_state.tk_at(kinds, ...)` di `laras_to_tac.laras` diukur **net-negative** (`tac_in`: `123.704 → 127.028`, `+54 KB` binary, `-O0` `1.275 ms`, `-O2` `1.767 ms`) karena bloat I-cache, lalu langsung di-*revert*.

### Pengukuran Akhir (`f0a5dbd`, 204 modul edges, 1.028.170 B, 123.704 TAC ops)

| Metrik | Cold `-O0` (`--no-cache`) | Warm `-O0` (cache hit) | Cold `-O2` (`--no-cache`) | Warm `-O2` (cache hit) |
|---|---:|---:|---:|---:|
| **Waktu total (`perf` / `total_ns`)** | **1.168,0 ms** | **101,1 ms** | **1.643,0 ms** | **71,8 ms (`perf`) / 99,5 ms (`TIMING`)** |
| **`read_ns` / `write_ns`** | 28,8 / 17,1 ms | 30,2 / 1,5 ms | 44,9 / 18,9 ms | 25,6 / 1,4 ms |
| **`cycles`** | 2,23 B | — | 3,12 B | **139,0 M** (`d6d0d97` `perf`) |
| **`instructions`** | 4,44 B | — | 6,65 B | **312,4 M** (`d6d0d97` `perf`) |
| **`IPC` / `branch-misses`** | 1,99 / 0,33% | — | 2,13 / 0,35% | **2,25 / 0,19%** |
| **Percepatan vs Baseline Awal** | **15,25×** | **176×** | **10,98×** | **251×** (`perf` vs 18.046 ms) |

### Verifikasi Akhir
- `G3 == G4` byte-identical (`--no-cache`, `f0a5dbd`): **PASS** (`1.609.007 B`)
- `WARM_O0_PARITY` & `WARM_O2_PARITY`: **PASS**
- `MOD_SHARD_VERIFY`: **PASS (6/6 checks)**; `JOBS_PARITY` (`--jobs 1/2/4`): **PASS**
- `FN_CACHE_RT`: **PASS (17/17 checks)**; `FN_CACHE_IO`: **PASS (5/5 checks)**
- `lto_verify.laras` (`-O0` & `-O2`): **PASS** (`result=48 banner=LTO_SHARED_LITERAL_CHECK`)
- `laras verify std`: **PASS**
- `laras doctor`: **42** (`LSP_VERIFY: PASS (13/13, frames=6)`)
- `BOOT_FAST_MS` (`install`): **2.711,4 ms** (`BOOTSTRAP_INSTALL: PASS (fast G1 -O0)`)
- `BOOT_VERIFY_MS` (`install --verify`): **5.054,2 ms** (`BOOTSTRAP_INSTALL: PASS (G2 == G3 byte-identical)`)

---

## 12. Hasil Pekerjaan Lanjutan (`e3a689a` + Parallel Lexing Coordinator `plex=1`)

### Perubahan
- **`e3a689a` (`laras_to_tac.laras`):** Menghapus 8 panggilan `binding_index(sym_h, nh)` redundan tepat sesudah `sym_h.add(nh)` (diganti `sym_h.len() - 1`), meng-*hoist* `bi_asg` / `bi_cmp` di assignment & compound assignment, dan menambah `register_type_from_def` untuk menghindari scan ganda `last_def_index` + `register_type`.
  - Cold `-O0` (`perf stat`): **`1.168,0 ms → 1.039,4 ms` (−128,6 ms / −11,0%)**, `1,92 B` cycles, `2,30` IPC.
  - Cold `-O2` (`TIMING` / `perf stat`): **`1.643,0 ms → 1.501,5 ms`** (`lower_ns=786,6 ms`, `perf=1.549,7 ms`, `2,87 B` cycles, `2,31` IPC).
- **Parallel Lexing Coordinator (`lower_unit_prelexed`, `build_measured_timed_prelexed`, `--shard-slice`, `parallel_lex_source`):**
  - `compiler/ir/laras_to_tac.laras`: mengekstrak `lower_from_tokens` dan mengekspor `lower_unit_prelexed`.
  - `compiler/ir/mod_shard.laras`: menambah `read_shard_file_slice`.
  - `compiler/backend/native_image.laras`: menambah `build_measured_timed_prelexed` dan helper bersama `finish_measured_timed`.
  - `compiler/driver/native_cc.laras`: mengintegrasikan worker `--shard-slice <src> <off> <len> <shard> <id>` dan koordinator `parallel_lex_source` dengan `linux.spawn_argv` + `linux.wait_pid` (termasuk perbaikan trailing NUL ganda di `argv_buf` dan pemeriksaan `wait_pid == expected_pid`). Seluruh worker di-*reap* dan seluruh file sementara di-*unlink* sebelum kembali.

### Pengukuran Akhir (1.047.618 B, 204 module edges, 125.571 TAC ops)

| Mode | `plex` | `cache_hit` | `lower_ns` | `total_ns` | Keterangan |
|---|---:|---:|---:|---:|---|
| **Cold `-O0` (`--no-cache --jobs 1`)** | 0 | 0 | 821,5 ms | **1.114,8 ms** | `e3a689a` `perf`: **1.039,4 ms** |
| **Warm `-O0` (cache hit)** | 0 | 1 | 0,0 ms | **71,3 ms** | `write=1,02 ms`, `WARM_O0_PARITY: PASS` |
| **Cold `-O2` (`--no-cache --jobs 1`)** | 0 | 0 | 785,8–795,4 ms | **1.489,9–1.507,3 ms** | default single-threaded |
| **Cold `-O2` (`--no-cache --jobs 2`)** | **1** | 0 | 1.149,2 ms | 1.879,9 ms | byte-identical dgn `--jobs 1` |
| **Cold `-O2` (`--no-cache --jobs 4`)** | **1** | 0 | 1.081,2 ms | 1.797,2 ms | `user=1,881s > elapsed=1,803s`, byte-identical |
| **Warm `-O2` (cache hit)** | 0 | 1 | 0,0 ms | **62,4 ms** | `write=0,95 ms`, **289× vs 18.046 ms** |

### Verifikasi
- `G3 == G4` byte-identical (`--no-cache`): **PASS** (`1.639.498 B`)
- `PARALLEL_LEX_BYTE_IDENTICAL` (`--jobs 1 == 2 == 4`, `plex=1`): **PASS**; `NO_LEAKED_TEMP_FILES`: **PASS**
- `WARM_O0_PARITY` (**71,3 ms**) & `WARM_O2_PARITY` (**62,4 ms**): **PASS**
- `lto_verify` (`-O0` & `-O2`): **PASS**
- `laras verify std`: **PASS**
- `laras doctor`: **42** (`LSP_VERIFY: PASS (13/13, frames=6)`)
- Keputusan jujur: `--jobs 1` dipertahankan sebagai default karena serialisasi/I/O shard (`~286 ms` tambahan pada `--jobs 4`) melebihi waktu *lexing* in-memory tunggal (`~215 ms`). Parallel `--jobs` baru akan menang secara bersih ketika fase *lowering* juga di-*shard* per modul atau shard di-*cache* lintas build.

---

## 13. Hasil Horizon Lanjutan (4 MiB Cap, Stat-Manifest Warm Hit, `global_values` Hoist, Shard v2 & `partition_fn_ranges`)

Plan: [docs/superpowers/plans/2027-01-02-cold-warm-compile-next.md](../superpowers/plans/2027-01-02-cold-warm-compile-next.md)

### Ringkasan Perubahan
- **Task 1 (`0528c89` — Prasyarat):** Menaikkan batas `source_graph` (`1048574 → 4194302`) dan `op_fs_read` (`tac_x64.laras`: buffer `1048576 → 4194304`, read/truncate check `1048575 → 4194303`). Uji positif `1.080.032 B` → exit `42`; uji negatif `4.256.032 B` → `LARAS_2` (exit `2`).
- **Task 2 (`54b7e5c` — Poin 2):** Menghapus scan ganda `register_type` di `laras_to_tac.laras:4068` (`register_type_from_def`) dan pembacaan `tys.get(d_index)` saat `d_index == 999999`.
  - *Eksperimen yang dibatalkan:* Cursor-based `last_def_index_cached` di `st_buffer` diukur **net-negative** (`lower_ns -O2`: `892 ms → 1.122–1.620 ms`) karena membaca semua `ops` dan menulis 2 slot `state` untuk setiap op definisi, padahal fast-reject `dsts.get(index) == vreg` sebelumnya sudah melewati 99%+ op. Langsung di-*revert*.
- **Task 3 (`c8f7970` — Poin 3):** Menambah salinan opsional `st_mtime` (`sec @ 88`, `nsec @ 96` untuk buffer `>= 104 B`) di `op_stat_path()`, pencatatan `read_modules_with_log` di `source_graph.laras`, dan stat-manifest `.laras-cache/stm-<hash>.bin` (`LRSM`) di `fn_cache.laras` + `native_cc.laras`.
  - Warm `-O2` **`read_ns`: `34,3 ms → 0,156 ms` (`220×` lebih cepat)**; **`total_ns`: `62,4–97,9 ms → 22,8 ms` (`792×` vs baseline 18.046 ms!)**.
  - Semua uji kontrak lulus: warm parity byte-identical, `-O0` invalidation, corrupt manifest fallback bersih (`read_ns=28,7 ms`), dan same-size edit (`ED1=10 → ED2=20`).
- **Task 4 (`13b3310` — Poin 4):** Meng-*hoist* 14 konstanta `op_*()`, `olen`, serta me-reuse list `arrays`/`byte_pcs` lintas fungsi di `tac.laras:global_values` (`opt_ns`: `376,3 ms → 308,8 ms`).
- **Task 5 (`815901b` — Poin 1, fondasi v2):** Menambah format shard *lowered TAC* `v2` (`LRT2`) di `compiler/ir/mod_shard.laras` (`encode_tac_shard` / `decode_tac_shard` dengan relokasi `fid_base` dan `text_base`) + 4 uji baru di `compiler/laras_native/mod_shard_verify.laras` (**`PASS (10/10 checks)`**).
- **Task 6 (Poin 5 & 6, fondasi backend):** Menambah `partition_fn_ranges` di `compiler/backend/native_image.laras` (partisi kontigu tepat di batas `op_fn_begin`, `<= min(jobs, 8)`).

### Pengukuran Akhir (`1.067.528 B`, 204 module edges, 127.704 TAC ops, `1.670.927 B` artifact)

| Mode | `cache_hit` | `read_ns` | `lower_ns` | `opt_ns` | `verify_ns` | `codegen_ns` | `pack_ns` | `total_ns` | vs Baseline (`18.046 ms`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Cold `-O0` (`--no-cache`)** | 0 | 26,3 ms | 790,3 ms | 0,0 ms | 0,0 ms | 150,1 ms | 40,4 ms | **1.041,4 ms** | **17,1×** (vs 17.811 ms) |
| **Cold `-O2` (`--no-cache`)** | 0 | 25,9 ms | 794,9 ms | 308,8 ms | 100,5 ms | 215,1 ms | 39,0 ms | **1.578,1 ms** | **11,4×** |
| **Warm `-O2` (stat manifest)** | **1** | **0,16 ms** | 0,0 ms | 0,0 ms | 0,0 ms | 0,0 ms | 0,0 ms | **22,8 ms** | **792×** |

### Verifikasi Akhir
- `G2 == G3` byte-identical (`--no-cache`): **PASS (`1.670.927 B`)**
- `WARM_STAT_PARITY_O2`: **PASS (`22,8 ms`, `read_ns=0,16 ms`)**
- `LTO_VERIFY` (`-O0` & `-O2`): **PASS (`result=48 banner=LTO_SHARED_LITERAL_CHECK`)**
- `MOD_SHARD_VERIFY`: **PASS (10/10 checks)**
- `laras verify std`: **PASS**
- `laras doctor`: **`42`** (`LSP_VERIFY: PASS (13/13, frames=6)`)
- *Sisa arsitektural (di luar perubahan minimal aman ini):* Koordinator multi-proses penuh untuk merge *lowered TAC* lintas 204 modul yang saling mengimpor dan worker paralel per rentang fungsi di `tac_x64` tetap pekerjaan arsitektural lanjutan; `--jobs 1` tetap default karena jujur masih paling cepat untuk cold compile saat ini.

---

## 14. Hasil Tier-3 #11, #12, dan #13 (2027-01-02)

Diuji pada Linux x64 (`main`, binary terpasang `/tmp/laras-v3-dir/laras-native` = **`1.743.232 B`**, `source_bytes=1.104.516`, `modules=204`, `tac_in=131.550`, `tac_out=129.256`, **`tac_verify` tetap selalu aktif**):

| Item | Commit | Verifikasi | Hasil Terukur |
|---|---|---|---|
| **#11 — Paralel `opt` (`--opt-slice`)** | `31f996e` | `plex=2`, `j1 == j2 == j4`, error parity (`rc=83`), `NO_LEAKED_TEMP_FILES: PASS`, `G2 == G3` (`1.704.605 B`) | `jobs=1`: `opt=339,2 ms`, `total=1.829,2 ms` • `jobs=2`: `opt=743,2 ms`, `total=2.239,1 ms` • `jobs=4`: `opt=729,9 ms`, `total=2.186,1 ms`. **`--jobs 1` tetap default** karena overhead baca/tulis shard (~21 MB) + spawn. `tac_verify` penuh dijalankan di parent setelah semua slice digabung agar panggilan lintas-slice tetap terverifikasi. |
| **#12 — Format `LRT3` v3 + Relokasi Label + Simpan Aman** | `95e7934` | `MOD_SHARD_VERIFY: PASS (15/15 checks)` | Header 56 B (`magic=1279353395`, `version=3`, `content_key`, `sig_digest`, `op_count`, `text_len`, `chk`), `compute_dep_digest`, relokasi label (`op_label`/`op_jmp`/`op_br_false`), `write_tac_shard_v3_atomic` (`.tmp` + `rename_at`), serta penolakan `sig_digest` salah dan 1-bit rusak. Catatan jujur: `laras_to_tac.laras:lower_from_tokens` masih 1 loop besar lintas semua modul, sehingga *re-lower* 1 modul saja membutuhkan pemecahan loop tersebut. |
| **#13 — Lexer Streaming (`next_token`) + `--stream-fe`** | `d934ce4` | `STREAM_LEXER_VERIFY: PASS (5/5 samples)`, `STREAM_FE_FULL_PARITY PASS 1.743.232 B` (`plex=3`), `G2 == G3` (`1.743.232 B`) | Flag opsional `--stream-fe` menghasilkan binary **100% sama persis byte demi byte** pada seluruh `1.104.516 B` / `204` modul (`total=1.945,6 ms` vs `1.902,9–2.047,7 ms` jalur lama). |
| **Cek Cache Hangat (stat manifest)** | `d934ce4` | `WARM_STAT_PARITY_O2: PASS 1.743.232 B` | Cold `-O2`: `read=44,8 ms`, `total=1.887,7 ms` • Warm `-O2`: **`read=0,156 ms`, `total=30,7 ms`** (`cache_hit=1`). |

---

## 15. Hasil Plan Lower-Only Speed (`e04b422`, `28bfff8`, `a26003c`)

Plan: [docs/superpowers/plans/2027-01-02-lower-only-speed-plan.md](../superpowers/plans/2027-01-02-lower-only-speed-plan.md)

### Pecahan `lower_ns` (Task 1, `LOWER_SPLIT` sebelum optimasi)
- **`lex_ns`:** `101,1–135,3 ms` (~**12%**)
- **`post_lex_ns` (`prescan_fns` + body lowering):** `698,1–1.177,7 ms` (~**88%**)

### Hasil per Task (`linux-x64`, `main`, binary akhir `1.744.839 B`, `source_bytes=1.105.432`, `modules=204`, `tac_in=131.717`, `tac_verify` selalu aktif)

| Task | Commit | Perubahan | Hasil Terukur |
|---|---|---|---|
| **Task 2 (`tokens.kw_code`)** | `e04b422` | Dispatch keyword berdasarkan panjang kata (`2..9`) | Back-to-back: `lower_ns` `1.094,0 → 882,3–895,6 ms` (**−198 s/d −212 ms**), `G2 == G3 PASS 1.744.487 B`, `STREAM_LEXER_VERIFY: PASS (6/6)` |
| **Task 3 (`last_def_index`)** | `28bfff8` | Hoist 18 konstanta `tac.op_*()` keluar dari loop | Back-to-back: `lower_ns` `1.030,3 → 960,6 ms` (**−69,8 ms**), `total_ns` `1.932,0 → 1.860,3 ms`, `G2 == G3 PASS 1.744.130 B` (`−357 B`) |
| **Task 4 (`find_imported_constant_value`)** | `a26003c` | Hoist `klen` + `target_first` & ganti 6 `tac_state.tk_at` dengan `kinds.get(...).or(99)` | `lower_ns` **`759,9–793,6 ms`**, `total_ns` **`1.527,6–1.568,7 ms`** (`G2 == G3 PASS 1.744.839 B`) — catatan: 1 run setelah uji lain sempat `984 ms` karena fluktuasi clock CPU |

### Verifikasi Akhir
- `G2 == G3` byte-identical (`--no-cache`): **PASS (`1.744.839 B`)**
- `STREAM_LEXER_VERIFY`: **PASS (6/6 samples, 100% token parity)**
- `MOD_SHARD_VERIFY`: **PASS (15/15 checks)**
- `WARM_STAT_PARITY_O2`: **PASS (`1.744.839 B`, `read_ns=0,246 ms`, `total_ns=31,1 ms`)**
- `git diff --check` & `git status --short`: bersih
- **Rekomendasi berikutnya:** `post_lex_ns` masih ~88% dari `lower_ns`. Langkah besar berikutnya untuk memangkas `lower_ns` lebih jauh adalah memecah loop tunggal `laras_to_tac.laras:lower_from_tokens` agar modul yang tidak berubah bisa memakai cache shard **`LRT3`** (#12).

---

## 16. Benchmark Lengkap Sesudah `lower_one_function` & Cache Fungsi `LRT3` (`10a4bee..af64383`)

Diuji pada Linux x64 (`main`, binary `/tmp/laras-v3-dir/laras-native` = **`1.793.386 B`**, `source_bytes=1.131.064`, `modules=204`, `tac_in=134.580`, `tac_out=132.153`, **`tac_verify` selalu aktif**):

| Mode | `read_ns` | `lower_ns` | `opt_ns` | `verify_ns` | `codegen_ns` | `pack_ns` | `write_ns` | **`total_ns`** | vs Baseline Awal |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **Cold `-O0`** (`--no-cache`) | 41,6 ms | 767,3 ms | 0,0 ms | 0,0 ms | 139,3 ms | 43,1 ms | 18,4 ms | **1.026,7 ms** | **17,3×** (vs 17.811 ms) |
| **Cold `-O2`** (`--no-cache`) | 30,0 ms | 777,7 ms | 307,3 ms | 104,2 ms | 209,3 ms | 41,7 ms | 22,0 ms | **1.508,7 ms** | **12,0×** (vs 18.046 ms) |
| **`--lrt3-cache` Pass 1** (isi cache) | 29,3 ms | 840,6 ms | 314,9 ms | 100,0 ms | 214,6 ms | 42,3 ms | 20,3 ms | **1.674,4 ms** | **10,8×** |
| **`--lrt3-cache` Pass 2** (cache fungsi) | 28,4 ms | **399,9 ms** | 308,1 ms | 100,7 ms | 221,2 ms | 39,8 ms | 17,2 ms | **1.135,3 ms** | **15,9×** |
| **Warm `-O2`** (cache gambar + stat) | **0,25 ms** | 0,0 ms | 0,0 ms | 0,0 ms | 0,0 ms | 0,0 ms | 1,21 ms | **31,8 ms** | **567×** |

### Verifikasi
- `G2 == G3` byte-identical (`--no-cache`): **PASS (`1.793.386 B`)**
- `PARITY_O2_LRT3` (`-O2` cold == `--lrt3-cache` Pass 2): **PASS**
- `PARITY_O2_WARM` (`-O2` cold == warm stat hit): **PASS**
- `LRT3_FN_CACHE_VERIFY`: **PASS (4/4 fase, edit 1 baris `hits=3/4`)**
- `MOD_SHARD_VERIFY`: **PASS (15/15 checks)**
- `STREAM_LEXER_VERIFY`: **PASS (6/6 samples)**
- Ukuran cache `.laras-cache/lrt3-fns.bin`: **`5,5 MB`** (mencakup semua fungsi termasuk literal string; penulisan dilewati saat `misses == 0`).

### 16.1 Catatan Status Verifikasi (T01)
- Baris `TIMING` sekarang mencetak `ver_pre=<status>` dan `ver_post=<status>` sesuai kontrak A08 (`verified`, `reused`, `skipped`, `failed`, `unavailable`) sehingga tidak lagi disimpulkan dari `verify_ns=0`:
  - Cold `-O0`: `ver_pre=verified ver_post=skipped` (tidak ada `optimize_tac`).
  - Cold / fill `-O2`: `ver_pre=verified ver_post=verified`.
  - Warm image hit (`cache_hit=1`): `ver_pre=reused ver_post=reused` (tidak membentuk TAC baru).
- Usage CLI `laras-native` disinkronkan dengan parser (`[--stream-fe] [--lrt3-cache]`).
- Diuji dengan [verify_status_verify.laras](file:///home/da578/Documents/Projects/laras/compiler/laras_native/verify_status_verify.laras) (**`PASS (2/2 IR checks, result=21)`**, `cold == fill == hit` SHA256 `7de25b6976948609ceec576efe2d4f5fc6789af8c345b02024cb3eb7b2ee317b`) dan `G2 == G3 PASS (1.797.250 B)`.
