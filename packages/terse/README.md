# `packages/terse/` — Adaptive Context & Protocol Engine (TERSE Stages 1–3)

Implements the three stages from [`docs/spec/Laras_Roadmap.md#terse`](../../docs/spec/Laras_Roadmap.md#terse) using PACE-backed `gpmdi` arenas (zero raw `linux.alloc`) and full descriptive naming:

- `terse_context.laras` — Stage 1 & 2: bounded symbol/contract table, contract-change `stale` marking (retaining contract info across private edits), and obligation-preserving adaptive context budgeter.
- `terse_protocol.laras` — Stage 3: verifier/consumer evidence gate, fail-closed stop on missing evidence, and deterministic resume-point state.
- `terse_verify.laras` — verification suite covering every Stage 1–3 clause.
