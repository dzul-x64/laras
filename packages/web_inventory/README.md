# `packages/web_inventory/` — Vertical Slice Web Inventori (Laras v7)

Vertical slice yang merangkai `D43` (arsitektur adapter eksplisit), `D51` (aturan stok murni), `D21` (dual swappable storage adapter), `D38`/`D39` (progressive enhancement HTML SSR + JSON), `D06` (auth + constant-time CSRF + header defensif), plus adapter opsional `D47` (transactional outbox) dan `D50` (double-entry balanced ledger).

- `packages/web/` tetap generik.
- `examples/l3_data_infra/inventory/` tetap menjadi referensi `B12` yang stabil.
- Seluruh alokasi memakai `gpmdi` / PACE (**0 raw `linux.alloc(`**).

## Verifikasi

Salin dependensi saudara (`queue_core.laras`, `concurrency_sync.laras`, `security_headers.laras`, `security_auth.laras`) atau jalankan bersama direktori modul terkait:

```sh
tmpd="$(mktemp -d)"
cp packages/web_inventory/*.laras packages/queue/queue_core.laras packages/concurrency/concurrency_sync.laras packages/security/security_headers.laras packages/security/security_auth.laras "$tmpd/"
laras check "$tmpd/web_inventory_verify.laras" && laras run "$tmpd/web_inventory_verify.laras"
rm -rf "$tmpd"
```
