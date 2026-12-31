# `packages/ops/` — Deployment & Observability Package

Standalone operational package kept **outside `library/std/`** using full descriptive naming and PACE-backed `gpmdi` arenas (zero raw `linux.alloc`).

```text
packages/ops/
├── ops_config.laras   # D11 preflight checks (capability, embedded secret, port, rollout rollback)
├── ops_metrics.laras  # D12 bounded metrics (cardinality cap) + Prometheus text exporter + Aethelgard hooks
├── ops_logger.laras   # Structured single-line JSON logging with build_id, trace_id, and explicit UNKNOWN sampling
└── ops_health.laras   # Liveness/readiness JSON builders and D12 span-to-build correlation
```

See [`docs/design/DEPLOYMENT_OBSERVABILITY_PLAN.md`](../../docs/design/DEPLOYMENT_OBSERVABILITY_PLAN.md) for the full design and Aethelgard mapping.
