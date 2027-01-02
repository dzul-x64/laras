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

## SQLite HTTP example

Build server.laras with the production Laras compiler. The optional HTTP
example also needs SQLite development headers and the SQLite library.
From this directory on Linux x64 run

    cc sqlite_host.c -lsqlite3 -o laras-sqlite-host
    ./laras-biz-server biz.db 18080

The server launches ./laras-sqlite-host from the working directory. Each
invocation opens the database, executes one SQL batch and closes it. The
database path and SQL travel on stdin. The server creates the schema.
For a fresh demo matching the reference stock of three, seed inventory once before opening the dashboard.

    INSERT INTO inventory(sku,stock,unit_price_idr) VALUES('ITEM-1',3,15000);

Serve the GUI and forward /state and /orders requests to this local server
on the same origin. The demo expects compact JSON and simple identifiers.
The native compiler and layer harness do not need this SQLite adapter.
