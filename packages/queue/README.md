# `packages/queue/` — Bounded Message Queue Package

Optional message queue package kept **outside `library/std/`** using full descriptive naming and PACE-backed `gpmdi` arenas (zero raw `linux.alloc`), guarded by `concurrency_sync.Mutex`, and persisted via `library/std/wal.laras`.

```text
packages/queue/
├── queue_core.laras     # Bounded ring, exclusive lease/generation, idempotency, retry & DLQ
├── queue_wal.laras      # Checksummed WAL record framing & replay adapter (library/std/wal.laras)
├── queue_metrics.laras  # Bounded counters & Prometheus text formatter
└── queue_verify.laras   # Deterministic verification suite (FIFO, lease, retry, DLQ, WAL)
```

## Contracts

- **Explicit backpressure:** rejects pushes with `QUEUE_ERROR_FULL` when capacity is reached; never drops messages silently.
- **Idempotency:** rejects duplicate `idempotency_key` within the active bounded ring with `QUEUE_ERROR_DUPLICATE_IDEMPOTENCY`.
- **Lease safety:** every dequeue increments `lease_generation` and records `worker_identifier`; stale `acknowledge` or `reject` calls fail with `QUEUE_ERROR_LEASE_EXPIRED`.
- **Dead-letter isolation:** messages exceeding `maximum_attempts` transition cleanly to `STATE_DEAD_LETTER` and are retrievable via `drain_dead_letter_message`.
- **WAL honesty:** `queue_wal.laras` validates magic, version, and FNV-1a checksum on replay, rejecting truncated or tampered records explicitly without overwriting the source log.
