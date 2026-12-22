# M15 Checkpoint — Host Correspondence (F02, F05)

- **Status**: PASS (live host certificates verified by Lean `corr_check`; `po10_actual_pipeline_compiles` labelled as fixture regression)
- **Key Changes**:
  - `formal/Compose/Correspondence.lean`: canonical `PipelineCert` records and kernel-checked `checkPipelineCorr` (`checkAstToSirEdge`, `checkSirToMirEdge`, `checkMirToAllocEdge`) with soundness and negative-control theorems.
  - `formal/ComposeCheck.lean` (`corr_check` executable in `formal/lakefile.toml`): parses live exported certificates and validates them via `checkPipelineCorr`.
  - `formal/Compose/EndToEnd.lean`: labelled `po10_actual_pipeline_compiles` explicitly as a fixture regression.
  - `compiler/crates/cli/src/driver.rs` & `main.rs`: added `laras export-correspondence <source.laras> <out.cert>` exporting actual AST/SIR/MIR/Alloc records with FNV-1a source digest.
- **Scope Note**: The certificate checker validates structural/signature/op/width/flag/ABI correspondence across the exported stage records; trusted ingestion of the Rust AST parser and Linux ELF loader remain documented in `docs/M08_ASSUMPTIONS_AND_TCB.md`.
- **Verification**:
  - `tools/replay_m15.sh`: `M15 replay OK (host_correspondence=OK live_certs=4 neg_controls=4)`
  - Axioms: standard Lean axioms only (`[propext, Classical.choice, Quot.sound]`).
  - Negative controls: swapped IR (`add`→`mul`), altered condition (`carry`→`overflow`), altered typed operand width (`8`→`64`), and wrong ABI register (`rdi,rsi`→`rax,rsi`) all rejected.
