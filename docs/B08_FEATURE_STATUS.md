# B08 Feature Status Matrix (Linux x64)

Status of each B08 Tier 2 and Tier 3 capability, its module, verifier, and honest scope boundary.

| Feature | Module | Verifier | Packaging | Status | Notes / Scope Boundary |
|---|---|---|---|---|---|
| JSON | `compiler/std/json.laras`, `data.laras` | `json_verify.laras`, `data_verify.laras` | `std` | VERIFIED | Pure Laras encoding/decoding + overflow/leading-zero guards |
| CSV | `compiler/std/csv.laras`, `data.laras` | `csv_verify.laras`, `data_verify.laras` | `std` | VERIFIED | Quoted fields, doubled quotes, LF/CRLF, unclosed quote rejection |
| TCP | `compiler/std/tcp.laras`, `net.laras` | `tcp_verify.laras`, `net_verify.laras` | `std` | VERIFIED | Blocking loopback IPv4 via Linux host ops; 2s poll timeout |
| UDP | `compiler/std/udp.laras` | `udp_verify.laras` | `std` | VERIFIED | Datagram framing & size limit (`UDP_MAX_DATAGRAM = 65535`) |
| HTTP client/server | `compiler/std/http.laras` | `http_verify.laras`, `tools/verify_http.py` | `std` | VERIFIED | Real loopback roundtrip + traversal 400 guard |
| URL | `compiler/std/url.laras` | `url_verify.laras` | `std` | VERIFIED | Percent-decoding + strict path guard |
| Encoding | `compiler/std/encoding.laras` | `encoding_verify.laras` | `std` | VERIFIED | Base64/hex roundtrip + malformed rejection |
| Regex | `compiler/std/regex.laras` | `regex_verify.laras` | `std` | VERIFIED | Bounded regex engine |
| Sync | `compiler/std/sync.laras` | `sync_verify.laras` | `std` | VERIFIED | Cooperative semaphore & `Once` contract |
| Thread | `compiler/std/thread.laras` | `thread_verify.laras` | `std` | VERIFIED | Cooperative worker lifecycle state machine; OS pthread spawn isolated to host adapter |
| Task & Channel | `compiler/std/conc.laras` | `conc_verify.laras` | `std` | VERIFIED | Cancellation token, task-group join, bounded FIFO channel |
| Config | `compiler/std/config.laras` | `config_verify.laras` | `std` | VERIFIED | Strict key/value parser + invalid syntax rejection |
| Decimal | `compiler/std/decimal.laras`, `data.laras` | `decimal_verify.laras`, `data_verify.laras` | `std` | VERIFIED | Exact integer-scaled decimal arithmetic |
| Money | `compiler/std/money.laras` | `money_verify.laras`, `money_numeric_verify.laras` | `std` | VERIFIED | Currency-safe exact arithmetic |
| Database / SQL / SQLite | `compiler/std/sql.laras` | `sql_verify.laras`, `tools/verify_sqlite.py` | `std` + host | VERIFIED | Identifier/quote validation + real SQLite reconcile, rollback, race test |
| TLS | `compiler/std/tls.laras` | `tls_verify.laras` | optional pkg contract | VERIFIED (framing) | TLS 1.2/1.3 record framing + downgrade/size rejection; real handshake requires external TLS provider (e.g., OpenSSL) |
| Compression | `compiler/std/compress.laras` | `compress_verify.laras` | `std` | VERIFIED | Framed RLE (`LRZ1`) roundtrip + magic/truncation/zero-run rejection |
| Archive | `compiler/std/archive.laras` | `archive_verify.laras` | `std` | VERIFIED | Deterministic archive entry (`LAR1`) + checksum + traversal rejection |
| Serialization | `compiler/std/serde.laras` | `serde_verify.laras` | `std` | VERIFIED | Tagged LE binary codec + tag/truncation/bool rejection |
| FFI | `compiler/std/ffi.laras` | `ffi_verify.laras` | `std` | VERIFIED | Explicit ABI/size/alignment validator + mismatch rejection |
| WASM | `compiler/std/wasm.laras` | `ml_wasm_verify.laras`, `tools/verify_wasm.py` | `std` | VERIFIED | Emits valid 90B WebAssembly v1 module; executed on `node` & `bun` (`45000, 42`) |
| SIMD | `compiler/std/simd.laras` | `simd_verify.laras` | `std` | VERIFIED | Portable 4-lane `u64` vector add/dot + checked overflow |
| Profiling | `compiler/std/profile.laras` | `profile_verify.laras` | `std` | VERIFIED | Monotonic span counters, max tracking, backwards-clock rejection |
