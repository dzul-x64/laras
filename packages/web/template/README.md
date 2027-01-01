# Laras Native Web Meta-Framework Starter Template (M4)

Template awal siap jalan untuk membangun aplikasi web native Laras:
- **0 KB JS wajib** (HTML SSR + `data-signal-id` opsional untuk WASM Islands).
- **100% GPMDI/PACE** (`0` raw `linux.alloc(`).
- **Guard keamanan bawaan** (`middleware.validate_path_encoding` sebelum routing).
- **SSE (`GET /events`)** memakai wire order standar Datastar (`sse.laras`).

## Menjalankan dari Root Repo

```sh
laras check packages/web/template/src/main.laras
laras build packages/web/template/src/main.laras /tmp/my_web_app
```
