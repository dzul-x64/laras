# Arena ownership

The 26 files below declared names ending in _OFFSET before this change.
The count covers declarations left in each file. A private location is
appropriate when its owner allocates or interprets the region. Callers must
not reproduce another module's partition. The check covers names and
visibility. It cannot establish bounds or identify all numeric aliases.

| File | Remaining | Owner and decision |
| --- | ---: | --- |
| compiler/e2/main.laras | 18 | Translator token, symbol and output buffers stay local. |
| compiler/laras_native/native_arm64.laras | 8 | ARM image writer owns code and symbol tables. |
| compiler/laras_native/native_x64.laras | 8 | x64 image writer owns code and symbol tables. |
| examples/l3_data_infra/business_sim/server.laras | 12 | Keep HTTP, SQL and row storage separate. Check path length before copying. |
| examples/l4_numeric_formal/cvn_mean/src/cvn_wasm.laras | 2 | Local output path and WASM bytes. |
| examples/web/demo/app_demo.laras | 3 | Demo owns signals, ops and file scratch. Server owns HTTP. |
| examples/web/inventory/server_h2_handler.laras | 0 | TLS and H2 share inventory_layout. Removed unused CMS location. |
| examples/web/inventory/server_h3_main.laras | 1 | Separate HTTP/3 arena with its own store. |
| examples/web/inventory/server_main.laras | 2 | Keep parse and snapshot scratch after shared application state. |
| examples/web/inventory/server_tls_main.laras | 0 | TLS initializes the state used by H2 on this connection. |
| library/std/wal.laras | 0 | Unused FNV basis was a hash constant. Preserve the on-disk checksum calculation. |
| packages/concurrency/concurrency_pool.laras | 9 | Pool header, queue and worker slots stay within the pool. |
| packages/concurrency/concurrency_sync.laras | 9 | Mutex, RW lock and handle fields belong to distinct record types. |
| packages/ops/ops_metrics.laras | 1 | Metrics owns its series table. |
| packages/web/server.laras | 3 | Request, header and body locations are private. |
| packages/web/signals.laras | 2 | Graph owns node and edge tables. |
| packages/web/template/src/main.laras | 0 | Use server operations. Reuse the request buffer after routing for SSE. |
| packages/web/template_web.laras | 0 | Removed unused scratch location. |
| tools/bootstrap/laras_bootstrap.laras | 6 | Bootstrap owns process input, path and comparison buffers. |
| tools/docs/serve_docs.laras | 4 | Local request, path, header and file storage. |
| tools/harness/capability_inventory.laras | 2 | Manifest and path buffers remain separate. |
| tools/harness/run_layers.laras | 8 | Directory pages reuse cache output only before serialization. |
| tools/lsp/main.laras | 14 | Server owns protocol framing, document and diagnostic buffers. |
| tools/spec_check/laras_register_render.laras | 3 | Register renderer owns its input, output and scratch. |
| tools/spec_check/laras_spec_render.laras | 3 | Spec renderer uses different capacities for TSV and rendered text. |
| tools/verify/main.laras | 6 | Verifier owns source, paths and parsed names and values. |
