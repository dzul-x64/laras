# `packages/cms/` — Vertical Slice D60 Content Management

Implementasi minimal domain `D60` (Content Management) memakai alokasi `gpmdi` / PACE (**0 raw `linux.alloc(`**) dan header defensif `packages/security/security_headers.laras`:

- `cms_model.laras`: siklus editorial eksplisit (`DRAFT -> IN_REVIEW -> APPROVED -> PUBLISHED`), revisi & rollback (`D60.03`), lokalisasi `id`/`en` terpisah (`D60.05`), serta invalidasi cache selektif per `slug + locale` (`D60.07`).
- `cms_delivery.laras`: pemisahan hak pratinjau draft (editor `200`, publik `403`) dan halaman terbit (`D60.06`/`D60.08`) dengan HTML SSR tanpa JS wajib.
- `cms_verify.laras`: uji kontrak penerimaan D60 (`CMS_VERIFY: 12/12`).

## Verifikasi

```sh
tmpd="$(mktemp -d)"
cp packages/cms/*.laras packages/security/security_headers.laras packages/security/security_auth.laras "$tmpd/"
laras check "$tmpd/cms_verify.laras" && laras run "$tmpd/cms_verify.laras"
rm -rf "$tmpd"
```
