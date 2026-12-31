# `core`, `alloc`, and `std` Capability Snapshot (Domain 01)

> **Baseline:** `main` @ `ba468ec` (Void Linux x86-64).
> **Scope:** Read-only snapshot derived directly from `library/core/`, `library/alloc/`, and `library/std/` (no second semantic database). Reopen only when target versions, consumer contracts, or verified evidence change.

## Inventory Counts (Current Checkout)

| Layer | Path | `.laras` Modules | Role |
|---|---|---:|---|
| **`core`** | `library/core/` | 1 | `core.laras` — foundational freestanding primitives |
| **`alloc`** | `library/alloc/` | 4 | `pace.laras`, `gpmdi.laras`, `owned.laras`, `pace_coord.laras` — mandatory PACE/GPMDI ownership & allocation layer |
| **`std`** | `library/std/` | 91 | Collections, I/O, networking, crypto/TLS, SQL/WAL/B-tree, regex, JSON/CSV, `prop_test.laras`, `model_check.laras`, Wave 2–4 contracts (`contracts_core.laras`, `service_patterns.laras`, `interaction_science.laras`), domain helpers |

## Comparison Against Reference Contracts (C11 / Rust / Zig)

| Capability Area | Reference | Laras Placement | Status | Notes / Limits |
|---|---|---|---|---|
| Deterministic arena / ownership without GC | Rust `alloc` / Zig `Allocator` | `library/alloc/{pace,gpmdi,owned}.laras` | **Verified** | Mandatory layer; raw `linux.alloc(` prohibited without `allow: raw_alloc` |
| Core strings, slices, conversions, math | C11 `<stdint.h>` / Rust `core` | `library/core/core.laras`, `library/std/{str,slice,convert,math,num}.laras` | **Adopted** | `make_slice` stub in `compiler/laras_native/machine.laras` raises `LARAS_83` in standalone LSP |
| Collections (`List`, `Set`, `Map`) | Rust `std::collections` | `library/std/collections.laras` + compiler built-ins | **Verified** | Covered by `run_layers.laras` (35/35) |
| Deterministic property-based testing | Blood P1 / QuickCheck | `library/std/prop_test.laras` | **Verified** | Verified by `tools/harness/blood_verify.laras` (`BLOOD_VERIFY: 6/6`, shrink `106 -> 37`) |
| Bounded finite-state model checking | Blood P1 | `library/std/model_check.laras` | **Verified** | Verified by `tools/harness/blood_verify.laras` (`OK`, `VIOLATION`, `INCONCLUSIVE`) |
| OS threads & synchronization | C11 `<threads.h>` / Rust `std::thread` | `library/std/{thread,sync,conc}.laras` | **Partial** | Raw user-space `linux.syscall_raw` intentionally gated (`LARAS_83`) |
| Filesystem / Path / Process | Rust `std::fs` / `std::process` | `library/std/{os,path}.laras`, `compiler/sysroot/linux/linux.laras` | **Linux Verified** | `run_layers` & `laras_bootstrap` still route `PATH` commands via `/bin/sh -c` on `host_x64` |
| Networking / TLS / HTTP | Rust `std::net` + rustls | `library/std/{net,tcp,udp,http,tls_handshake}.laras`, `packages/security/` | **Linux Verified** | TLS 1.3 verified locally against OpenSSL (`ca1876f`) |
| Windows x64 native / NTFS | Win32 ABI | `compiler/backend/` | **BLOCKED** | Requires real Windows native host (`B11`/`B12`) |
| Android Bionic / APK | NDK r30 LTS, `minSdk 26` | `compiler/semantic/target_select.laras` | **Emulation Only** | `qemu-aarch64` exit `42`; physical device & `tinydroid` deferred |
| Wave 2 core contracts | C++, Swift, Ada/SPARK, Haskell, OCaml | `library/std/contracts_core.laras` | **Verified** | LIFO scope guard, bounded range, CoW buffer, checked bounded math, exhaustive variant match, effect subset (`WAVE2_CONTRACTS_VERIFY: 14/14`) |
| Wave 3 service contracts | Go, Erlang/Elixir, Kotlin, Java, C#, Python, D | `library/std/service_patterns.laras` | **Verified** | Bounded channel+timeout, supervision budget+idempotent replay, cancel scope, provider registry, bounded query pipeline, UTF-8/argv literal check, D contracts (`WAVE3_SERVICE_VERIFY: 13/13`) |
| Wave 4 interaction & science | Dart, JS/TS, Julia | `library/std/interaction_science.laras` | **Verified** | Pause/resume/cancel Stream, single-settlement Promise, runtime shape validator, multiple dispatch with ambiguity rejection, matmul shape check (`WAVE4_INTERACTION_VERIFY: 13/13`) |

## Clean-User Product Journey Verification

Executed in a disposable temp directory on Void Linux x86-64:

```sh
laras new hello_smoke && laras check hello_smoke && laras build hello_smoke hello_smoke/hello_smoke && ./hello_smoke/hello_smoke
```

- Observed: `CHECK: OK`, stdout `Hello, Laras!`, **`PRODUCT_JOURNEY: PASS`**.
