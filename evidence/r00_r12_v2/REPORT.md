# HOVA R00-R12 Corrective Report (Computed From Raw Events)

- **Verdict**: `HOLD`
- **release_authorised**: `False`
- **independence_status**: `BLOCKED`
- **integrity_valid**: `True`
- **run_id**: `run-20261220T082054Z-17`
- **candidate_sha256**: `0608332384fb7a1afb08f79b7c8bb80199fd1cb4`
- **observed / expected units**: `39 / 39`
- **PASS**: `39` | **REJECTED_AS_EXPECTED**: `0` | **FAIL**: `0` | **MISSING**: `0`
- **historical replay scripts**: `21 / 21`
- **distinct start timestamps**: `39`

## Observed Units

| Unit | Anchor | Phase | RC | Expected RC | Status | Reason | Duration (ms) | SHA-256 (prefix) |
|---|---|---|---:|---:|---|---|---:|---|
| `f02_obligations` | `F02` | `R00` | 0 | 0 | `PASS` | `OK` | 15606.897 | `485016321505` |
| `f01_collector_report` | `F01` | `R01` | 0 | 0 | `PASS` | `OK` | 746.063 | `2b6fffc54d79` |
| `r01_judges` | `A7` | `R01` | 0 | 0 | `PASS` | `OK` | 4787.616 | `c34cc7af563f` |
| `f03_adjudicator` | `F03` | `R01` | 0 | 0 | `PASS` | `OK` | 2901.165 | `232b3ece709c` |
| `a4_corpus_gate` | `A4` | `R01` | 0 | 0 | `PASS` | `OK` | 3600.969 | `82d4a0321f0c` |
| `a4_evaluator_challenges` | `A4` | `R01` | 0 | 0 | `PASS` | `OK` | 1529.695 | `48af893063f6` |
| `f04_capabilities` | `F04` | `R02` | 0 | 0 | `PASS` | `OK` | 1500.996 | `4f7f10caf9d0` |
| `f05_canonical_ir` | `F05` | `R03` | 0 | 0 | `PASS` | `OK` | 269.003 | `4c7687030278` |
| `f06_tx_and_r04` | `F06` | `R04` | 0 | 0 | `PASS` | `OK` | 660.335 | `b9847c55b998` |
| `r05_contracts` | `R05` | `R05` | 0 | 0 | `PASS` | `OK` | 935.365 | `2adcccdff2ee` |
| `r06_vcgen` | `R06` | `R06` | 0 | 0 | `PASS` | `OK` | 1410.569 | `fda1c52e8c81` |
| `f07_proof_authority` | `F07` | `R07` | 0 | 0 | `PASS` | `OK` | 752.353 | `75bc87c8e054` |
| `a3_requalification` | `A3` | `R08` | 0 | 0 | `PASS` | `OK` | 1095.961 | `e6de89d1d4bc` |
| `r09_backend_qual` | `R09` | `R09` | 0 | 0 | `PASS` | `OK` | 568.235 | `5c9a700c88b7` |
| `r10_bootstrap_closure` | `R10` | `R10` | 0 | 0 | `PASS` | `OK` | 161.499 | `06acffb13c8d` |
| `r11_differential` | `R11` | `R11` | 0 | 0 | `PASS` | `OK` | 585.298 | `40c6d9665449` |
| `r12_reproducibility` | `R12` | `R12` | 0 | 0 | `PASS` | `OK` | 717.365 | `3ed68ead22ed` |
| `cargo_test` | `R08` | `R08` | 0 | 0 | `PASS` | `OK` | 1307.169 | `05900e301f09` |
| `replay_m01` | `M01` | `R08` | 0 | 0 | `PASS` | `OK` | 2694.86 | `28cf1fa1958a` |
| `replay_m02` | `M02` | `R08` | 0 | 0 | `PASS` | `OK` | 3675.548 | `6efc9a661803` |
| `replay_m03` | `M03` | `R08` | 0 | 0 | `PASS` | `OK` | 4078.319 | `b2d0576250a4` |
| `replay_m04` | `M04` | `R08` | 0 | 0 | `PASS` | `OK` | 2630.208 | `58253377d8c7` |
| `replay_m05` | `M05` | `R08` | 0 | 0 | `PASS` | `OK` | 1865.184 | `23cc2b6e7a3a` |
| `replay_m06` | `M06` | `R08` | 0 | 0 | `PASS` | `OK` | 1875.741 | `807ce4343ae8` |
| `replay_m07` | `M07` | `R08` | 0 | 0 | `PASS` | `OK` | 1848.967 | `817959050e39` |
| `replay_m08` | `M08` | `R08` | 0 | 0 | `PASS` | `OK` | 1816.337 | `4cd107ff3e9c` |
| `replay_m09` | `M09` | `R08` | 0 | 0 | `PASS` | `OK` | 382.556 | `b82fe97905e8` |
| `replay_m10` | `M10` | `R08` | 0 | 0 | `PASS` | `OK` | 388.96 | `f21ec93a3875` |
| `replay_m11` | `M11` | `R08` | 0 | 0 | `PASS` | `OK` | 377.236 | `bd82d4d8abf4` |
| `replay_m12` | `M12` | `R08` | 0 | 0 | `PASS` | `OK` | 544.461 | `cd9e924e74cd` |
| `replay_m13` | `M13` | `R08` | 0 | 0 | `PASS` | `OK` | 359.901 | `099d7281504d` |
| `replay_m14` | `M14` | `R08` | 0 | 0 | `PASS` | `OK` | 1469.388 | `75ea2422c84b` |
| `replay_m15` | `M15` | `R08` | 0 | 0 | `PASS` | `OK` | 1490.232 | `07d39272515a` |
| `replay_m16` | `M16` | `R08` | 0 | 0 | `PASS` | `OK` | 809.14 | `3a0960690fb6` |
| `replay_m17` | `M17` | `R08` | 0 | 0 | `PASS` | `OK` | 3282.43 | `d11b7975f795` |
| `replay_m18` | `M18` | `R08` | 0 | 0 | `PASS` | `OK` | 3543.536 | `81b9e9858428` |
| `replay_m19` | `M19` | `R08` | 0 | 0 | `PASS` | `OK` | 1702.901 | `ba22559f59f5` |
| `replay_m20` | `M20` | `R08` | 0 | 0 | `PASS` | `OK` | 389.392 | `60997c5db24c` |
| `replay_m21` | `M21` | `R08` | 0 | 0 | `PASS` | `OK` | 609.112 | `bc55132e73f2` |
