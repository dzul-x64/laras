# M19 Checkpoint — Verified Optimisation & Honest Reports (F06, F07)

- **Status**: PASS (real MIR `fold_const`/`prop_copy` wired into `hova build --opt`, literal booleans removed from `hova report`, DCE evaluated & deferred)
- **Key Changes**:
  - `compiler/crates/cli/src/main.rs`: removed literal `opt_fold_sound=true opt_copy_sound=true`; `hova report` now checks `Opt/Proofs.olean` existence (`HOVA_PROOF_DIR` overrideable) and reports `theorem_available` vs `missing_proof` and `opt_pass_applied=false`.
  - `compiler/crates/cli/src/driver.rs`: added `apply_verified_mir_opt` wired into `hova build --opt none|fold|copy|all` with before/after FNV-1a IR digests, trap-preserving guard (`!must_consume_flags`), pass counts, and proof-artifact gating.
  - `docs/M19_BENCHMARKS.md`: paired baseline vs `--opt all` measurements and candidate evaluation table.
- **Verification**:
  - `tools/replay_m19.sh`: `M19 replay OK (real_opt_passes=OK honest_report=OK stripped_proof_detected=OK)`
