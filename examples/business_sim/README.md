# Laras Business Simulator (Stage 16 Reference Model)

Self-contained reference verification workspace covering the shared Laras retail domain model (`compiler/std/business.laras`, `compiler/std/money.laras`, `compiler/std/data.laras`, `compiler/std/numeric.laras`).

## Shared baseline data (per Stage 16 contract)
- Branches: `A`, `B`
- Product `P`: initial stock `3`, unit price `Rp15.000` (`IDR`, scale `0`, no tax/discount)
- Order `O1`: quantity `3`, idempotency key `K1`
- Expected posted result:
  - Total: `3 * 15000 = 45000` IDR
  - Stock remaining: `0`
  - Sales count: `1`
  - Debit == Credit == `45000` (never summed as `90000` revenue)
- Isolated experiments:
  - Replay `K1` with identical payload -> idempotent no-op
  - Replay `K1` with different payload -> rejected
  - Payment failure after tentative stock reservation -> rollback (`stock == 3`, `0` sales, `0` postings)
  - Competing requests against `stock == 1` -> exactly `1` commits, `1` rejected

## Current status
- Pure domain, money, CSV/Decimal/timestamp data, numeric dot-product, and reference model invariants are verified on both native Windows x64 and WSL Debian Linux x64.
- Full SQL driver, network HTTP/WebSocket server, Zed UI extension evidence, GUI dashboard, ML train/holdout pipeline, and ARM64/macOS/Android/WASM targets remain open.
