# CVN Mean Slice (CV1–CV3)

Minimal pure-Laras implementation of the rational mean acceptance case from `Laras_Roadmap.md`:

- `70, 80, 90` (same unit) → sum `240`, divisor `3`, exact rational `240/3` = `80/1` (preserves unit).
- `1, 2` (same unit) → sum `3`, divisor `2`, exact rational `3/2` (no silent truncation).
- Empty input (`n == 0`) → rejected with explicit error (`ERR_EMPTY = 1`).
- Mismatched units → rejected with explicit error (`ERR_UNIT = 2`).
- Length mismatch (`values.len() != expected_n`) → rejected with explicit error (`ERR_LEN = 3`).
- Typst/LaTeX notation rendering and semantic round-trip check (`FMT_TYPST`, `FMT_LATEX`).
- Unsupported dynamic notation marker (`#` / `\`) rejected with `ERR_UNSUPPORTED = 5`.

## Build and run

```sh
laras build . cvn_mean
./cvn_mean
```

## CV4 WebAssembly host check

`src/cvn_wasm.laras` uses `compiler/std/wasm.laras` to emit a standalone 66-byte WebAssembly v1 module exporting `mean_int(sum, n)` and `mean_rem(sum, n)`.

```sh
LARAS_BIN=path/to/laras python3 verify_cv4_wasm.py
```

Verified on `node` and `bun` (`240/3 -> 80,0`, `3/2 -> 1,1`, `270/3 -> 90,0`, `10/0 -> trap`).
