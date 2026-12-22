# LARAS Reaudit 70de17e — Preflight & Scope Lock

- **Date (UTC)**: 2026-12-20
- **Initial Verdict**: **HOLD** (previous `7/7 CLOSED` / `Scoped PASS` decision superseded pending requalification)
- **Contract File**: `LARAS_Reaudit_70de17e_A1-A7_Neon_Medium_Helium_Medium.md`
  - **SHA-256**: `74fe2afdad5f8ef0a0568087fc254c5b1b9515a33252c2b3724f58b75dfbd323`
  - **Embedded Appendix A SHA-256 (per contract)**: `4cf869c4f55beb9037b13c68a7f3cf093572e7d5486cf273e472d090d3c80fab`

## Three Tracked Identities
1. **Historical Baseline (Appendix A)**: `6a10eaae4282fc61f95429f66fcfb5910e1eab7a`
2. **Reaudit Target Revision**: `70de17e8be53155b9f2e18d94f9007b1c9c2e63e`
3. **Working Tree State at Start**: HEAD at `70de17e8be53155b9f2e18d94f9007b1c9c2e63e` with pre-existing local changes (left untouched):
   - `D LARAS_M14-M21_Neon_Medium_Helium_Medium.md`
   - `D Programming_Language_M00-M13_Neon_Medium_Helium_Medium.md`
   - `M experiments/m00/formal/rocq/.Witness.aux`
   - `?? LARAS_Reaudit_70de17e_A1-A7_Neon_Medium_Helium_Medium.md`

## Live Toolchain Versions
- `rustc` (host): `rustc 1.102.0-nightly (5f4effd57 2026-11-13)` (pinned `1.100.1` via `compiler/rust-toolchain.toml`)
- `cargo` (host): `cargo 1.102.0-nightly (ede6cefea 2026-11-11)`
- `lean`: `Lean (version 4.37.1, x86_64-unknown-linux-gnu, commit 6be762c4573d467cf3159beda61a8e74cc269a36, Release)`
- `lake`: `Lake version 5.0.0-src+6be762c (Lean version 4.37.1)`
- `ld`: `GNU ld (GNU Binutils) 2.44`
- `objdump`: `GNU objdump (GNU Binutils) 2.44`
- `nasm`: `NASM version 2.16.03 compiled on Jun  9 2025`
- `python3`: `Python 3.14.10`

## Absent External Inputs
- `LARAS_AUD_6a10eaa.md` (SHA-256 `9330a00d8b7f7b69630dbfb9d302ef18c07eb520956b7742fef045c92b1c410c`): not present in workspace; essential reproductions are embedded in Appendix A.
- External `software-engineering-standard` checkout (`241a33ba767c1869da1c7579b3721fe433510763`): not present under `/home/da578/Documents/Projects`. SES AUD-01..AUD-08 obligations embedded in the contract are applied directly.

## Scope Locks
- Zero external Cargo dependencies in `compiler/` (LSS-09).
- `#![no_std]` + `alloc` and zero `unsafe` in all Rust library crates.
- Lean `4.37.1`: zero `sorry`, `admit`, `axiom`, `partial`, `unsafe`, `native_decide`; standard/zero axioms only.
- Four `DEFERRED` identifiers strictly denied (`relaxedWeakMemory`, `riscv64Target`, `aarch64Target`, `avx512`).
- No M22 work, no release publication, no `git push`.
- Historical evidence (`tests/a1_a7/*`, `tests/a4/*`) preserved untouched.
