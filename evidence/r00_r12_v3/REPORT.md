# HOVA R00-R12 Corrective Report v3 (Computed From Verified Raw Events)

- **Verdict**: `HOLD`
- **release_authorised**: `False`
- **independence_status**: `BLOCKED`
- **integrity_valid**: `True`
- **run_id**: `run-20261220T113420Z-17`
- **candidate_sha256** (content manifest): `f68624715b02bdb8ce985145532d2f512dea1117d1c795a959aea4786883ae70`
- **git_head** (separate): `e91381acaea8cf783880b1582e825cfd6429a2ab` (dirty=True)
- **toolchain_sha256**: `c46f604395bb297cdf671429214853e15c60f5b7fe686a4bd460d3485cdda01d`
- **observed / expected units**: `40 / 40`
- **PASS**: `40` | **REJECTED_AS_EXPECTED**: `0` | **FAIL**: `0` | **MISSING**: `0`
- **historical replay scripts (M00–M21)**: `22 / 22`
- **R00–R12 test suites**: `18 / 18`
- **distinct start timestamps**: `40`

## Observed Units

| Unit | Group | Anchor | Phase | RC | Expected RC | Status | Reason | Duration (ms) | SHA-256 (prefix) |
|---|---|---|---|---:|---:|---|---|---:|---|
| `f02_obligations` | `suite` | `F02` | `R00` | 0 | 0 | `PASS` | `OK` | 46791.545 | `e30b2b6da9da` |
| `f01_collector_report` | `suite` | `F01` | `R01` | 0 | 0 | `PASS` | `OK` | 602.707 | `3ba301013d92` |
| `r01_judges` | `suite` | `A7` | `R01` | 0 | 0 | `PASS` | `OK` | 4688.858 | `d607b3a7f4d3` |
| `f03_adjudicator` | `suite` | `F03` | `R01` | 0 | 0 | `PASS` | `OK` | 3612.54 | `6450d2cf10d0` |
| `a4_corpus_gate` | `suite` | `A4` | `R01` | 0 | 0 | `PASS` | `OK` | 3652.857 | `bc73f7692ad5` |
| `a4_evaluator_challenges` | `suite` | `A4` | `R01` | 0 | 0 | `PASS` | `OK` | 1594.814 | `48af893063f6` |
| `f04_capabilities` | `suite` | `F04` | `R02` | 0 | 0 | `PASS` | `OK` | 1512.167 | `4f7f10caf9d0` |
| `f05_canonical_ir` | `suite` | `F05` | `R03` | 0 | 0 | `PASS` | `OK` | 257.932 | `4c7687030278` |
| `f06_tx_and_r04` | `suite` | `F06` | `R04` | 0 | 0 | `PASS` | `OK` | 673.423 | `b9847c55b998` |
| `r05_contracts` | `suite` | `R05` | `R05` | 0 | 0 | `PASS` | `OK` | 314.062 | `ee86c8192252` |
| `r06_vcgen` | `suite` | `R06` | `R06` | 0 | 0 | `PASS` | `OK` | 162.177 | `0fa651d15eed` |
| `f07_proof_authority` | `suite` | `F07` | `R07` | 0 | 0 | `PASS` | `OK` | 631.666 | `75bc87c8e054` |
| `a3_requalification` | `suite` | `A3` | `R08` | 0 | 0 | `PASS` | `OK` | 1048.941 | `e6de89d1d4bc` |
| `r09_backend_qual` | `suite` | `R09` | `R09` | 0 | 0 | `PASS` | `OK` | 570.42 | `5c9a700c88b7` |
| `r10_bootstrap_closure` | `suite` | `R10` | `R10` | 0 | 0 | `PASS` | `OK` | 553.451 | `3fd52ba81fae` |
| `r11_differential` | `suite` | `R11` | `R11` | 0 | 0 | `PASS` | `OK` | 2403.415 | `39d243b9d253` |
| `r12_reproducibility` | `suite` | `R12` | `R12` | 0 | 0 | `PASS` | `OK` | 996.876 | `e83d21d97f93` |
| `cargo_test` | `suite` | `R08` | `R08` | 0 | 0 | `PASS` | `OK` | 1830.617 | `f4b778f8656e` |
| `replay_m00` | `historical` | `M00` | `R08` | 0 | 0 | `PASS` | `OK` | 6010.616 | `911c0146e1db` |
| `replay_m01` | `historical` | `M01` | `R08` | 0 | 0 | `PASS` | `OK` | 3160.274 | `1d915bb0de2d` |
| `replay_m02` | `historical` | `M02` | `R08` | 0 | 0 | `PASS` | `OK` | 3673.681 | `e10fa07fad1e` |
| `replay_m03` | `historical` | `M03` | `R08` | 0 | 0 | `PASS` | `OK` | 4017.877 | `0ac375012c81` |
| `replay_m04` | `historical` | `M04` | `R08` | 0 | 0 | `PASS` | `OK` | 2554.838 | `85fab9391d7a` |
| `replay_m05` | `historical` | `M05` | `R08` | 0 | 0 | `PASS` | `OK` | 1880.057 | `71172c165db3` |
| `replay_m06` | `historical` | `M06` | `R08` | 0 | 0 | `PASS` | `OK` | 1830.708 | `aac080d7e7ad` |
| `replay_m07` | `historical` | `M07` | `R08` | 0 | 0 | `PASS` | `OK` | 1881.49 | `b66c08d2d640` |
| `replay_m08` | `historical` | `M08` | `R08` | 0 | 0 | `PASS` | `OK` | 1884.087 | `1acd69dce8ea` |
| `replay_m09` | `historical` | `M09` | `R08` | 0 | 0 | `PASS` | `OK` | 373.564 | `b82fe97905e8` |
| `replay_m10` | `historical` | `M10` | `R08` | 0 | 0 | `PASS` | `OK` | 369.435 | `f21ec93a3875` |
| `replay_m11` | `historical` | `M11` | `R08` | 0 | 0 | `PASS` | `OK` | 372.766 | `bd82d4d8abf4` |
| `replay_m12` | `historical` | `M12` | `R08` | 0 | 0 | `PASS` | `OK` | 553.284 | `cd9e924e74cd` |
| `replay_m13` | `historical` | `M13` | `R08` | 0 | 0 | `PASS` | `OK` | 363.474 | `099d7281504d` |
| `replay_m14` | `historical` | `M14` | `R08` | 0 | 0 | `PASS` | `OK` | 1462.488 | `75ea2422c84b` |
| `replay_m15` | `historical` | `M15` | `R08` | 0 | 0 | `PASS` | `OK` | 1380.962 | `07d39272515a` |
| `replay_m16` | `historical` | `M16` | `R08` | 0 | 0 | `PASS` | `OK` | 807.331 | `3a0960690fb6` |
| `replay_m17` | `historical` | `M17` | `R08` | 0 | 0 | `PASS` | `OK` | 3080.943 | `8fca9d98f81f` |
| `replay_m18` | `historical` | `M18` | `R08` | 0 | 0 | `PASS` | `OK` | 2980.293 | `913d5cbcef39` |
| `replay_m19` | `historical` | `M19` | `R08` | 0 | 0 | `PASS` | `OK` | 1656.644 | `6f57a1c70d78` |
| `replay_m20` | `historical` | `M20` | `R08` | 0 | 0 | `PASS` | `OK` | 368.886 | `60997c5db24c` |
| `replay_m21` | `historical` | `M21` | `R08` | 0 | 0 | `PASS` | `OK` | 640.041 | `bc55132e73f2` |
