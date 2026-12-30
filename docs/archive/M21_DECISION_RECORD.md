# M21 Decision Record (Reaudit 70de17e — Final Verdict: HOLD)

- **Decision Date**: 2026-12-20
- **Historical Baseline (Appendix A)**: `6a10eaae4282fc61f95429f66fcfb5910e1eab7a`
- **Reaudit Target Revision**: `70de17e8be53155b9f2e18d94f9007b1c9c2e63e`
- **Candidate Input Snapshot SHA-256**: `420ebdd8ddfb7387c86fc8056852b2ac9b68d4d79f273a380759c67b5c1f4115`
- **Overall Verdict**: **HOLD** *(supersedes the previous `7/7 CLOSED` / `Scoped PASS` record)*

## Summary
- **A4, A2, A3, A5, A6, A7**: **`CLOSED`** and independently verified by Helium Medium (`ee7bb651` pre-fix oracle + `0b220aef` Root B & 10/10 A7 adjudicator challenges).
- **A1**: **`UNPROVEN` (OPEN)** for the full promised M14–M21 profile. Cross-pairing of valid cert `Q` with program `P` is now fixed and proved rejected in `formal/Compose/Connected.lean` (17/17 standard/zero axioms), and the loaded-bytes theorem holds for all 65,536 `(u8, u8)` pairs of `checkedAddU8` plus 4 witnesses across 3 distinct artifacts. Because `AdmittedProg` does not cover arbitrary multi-function/spill/16-32-64-bit M14–M21 programs, the fail-closed decision rule requires **HOLD**.
- **Deferred Features**: `relaxedWeakMemory`, `riscv64Target`, `aarch64Target`, and `avx512` remain strictly **DENIED** (`rc=3`, zero artifacts). No M22 work has begun.
- **Deterministic Root A == Root B ELF Match**:
  - `01_arith_u8_checked.laras`: `89ee7647a34314d68cbd22435ab9b6d1ec64f523eb38b48300b9ebf31d324ac6`
  - `06_loop_sum_and_empty.laras`: `651544a72525ca92afe3abf1231fd45aaa37ab9de06795618582de2032cde36a`
- **Machine-Readable Obligation Map**: [obligation_map.json](../tests/reaudit_70de17e/obligation_map.json)
