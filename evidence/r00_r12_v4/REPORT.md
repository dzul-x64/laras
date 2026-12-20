# HOVA R00-R12 Corrective Report v3 (Computed From Verified Raw Events)

- **Verdict**: `HOLD`
- **release_authorised**: `False`
- **independence_status**: `BLOCKED`
- **integrity_valid**: `False`
- **run_id**: `run-20261220T120904Z-17`
- **candidate_sha256** (content manifest): `02e5cbc86990561eb033eaf42efd8bde691b83c209a6d1b8d5162d3e6203ffa8`
- **git_head** (separate): `001aa4e49bc9972a53b0a22d40f0b17c50bd2e77` (dirty=True)
- **toolchain_sha256**: `c46f604395bb297cdf671429214853e15c60f5b7fe686a4bd460d3485cdda01d`
- **observed / expected units**: `40 / 40`
- **PASS**: `40` | **REJECTED_AS_EXPECTED**: `0` | **FAIL**: `0` | **MISSING**: `0`
- **historical replay scripts (M00–M21)**: `22 / 22`
- **R00–R12 test suites**: `18 / 18`
- **distinct start timestamps**: `40`

## Observed Units

| Unit | Group | Anchor | Phase | RC | Expected RC | Status | Reason | Duration (ms) | SHA-256 (prefix) |
|---|---|---|---|---:|---:|---|---|---:|---|
| `f02_obligations` | `suite` | `F02` | `R00` | 0 | 0 | `PASS` | `OK` | 59294.021 | `a63a67e7f26d` |
| `f01_collector_report` | `suite` | `F01` | `R01` | 0 | 0 | `PASS` | `OK` | 641.258 | `f3e55e858da1` |
| `r01_judges` | `suite` | `A7` | `R01` | 0 | 0 | `PASS` | `OK` | 4968.927 | `60cf418de629` |
| `f03_adjudicator` | `suite` | `F03` | `R01` | 0 | 0 | `PASS` | `OK` | 4803.564 | `3b2872903ae2` |
| `a4_corpus_gate` | `suite` | `A4` | `R01` | 0 | 0 | `PASS` | `OK` | 3816.933 | `f75840e4f71f` |
| `a4_evaluator_challenges` | `suite` | `A4` | `R01` | 0 | 0 | `PASS` | `OK` | 1701.446 | `48af893063f6` |
| `f04_capabilities` | `suite` | `F04` | `R02` | 0 | 0 | `PASS` | `OK` | 1453.852 | `4f7f10caf9d0` |
| `f05_canonical_ir` | `suite` | `F05` | `R03` | 0 | 0 | `PASS` | `OK` | 300.179 | `4c7687030278` |
| `f06_tx_and_r04` | `suite` | `F06` | `R04` | 0 | 0 | `PASS` | `OK` | 692.607 | `b9847c55b998` |
| `r05_contracts` | `suite` | `R05` | `R05` | 0 | 0 | `PASS` | `OK` | 338.767 | `ee86c8192252` |
| `r06_vcgen` | `suite` | `R06` | `R06` | 0 | 0 | `PASS` | `OK` | 225.399 | `c16b08225988` |
| `f07_proof_authority` | `suite` | `F07` | `R07` | 0 | 0 | `PASS` | `OK` | 622.02 | `75bc87c8e054` |
| `a3_requalification` | `suite` | `A3` | `R08` | 0 | 0 | `PASS` | `OK` | 1034.369 | `e6de89d1d4bc` |
| `r09_backend_qual` | `suite` | `R09` | `R09` | 0 | 0 | `PASS` | `OK` | 602.611 | `5c9a700c88b7` |
| `r10_bootstrap_closure` | `suite` | `R10` | `R10` | 0 | 0 | `PASS` | `OK` | 573.258 | `3fd52ba81fae` |
| `r11_differential` | `suite` | `R11` | `R11` | 0 | 0 | `PASS` | `OK` | 2494.323 | `39d243b9d253` |
| `r12_reproducibility` | `suite` | `R12` | `R12` | 0 | 0 | `PASS` | `OK` | 971.855 | `6b07d31d7c96` |
| `cargo_test` | `suite` | `R08` | `R08` | 0 | 0 | `PASS` | `OK` | 1394.408 | `e0eec589e3f7` |
| `replay_m00` | `historical` | `M00` | `R08` | 0 | 0 | `PASS` | `OK` | 6442.497 | `911c0146e1db` |
| `replay_m01` | `historical` | `M01` | `R08` | 0 | 0 | `PASS` | `OK` | 20508.545 | `980e79935156` |
| `replay_m02` | `historical` | `M02` | `R08` | 0 | 0 | `PASS` | `OK` | 3746.147 | `313fd1cf1d75` |
| `replay_m03` | `historical` | `M03` | `R08` | 0 | 0 | `PASS` | `OK` | 4116.143 | `f40b71625a6c` |
| `replay_m04` | `historical` | `M04` | `R08` | 0 | 0 | `PASS` | `OK` | 2756.208 | `597780a5b9fb` |
| `replay_m05` | `historical` | `M05` | `R08` | 0 | 0 | `PASS` | `OK` | 2059.117 | `24c8609e2165` |
| `replay_m06` | `historical` | `M06` | `R08` | 0 | 0 | `PASS` | `OK` | 1977.616 | `8a129adc3116` |
| `replay_m07` | `historical` | `M07` | `R08` | 0 | 0 | `PASS` | `OK` | 1937.875 | `c5e73b5a2a31` |
| `replay_m08` | `historical` | `M08` | `R08` | 0 | 0 | `PASS` | `OK` | 1974.656 | `6c4036ca491e` |
| `replay_m09` | `historical` | `M09` | `R08` | 0 | 0 | `PASS` | `OK` | 371.65 | `b82fe97905e8` |
| `replay_m10` | `historical` | `M10` | `R08` | 0 | 0 | `PASS` | `OK` | 403.656 | `f21ec93a3875` |
| `replay_m11` | `historical` | `M11` | `R08` | 0 | 0 | `PASS` | `OK` | 376.293 | `bd82d4d8abf4` |
| `replay_m12` | `historical` | `M12` | `R08` | 0 | 0 | `PASS` | `OK` | 571.948 | `cd9e924e74cd` |
| `replay_m13` | `historical` | `M13` | `R08` | 0 | 0 | `PASS` | `OK` | 378.968 | `099d7281504d` |
| `replay_m14` | `historical` | `M14` | `R08` | 0 | 0 | `PASS` | `OK` | 1431.966 | `75ea2422c84b` |
| `replay_m15` | `historical` | `M15` | `R08` | 0 | 0 | `PASS` | `OK` | 1372.118 | `fa24366a59c4` |
| `replay_m16` | `historical` | `M16` | `R08` | 0 | 0 | `PASS` | `OK` | 827.161 | `3a0960690fb6` |
| `replay_m17` | `historical` | `M17` | `R08` | 0 | 0 | `PASS` | `OK` | 3195.486 | `8fca9d98f81f` |
| `replay_m18` | `historical` | `M18` | `R08` | 0 | 0 | `PASS` | `OK` | 3072.195 | `4b17bc74df1e` |
| `replay_m19` | `historical` | `M19` | `R08` | 0 | 0 | `PASS` | `OK` | 1701.777 | `33d22820c1c7` |
| `replay_m20` | `historical` | `M20` | `R08` | 0 | 0 | `PASS` | `OK` | 384.182 | `60997c5db24c` |
| `replay_m21` | `historical` | `M21` | `R08` | 0 | 0 | `PASS` | `OK` | 656.868 | `bc55132e73f2` |
