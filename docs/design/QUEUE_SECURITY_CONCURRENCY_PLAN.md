# Concurrency, Message Queue & Security Design Plan

> Status: **Active (Phase 1 implemented & verified)** · 2026-12-31
>
> Packages:
> - [`packages/concurrency/`](../../packages/concurrency/) — Linux x64 `clone`/`futex`, `Mutex`, `RwLock`, generation-checked handles, lazy `WorkerPool`
> - [`packages/queue/`](../../packages/queue/) — bounded in-memory ring + `Mutex` + exclusive leases + idempotency + retry/DLQ + checksummed WAL
> - [`packages/security/`](../../packages/security/) — auth wrapper, default-deny RBAC, bounded `Mutex`-guarded token bucket, defensive headers, constant-time CSRF, redaction, JSON audit log

## Compiler Atomic Lowering (`SeqCst` Default)
- `compiler/ir/tac.laras`: `op_atomic_load` (99), `op_atomic_store` (100), `op_atomic_fetch_add` (101), `op_atomic_cas` (102).
- `compiler/backend/tac_x64.laras`: native x86-64 `mov`+`mfence`, `xchg`, `lock xadd`, `lock cmpxchg`.
- `compiler/backend/tac_c11.laras`: `<stdatomic.h>` `memory_order_seq_cst` parity.

## Platform & Security Boundaries
- `compiler/sysroot/linux/linux.laras` is **untouched** to preserve `bootstrap/C/pair_pin.txt`; OS thread/futex syscalls are isolated in `packages/concurrency/linux_thread.laras`.
- Native Windows x64 (`CreateThread` / `WaitOnAddress` / `WaitForSingleObject`) is **not** claimed until built and executed on real Windows.
- `library/std/net_auth.laras` uses 64-bit keyed hash mixing, **not** production HMAC-SHA256 / Ed25519 / TLS 1.3.
