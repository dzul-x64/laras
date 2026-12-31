# `packages/web_inventory/` — Vertical Slice Web Inventori (Laras v7)

Vertical slice yang merangkai `D43` (arsitektur adapter eksplisit), `D51` (aturan stok murni), `D21` (dual swappable storage adapter), `D38`/`D39` (progressive enhancement HTML SSR + JSON), `D06` (auth + constant-time CSRF + header defensif), plus adapter opsional `D47` (transactional outbox) dan `D50` (double-entry balanced ledger).

- `packages/web/` tetap generik.
- `examples/l3_data_infra/inventory/` tetap menjadi referensi `B12` yang stabil.
- Seluruh alokasi memakai `gpmdi` / PACE (**0 raw `linux.alloc(`**).

## Server HTTP/1.1 Hidup (`server_main.laras`)

`server_main.laras` menyambungkan `packages/web/` (`server`, `router`, `schema`, `ui`, `css`), `packages/web_inventory/`, dan `packages/cms/` di `http://127.0.0.1:8091` (tanpa JS wajib, alur form PRG `303 See Other`, cookie CSRF `HttpOnly; SameSite=Lax`, header defensif, dan batas pratinjau CMS editor/publik):

- `GET /` — form SSR HTML + `data-signal-id` + `Set-Cookie: laras_csrf=...`
- `POST /buy` — form `application/x-www-form-urlencoded` (`403` tanpa CSRF, `422` field kosong, `303` sukses, `409` stok kurang/konflik)
- `GET /stock` — snapshot JSON `{"stock":...,"sales":...,"revenue_idr":...}`
- `GET /cms/page` — halaman terbit CMS (`data-revision`, `data-epoch`)
- `GET /cms/preview` — pratinjau draft (`403` publik, `200` dengan `Cookie: laras_role=1`)
- `GET /styles.css` — CSS deklaratif (`:root`, dark theme, `:hover`, `:focus-visible`, `:disabled`)
- `GET /health` — `{"ok":true}`

## Verifikasi

Salin dependensi saudara (`queue_core.laras`, `concurrency_sync.laras`, `security_headers.laras`, `security_auth.laras`) atau jalankan bersama direktori modul terkait:

```sh
tmpd="$(mktemp -d)"
cp packages/web_inventory/*.laras packages/queue/queue_core.laras packages/concurrency/concurrency_sync.laras packages/security/security_headers.laras packages/security/security_auth.laras "$tmpd/"
laras check "$tmpd/web_inventory_verify.laras" && laras run "$tmpd/web_inventory_verify.laras"
rm -rf "$tmpd"
```
