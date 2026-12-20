# M18 Checkpoint — Compose Observable Semantics (F02, F05)

- **Status**: PASS (connected preservation theorem over unified `ConnectedEvidence` threading source digest, `PipelineCert`, `.text`, ELF64, and trap-site distinction)
- **Key Changes**:
  - `formal/Compose/Connected.lean` (imported by `formal/Compose.lean`):
    - `connected_end_to_end_preservation`: `profileSupported ∧ assumptionsHold ∧ acceptedChain →` validated ELF64 + correspondence + `obsRefines`.
    - `ud2_ne_int3_trap_site` and `int3_cannot_impersonate_ud2_trap`: explicit trap-site distinction (`0F 0B` vs `CC`).
    - Non-vacuous witnesses: `connected_normal_witness` (`120 + 5 = 125`) and `connected_trap_witness` (`255 + 1 -> ud2`).
    - Negative controls: `cross_paired_source_elf_rejected`, `wrong_target_rejected`, `swapped_middle_stage_rejected`.
- **Scope Note**: The connected theorem covers the certificate-validated `baseline64` static ELF64 profile under the explicit `HostAssumptions` documented in `docs/M08_ASSUMPTIONS_AND_TCB.md`. Full parser-to-machine refinement for arbitrary uncertified language constructs remains open (tracked in M20/M21).
- **Verification**:
  - `tools/replay_m18.sh`: `M18 replay OK (connected_preservation=OK witnesses=2 neg_controls=4)`
  - Axioms: only standard/zero Lean axioms (`wrong_target_rejected` uses zero axioms; `ud2_ne_int3_trap_site` uses `[propext]`).
