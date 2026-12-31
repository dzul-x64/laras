# `packages/concurrency/` — Advanced Concurrency Package

Optional concurrency package kept **outside `library/std/`** using full descriptive naming and PACE-backed arenas (zero raw `linux.alloc` and zero edits to the pinned `compiler/sysroot/linux/linux.laras`).

```text
packages/concurrency/
├── linux_thread.laras        # Isolated Linux x64 clone (SYS 56) & futex (SYS 202) wrappers
├── concurrency_sync.laras    # Mutex, RwLock, generation-checked handles, deadlock/timeout guard
├── concurrency_pool.laras    # Lazy WorkerPool (zero sequential startup cost), TaskGroup, scheduler
└── concurrency_verify.laras  # Deterministic contract & lifecycle verification suite
```

## Contracts & Boundaries

- **Memory ordering:** TAC/x64/C11 atomic opcodes (`op_atomic_load`, `op_atomic_store`, `op_atomic_fetch_add`, `op_atomic_cas`) default to **sequential consistency (`SeqCst`)** per `docs/spec/Laras_Philosophy.md`.
- **M12 lazy startup:** `WorkerPool` does **not** spawn OS workers until the first task is submitted; sequential consumers pay zero worker startup cost.
- **M12 required cases:** generation-checked stale handle rejection, lease conflict rejection, queued task cancellation, and deterministic worker shutdown order.
- **Platform honesty:** Linux x64 (`clone` SYS 56, `futex` SYS 202) is the primary implemented target. Native Windows x64 (`CreateThread` / `WaitOnAddress` / `WaitForSingleObject`) is **not** claimed until built and executed on real Windows.
- **Trust pin preserved:** `compiler/sysroot/linux/linux.laras` is untouched; OS thread/futex syscalls are isolated in `linux_thread.laras`.
