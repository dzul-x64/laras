# M19 Benchmarks & Optimisation Candidate Decisions

- **Environment**: `x86_64-unknown-linux-gnu`, Rust `1.100.1`, Lean `4.37.1`, GNU `ld 2.44`.
- **Workload**: `copy_prog` (`x: u64 := a; y: u64 := x; return y + b` with args `10,25` → `35`).

## Paired Unoptimised vs Optimised Measurement

| Mode | Result | `exe_bytes` | `opt_fold_status` | `opt_copy_status` | `opt_proof_status` |
|---|---|---|---|---|---|
| `--opt none` | `35` (RC=0) | `4784` | `disabled` | `disabled` | `theorem_available` |
| `--opt all` | `35` (RC=0) | `4784` | `applied_noop` | `applied_transformed` | `theorem_available` |
| `--opt all` (`LARAS_PROOF_DIR=empty`) | `35` (RC=0) | `4784` | `missing_proof` | `missing_proof` | `missing_proof` |

> No universal speedup is claimed. Binary size is unchanged on `copy_prog` because copy propagation redirects source vreg uses without deleting dead `Mov` instructions (since DCE is deferred below).

## Candidate Evaluation

| Candidate | Decision | Rationale / Counterexample |
|---|---|---|
| Constant folding (`fold_const`) | **ENABLED** (opt-in `--opt fold` / `--opt all`) | Never folds flag-consuming checked arithmetic (`must_consume_flags=true`) or overflowing results; backed by `Opt.foldConst_sound`. |
| Copy propagation (`prop_copy`) | **ENABLED** (opt-in `--opt copy` / `--opt all`) | Intra-block alias forwarding invalidated on dst redefinition; backed by `Opt.propCopy_sound`. |
| Dead-code elimination (DCE) | **DEFERRED** | Counterexample: removing an unused `Add`/`Sub`/`Imul` whose `must_consume_flags` or trap edge can fire would eliminate observable traps. Requires formal purity/non-trapping proof before enablement. |
| SCCP / Range-based check removal | **DEFERRED** | Requires value-range abstract domain proof composed with M18. |
| Coalescing / Spill reduction | **DEFERRED** | No spill regression observed on current corpus (`spills=0` on arithmetic/branch/loop suite). |


## A5 Corrective Addendum (2026-12-20)
- Added MIR-level translation validator `formal/Opt/MirOpt.lean` (`checkInstrPair_sound`, refusing flag-producing and overflowing folds) and executable `formal/OptCheck.lean` (`opt_check`).
- `driver.rs` (`check_opt_proof_status`) now verifies non-empty regular files (`Opt/Proofs.olean` & `Opt/MirOpt.olean`), rejecting missing/empty/directory artifacts with `rc=4` in `laras report`.
- Removed masked `|| true` from `tools/replay_m19.sh` (nested `replay_m12.sh`).
- Paired size check observed in `replay_m19.sh`: `copy_prog exe_bytes: opt_none=4784 opt_all=4784`.
