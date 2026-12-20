# HOVA R00–R12 Scoped Audit Report

- **Decision**: **`HOLD`** (`release_authorised: false`, `independence_status: BLOCKED`)
- **Owner / Roles**: Gemini Neon Medium (planner) → Gemini Helium Medium (executor)
- **Base Commit / Rollback Point**: `798ca69eeee5051b468cf144322f1c4e6717f89b`
- **Canonical Input Manifest SHA-256 (at R00 freeze)**: `bbb3addd42483801eb400598ee0aef9f909f7a3f46aa750f02d227802a841352` (391 files)
- **Requirements Index SHA-256**: `cbed994ef80cb0462a3b4f4488b515b8eaf5408b06d01b7fda5c70bd775a2b4a`
- **Tool Versions**:
  - Rust: `rustc 1.102.0-nightly (5f4effd57 2026-11-13)` / `cargo 1.102.0-nightly (ede6cefea 2026-11-11)`
  - Lean: `Lean (version 4.37.1, x86_64-unknown-linux-gnu, commit 6be762c4573d467cf3159beda61a8e74cc269a36, Release)` / `Lake version 5.0.0-src+6be762c (Lean version 4.37.1)`
  - Binutils/NASM: `GNU ld (GNU Binutils) 2.44` / `NASM version 2.16.03 compiled on Jun  9 2025`
  - Python: `Python 3.14.10`
- **Exclusions & Deferred Features**: `relaxedWeakMemory`, `riscv64Target`, `aarch64Target`, `avx512` (all strictly denied `rc=3`, zero artifacts). No M22 work, no push, no release publication.

## Status Summary (A1–A7 and R00–R12)

| ID | Status | Key Evidence |
|---|---|---|
| R00 | COMPLETED_LOCAL | `inputs.json`, `authority.json`, `obligations.json` (143/143 + 2/2 neg controls), `/tmp/hova_r00_authority`, `/tmp/hova_r00_witness` |
| R01 / A4.1, A4.2, A7.1, A7.2 | COMPLETED_LOCAL | `r01_baseline_probe.log`, `r01_post_fix_probe.log` (26/26), `r01_a4_corpus_gate.log` (11/11), `r01_a4_evaluator_challenges.log` (13/13) |
| R02 | COMPLETED_LOCAL | `r02_capability_matrix.json`, `r02_bootstrap_whitelist.json`, `r02_deferred_and_m13.log` (14/14) |
| R03 / A2 | COMPLETED_LOCAL | Real 5-field `operandTag` emitted across AST/SIR/MIR, `ComposeCheck.lean` rejects 4-field ops; `r03_replay_m15.log`, `r03_a2_mutations.log` |
| R04 | COMPLETED_LOCAL | Atomic staged write-and-rename in `driver.rs`; `r04_atomic_publish.log` (6/6) |
| R07 / A5 | COMPLETED_LOCAL | Pinned `APPROVED_PROOF_ROOT_SHA256` + fail-closed `rc=4` in `hova build --opt`; `r07_proof_authority.log` (9/9), `r07_replay_m19.log` |
| R08 / A3, A6 | COMPLETED_LOCAL | `r08_replay_m17.log` (13/13 axioms), `r08_a3_requal.log` (7/7), `r08_replay_all.log` (22/22) |
| R08 / A1 | **UNPROVEN** | `r08_replay_m18.log` (17/17 axioms, bounded theorem only over `AdmittedProg`) |
| R08 / A7 | **INDEPENDENCE_BLOCKED** | Local adjudicator repaired; external independent CI authority absent |
| R05, R06, R09–R12 | **UNPROVEN_OPEN_BACKLOG** | Contracts/VCGen, full backend qualification, bootstrap self-hosting & DDC remain open |

## Strongest Proved Theorem & Unproven Edges

- **Strongest proved theorem**: `connected_semantic_preservation_checkedAddU8` in `formal/Compose/Connected.lean` (all 65,536 `(u8, u8)` pairs with bound `CERT_VERSION 3` certificate; cross-pairing theorems proved; zero `sorry`/`admit`/`axiom`/`partial`/`unsafe`/`native_decide`).
- **Unproven edges**:
  1. General AST→x86-64 semantic preservation outside `AdmittedProg` (A1).
  2. Direct Lean ELF64 byte header/PHDR parsing in `Connected.lean`.
  3. Full 16/32/64-bit arithmetic pairs, `div`/`rem`/shifts, spills > 3 scratch slots (A3).
  4. User contracts/ghost erasure/VCGen (R05–R06) and self-hosting/DDC/cross-epoch rebuild (R09–R12).
  5. External independent CI authority (`independence_status: BLOCKED`).

## Reproducible Commands

```bash
# Packet & R00 checks
(cd R00-R12 && sha256sum -c SHA256SUMS && python3 -I -B tools/selftest.py)
python3 tools/check_r00_obligations.py evidence/r00_r12/obligations.json R00-R12/contract/requirements.json

# R01-R07 suites
python3 tools/test_r01_judges.py
ELAN_HOME="$HOME/.cache/m00/elan-home" bash tools/test_a4_corpus_gate.sh
ELAN_HOME="$HOME/.cache/m00/elan-home" bash tools/test_a4_evaluator_challenges.sh
python3 tools/test_r02_semantics_and_deferred.py
python3 tools/test_r03_canonical_ir_a2.py
python3 tools/test_r04_atomic_publish.py
python3 tools/test_r07_proof_authority.py

# R08 full M00-M21 replay
ELAN_HOME="$HOME/.cache/m00/elan-home" HOVA_RUN_ID="r08-final-replay" bash tools/replay_all.sh
```
