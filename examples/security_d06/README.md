# Security Infrastructure Slice (D06)

Pure-Laras implementation of the `D06` acceptance case from `ROADMAP.md`:

- Permits a granted file read (`CAP_READ` on `RES_DATA_FILE`).
- Denies sibling resource access (`RES_SIBLING_FILE`) before effects run.
- Computes transitive effect requirements (`CAP_READ | CAP_WRITE`) and denies before effects when only `CAP_READ` is granted.
- Redacts secret values in diagnostics so secret text never leaks.

## Build and run

```sh
laras build . security_d06
./security_d06
```
