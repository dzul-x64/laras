# HOVA R00-R12 Corrective Report (Computed From Raw Events)

- **Verdict**: `HOLD`
- **release_authorised**: `False`
- **independence_status**: `BLOCKED`
- **integrity_valid**: `True`
- **run_id**: `run-20261220T083210Z-17`
- **candidate_sha256**: `2cf590b37095cefe44102ed69544fc162479e90e`
- **observed / expected units**: `39 / 39`
- **PASS**: `39` | **REJECTED_AS_EXPECTED**: `0` | **FAIL**: `0` | **MISSING**: `0`
- **historical replay scripts**: `21 / 21`
- **distinct start timestamps**: `39`

## Observed Units

| Unit | Anchor | Phase | RC | Expected RC | Status | Reason | Duration (ms) | SHA-256 (prefix) |
|---|---|---|---:|---:|---|---|---:|---|
| `f02_obligations` | `F02` | `R00` | 0 | 0 | `PASS` | `OK` | 25798.353 | `485016321505` |
| `f01_collector_report` | `F01` | `R01` | 0 | 0 | `PASS` | `OK` | 1332.27 | `2b6fffc54d79` |
| `r01_judges` | `A7` | `R01` | 0 | 0 | `PASS` | `OK` | 7278.363 | `69e4eeb902ea` |
| `f03_adjudicator` | `F03` | `R01` | 0 | 0 | `PASS` | `OK` | 4226.428 | `232b3ece709c` |
| `a4_corpus_gate` | `A4` | `R01` | 0 | 0 | `PASS` | `OK` | 5008.311 | `80ae4e31453e` |
| `a4_evaluator_challenges` | `A4` | `R01` | 0 | 0 | `PASS` | `OK` | 2121.505 | `48af893063f6` |
| `f04_capabilities` | `F04` | `R02` | 0 | 0 | `PASS` | `OK` | 2006.266 | `4f7f10caf9d0` |
| `f05_canonical_ir` | `F05` | `R03` | 0 | 0 | `PASS` | `OK` | 336.336 | `4c7687030278` |
| `f06_tx_and_r04` | `F06` | `R04` | 0 | 0 | `PASS` | `OK` | 824.016 | `b9847c55b998` |
| `r05_contracts` | `R05` | `R05` | 0 | 0 | `PASS` | `OK` | 428.265 | `ee86c8192252` |
| `r06_vcgen` | `R06` | `R06` | 0 | 0 | `PASS` | `OK` | 404.865 | `9dfc4fb46686` |
| `f07_proof_authority` | `F07` | `R07` | 0 | 0 | `PASS` | `OK` | 771.693 | `75bc87c8e054` |
| `a3_requalification` | `A3` | `R08` | 0 | 0 | `PASS` | `OK` | 1400.809 | `e6de89d1d4bc` |
| `r09_backend_qual` | `R09` | `R09` | 0 | 0 | `PASS` | `OK` | 874.669 | `5c9a700c88b7` |
| `r10_bootstrap_closure` | `R10` | `R10` | 0 | 0 | `PASS` | `OK` | 664.778 | `047b773998bf` |
| `r11_differential` | `R11` | `R11` | 0 | 0 | `PASS` | `OK` | 2352.668 | `5ad1a213b80d` |
| `r12_reproducibility` | `R12` | `R12` | 0 | 0 | `PASS` | `OK` | 1187.596 | `344b34d5e5f3` |
| `cargo_test` | `R08` | `R08` | 0 | 0 | `PASS` | `OK` | 2169.178 | `92f1ac2bccb3` |
| `replay_m01` | `M01` | `R08` | 0 | 0 | `PASS` | `OK` | 40445.636 | `8942ce2599c8` |
| `replay_m02` | `M02` | `R08` | 0 | 0 | `PASS` | `OK` | 5044.719 | `2631c414b71d` |
| `replay_m03` | `M03` | `R08` | 0 | 0 | `PASS` | `OK` | 4995.25 | `b3c9d222fd2d` |
| `replay_m04` | `M04` | `R08` | 0 | 0 | `PASS` | `OK` | 3355.467 | `2319824e0c2f` |
| `replay_m05` | `M05` | `R08` | 0 | 0 | `PASS` | `OK` | 2210.786 | `d47487c0512d` |
| `replay_m06` | `M06` | `R08` | 0 | 0 | `PASS` | `OK` | 2099.043 | `6c1930b19b8a` |
| `replay_m07` | `M07` | `R08` | 0 | 0 | `PASS` | `OK` | 2128.051 | `e852ddf0f50c` |
| `replay_m08` | `M08` | `R08` | 0 | 0 | `PASS` | `OK` | 2207.798 | `187822a2055b` |
| `replay_m09` | `M09` | `R08` | 0 | 0 | `PASS` | `OK` | 469.323 | `b82fe97905e8` |
| `replay_m10` | `M10` | `R08` | 0 | 0 | `PASS` | `OK` | 493.927 | `f21ec93a3875` |
| `replay_m11` | `M11` | `R08` | 0 | 0 | `PASS` | `OK` | 436.856 | `bd82d4d8abf4` |
| `replay_m12` | `M12` | `R08` | 0 | 0 | `PASS` | `OK` | 705.942 | `cd9e924e74cd` |
| `replay_m13` | `M13` | `R08` | 0 | 0 | `PASS` | `OK` | 453.882 | `099d7281504d` |
| `replay_m14` | `M14` | `R08` | 0 | 0 | `PASS` | `OK` | 1807.798 | `177aed8c1659` |
| `replay_m15` | `M15` | `R08` | 0 | 0 | `PASS` | `OK` | 2053.633 | `fa24366a59c4` |
| `replay_m16` | `M16` | `R08` | 0 | 0 | `PASS` | `OK` | 1049.559 | `3d66cfb2553f` |
| `replay_m17` | `M17` | `R08` | 0 | 0 | `PASS` | `OK` | 4451.994 | `8fca9d98f81f` |
| `replay_m18` | `M18` | `R08` | 0 | 0 | `PASS` | `OK` | 4766.976 | `33e761602a45` |
| `replay_m19` | `M19` | `R08` | 0 | 0 | `PASS` | `OK` | 2553.711 | `07bceb5b4646` |
| `replay_m20` | `M20` | `R08` | 0 | 0 | `PASS` | `OK` | 529.774 | `60997c5db24c` |
| `replay_m21` | `M21` | `R08` | 0 | 0 | `PASS` | `OK` | 1161.299 | `bc55132e73f2` |
