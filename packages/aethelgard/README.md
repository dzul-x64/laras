# `packages/aethelgard/` — Native Laras LSM-Tree & MVCC Foundation

Grounded in `/home/da578/Documents/Projects/Rust/aethelgard/ARCHITECTURE.md` (Aethelgard crates: `aethelgard-types`, `aethelgard-mem`, `aethelgard-core/snapshot`).
Built strictly on PACE-backed `gpmdi` arenas (zero raw `linux.alloc`) with full descriptive naming.

- `aethelgard_types.laras` — `InternalKey` (user key + sequence number + `ValueKind`: `Put` / `Tombstone`) and MVCC snapshot visibility rule (`sequence <= snapshot_sequence`).
- `aethelgard_memtable.laras` — bounded append-only MemTable with latest-visible snapshot lookup and tombstone shadowing.
- `aethelgard_verify.laras` — verifies snapshot isolation, tombstone visibility, and bounded capacity.
