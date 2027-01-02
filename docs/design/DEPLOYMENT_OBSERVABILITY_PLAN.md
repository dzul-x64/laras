# Deployment & Observability Plan

> Status: **Active (Phase 1 MVP in progress)** · 2026-12-31
>
> Baseline references:
> - Web stack: [`packages/web/`](../../packages/web/)
> - Cloud deployment invariants (D11): [`examples/l3_data_infra/cloud/src/main.laras`](../../examples/l3_data_infra/cloud/src/main.laras)
> - Observability invariants (D12): [`examples/l3_data_infra/observability/src/main.laras`](../../examples/l3_data_infra/observability/src/main.laras)
> - Native database reference: **Aethelgard** (`/home/da578/Documents/Projects/Rust/aethelgard/`)

## 1. Scope & Deferred Tracks

| Track | Status | Notes |
|---|---|---|
| **Deployment & Observability (`packages/ops/`)** | **Active** | Preflight config, liveness/readiness probes, bounded Prometheus metrics, structured JSON logs, trace/build-ID linking |
| **Native Database (`aethelgard`)** | Reference mapped | Replaces earlier `larasdb` placeholder. Key architecture: ART MemTable + slab pools (`gpmdi`+`PACE`), MVCC snapshot isolation, segmented `.wal` (XXH3-64), WiscKey `.vlog` (blobs >= 4 KiB), two-level SSTables + `TableCache`, TinyLFU block cache, leveled compaction L0–L3, atomic `MANIFEST` rename |
| **Message Queue (`packages/queue/`)** | **Active** | Bounded ring, `Mutex`, exclusive lease/generation, idempotency, retry/DLQ, checksummed WAL |
| **Security (`packages/security/`)** | **Active** | Token auth wrapper, default-deny RBAC, bounded `Mutex` token bucket, CSRF/headers/redaction, JSON audit log |
| **Concurrency (`packages/concurrency/`)** | **Active** | `SeqCst` atomic TAC/x64/C11 opcodes, Linux x64 `clone`/`futex`, `Mutex`, `RwLock`, lazy `WorkerPool` |
| **TERSE** | Keep (deferred) | Governed by `Laras_Roadmap.md#terse` (Stages 1–3), independent of B12 and CVN |
| **Remaining Naming Audit** | **Done (`2b4bcd4`)** | 0 violations outside `bootstrap/`, `.github/laras-v01/frozen/`, `compiler/sysroot/linux/linux.laras` (`pair_pin.txt`), `machine.laras` intrinsics, `slice_len`, and CSS unit `rem` |

## 2. Architecture Principles

1. **Optional package boundary:** Lives under `packages/ops/`, never inside `library/std/`.
2. **Memory discipline:** Data structures use `gpmdi` backed by `PACE` (no raw `linux.alloc` without explicit `allow: raw_alloc`).
3. **Full descriptive naming:** Zero abbreviated segments in local variables, parameters, functions, and constants (enforced by `policy_check.laras` and `lsp_alloc.laras`).
4. **Single native binary:** Zero mandatory C toolchain, GC, or external observability agent.
5. **Bounded cost & truthful state:** Metrics enforce a hard cardinality cap (`OBS_ERROR_DROPPED`); unsampled spans are tagged `OBS_UNKNOWN`; stale build maps are rejected (`OBS_ERROR_STALE_MAP`).

## 3. Deployment Design (`packages/ops/`)

### 3.1 Release Layout
A release unit is a single deterministic directory:
- Native executable built with `laras build` embedding `build_id`
- Bundled static assets (`/styles.css`, `/bridge.js`, local Scalar `/api-docs/`, `/openapi.json`)
- Release metadata (`release.json`): `build_id`, target/ABI, port, memory budget, required environment variable names (never secret values)

### 3.2 Preflight & Typed Config (`config.laras`)
Before binding a socket, D11 preflight gates execute:
- `CLD_ERROR_CAP`: reject missing runtime/directory capability or invalid port (`0` or `> 65535`)
- `CLD_ERROR_SECRET`: reject embedded secret markers in configuration
- `CLD_ERROR_HEALTH`: mark unhealthy rollout for rollback to `previous_build_id`
- `build_id` pinning for consistent health and observability correlation

### 3.3 Probes & Reverse Cleanup
- `GET /health/live`: lightweight process liveness check (no disk I/O)
- `GET /health/ready`: readiness check reflecting server startup, recovery state, and `PACE` memory headroom (`200 OK` vs `503 Service Unavailable`)
- Graceful shutdown order: mark not-ready (`503`) → drain in-flight HTTP requests → flush & `fsync` storage (when Aethelgard is wired) → release handles and `gpmdi`/`PACE` arenas in reverse order

### 3.4 Rollout Targets
1. **Bare Linux x64:** `systemd` unit + preflight gate + JSON logs to `stdout`
2. **Minimal container:** `scratch`/distroless image with single native binary + persistent `DATA_DIR` volume
3. **TLS reverse proxy:** Caddy/Nginx template in front of HTTP/1.1 until native TLS security package is scheduled

## 4. Observability Design (`packages/ops/`)

### 4.1 Structured JSON Logging (`logger.laras`)
One JSON object per line to `stdout` containing `level`, `build_id`, `trace_id`, `span_id`, `event`, `method`, `path`, `status`, and `duration_us`. Sensitive values (`authorization`, `cookie`, `token`, `secret`) must be redacted.

### 4.2 Bounded Metrics (`metrics.laras`)
Prometheus/OpenMetrics text exposition on `GET /metrics` backed by fixed-capacity series tracking:
- **HTTP:** `http_requests_total`, `http_request_errors_total`, `http_rejected_body_total`
- **Observability:** `obs_metrics_series_active`, `obs_metrics_series_cap`, `obs_metrics_dropped_total`, `obs_stale_map_total`, `obs_unsampled_total`
- **Storage (Aethelgard-ready hooks):** `aethelgard_wal_bytes`, `aethelgard_vlog_bytes`, `aethelgard_memtable_bytes`, `aethelgard_compaction_count`, `aethelgard_cache_hit_ratio`, `aethelgard_oldest_snapshot_seq`

### 4.3 Span & Build-ID Linking (`health.laras`)
Implements D12 checks:
- `resolve_event(build_id, map_build_id, sampled, span_id)`:
  - `build_id != map_build_id` → `OBS_ERROR_STALE_MAP`
  - `sampled == 0` or `span_id == 0` → `OBS_UNKNOWN`
  - otherwise → `OBS_OK`

### 4.4 Runbook Triggers (aligned with Aethelgard runbooks)
- `obs_metrics_dropped_total > 0` → inspect dynamic route/label cardinality
- `GET /health/ready` returning `503` at boot → inspect `crash-recovery` / `sstable-corruption`
- Rising `aethelgard_vlog_bytes` or stalled `aethelgard_oldest_snapshot_seq` → inspect `vlog-maintenance`

## 5. Verification Strategy (Phase 1 MVP)
1. `laras check` on all `packages/ops/*.laras` and `examples/web/demo/app_demo.laras` (0 errors, 0 `ALLOC_RAW`, 0 `NAME_ABBR`).
2. Live E2E HTTP suite against temporary port `18092` (leaving user port `8090` untouched):
   - `/health/live` returns `200` with `build_id`
   - `/health/ready` returns `200` when ready
   - `/metrics` returns Prometheus text exposition with updated counters after requests
   - Existing `/`, `/styles.css`, `/api/state`, `/api/inc`, `/api/sales`, `/openapi.json`, `/api-docs/` remain green
3. `git diff --check` clean.
