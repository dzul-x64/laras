# M00 Revalidation & Remediation Checkpoint

**Date:** 2026-12-19  
**Base HEAD:** `8a5a96cedf1925fbfa2cbfce4b637042c8612c7c`  
**Status:** **PASS** (bounded M00 experiment; remediated and independently reviewed)  
**Assurance label:** experimental (bounded 6-form in-tree subset; no ELF/linker/OS/hardware claim)  
**Next milestone:** **M01 / PO-01** (frozen grammar subset, indentation lexer, parser, AST, canonical formatter)

## Roles Actually Executed
- **Neon Medium** (orchestrator / implementer): M00 baseline snapshot, remediations across Lean & Rust & `replay.sh`, evidence probes, replay, checkpoint.
- **Helium Medium** (`Gemini Helium (Medium)` subagent):
  - Pre-remediation independent verifier (`1de2f483-3104-4631-85e9-ae879f75c103`): confirmed 4 structural gaps + partial evidence-path gaps.
  - Post-remediation independent reviewer (`b0c5c3bb-9421-472c-9696-3634e184fa37`): **Overall Verdict: PASS**, zero blocking defects, 5 non-blocking residual risks documented below.

## Root Input Digests Verified
| File | SHA-256 | Match |
|---|---|---|
| `Human_Oriented_Verified_Assembly_Specification_v0.1.md` | `67f9d293f2ace49c669a547d2615f724ba7167303009150fa810fb19a363aa9b` | exact |
| `Human_Oriented_Verified_Assembly_Implementation_Blueprint_v0.1.md` | `24c0735b730dd85a1318dff3735de1031be7c8aeb44bbb0e8ae220a69abbd997` | exact |
| `M00_Proof_Tool_Qualification_SubQ_Savant_1.4.md` | `ab85789ddf8cc589bf78a6a3e7a9ed10cec8f1a71856753ba932aa6401c8c454` | pinned |

## Toolchain Verified
- Lean `4.37.1` (`ELAN_HOME=/home/da578/.cache/m00/elan-home`)
- Rust / Cargo `1.100.1` (`host/rust-toolchain.toml`, zero external packages via `cargo tree --locked`)
- GNU objdump `2.44`, NASM `2.16.03`
- Optional historical witnesses replayed in `replay.sh`: Rocq `9.0.0`, Verus `0.2026.12.13`, ACL2 `8.7` (x86isa 6/6 cases retained in `logs/x86isa-witness.log`)

## Remediated M00 Gaps
1. **Batch acceptance (`M00/Check.lean`, `Check.lean`, `replay.sh`)**:
   - Separated `--line` from default `--batch` mode.
   - `--batch` rejects empty input, blank lines, malformed lines, rejected lines, duplicate `(op, a, b)` pairs, and incomplete batches (`accepted != 131072`).
   - `replay.sh` Step 3 asserts exact output `accepted=131072 rejected=0 coverage=complete`.
2. **Invalid PC misclassification (`M00/Machine.lean`, `M00/Simulation.lean`)**:
   - Added `Fault { invalidPc, badTarget }` and `ExecOutcome { value, trap, fault }`.
   - Absent instruction now halts with `.fault .invalidPc` (never `.trap .overflow`).
   - Proved `invalid_pc_is_fault`, `checked_no_fault`, `wrapping_no_fault`.
3. **Byte-relative branch semantics (`M00/Encoding.lean`, `M00/Validator.lean`, `host/src/lib.rs`)**:
   - Added `stepDecoded` / `MStepDecodedStar` in Lean and updated Rust `execute` to step by byte offset with signed `rel8` decoding.
   - Backwards (`0xFE`) and interior/out-of-bounds targets halt with `.fault .badTarget` / `MachineError::BadTarget`.
   - Strengthened `branchOK` / `validate_bytes` to enforce `disp >= 0` and exact instruction-boundary lookup.
   - Proved `byte_checked_simulation`, `byte_wrapping_simulation`, `backwards_rel8_rejected`, `interior_target_rejected`, `byte_backwards_is_bad_target`, and updated `validate_sound` / `checkLine_sound`.
4. **Flags & clobber discipline (`M00/Machine.lean`, `host/src/lib.rs`)**:
   - Modeled `cf` and `of` independently (`flags_127_1`, `flags_255_1`, `flags_0_0`; Rust `distinct_cf_and_of_flags`).
   - Added `flagDisciplineOK` / `flag_discipline_ok` rejecting a second flag-writing op before `jc` consumes the first (`clobber_flag_rejected`).
5. **Evidence-path enforcement (`replay.sh`, `tests/evidence_probes.sh`)**:
   - `replay.sh` uses `--locked` Cargo builds, exact `m00_check` output check, and anchored `required_entries` check against `digests.sha256`.
   - `tests/evidence_probes.sh` verifies all 10 file-level negative controls pass.

## Self-Assessment (Contract Section 6)
- **Strongest plausible counterexample**: `checkBatch` completeness relies on the `caseIndex` bijection and `Array.getD`/`set!` behavior rather than a machine-checked pigeonhole proof in Lean.
- **Untested assumption**: `m00_check` still relies on the Lean compiler/runtime and unverified stdin/file I/O.
- **Alternative explanation for passing result**: The 6 x86isa cases confirm only those 6 concrete sequences, not general x86-64 hardware fidelity.
- **Impact on callers**: `m00_check` now rejects incomplete batches by default; single-line callers must pass `--line`.
- **Refuting command**: `./experiments/m00/tests/evidence_probes.sh` and `./experiments/m00/replay.sh`.

## Non-Blocking Residual Risks (from Helium Medium Review)
1. `digests.sha256` check tightened to anchored `awk` exact-line matching (`$1 ~ /^[0-9a-f]{64}$/ && substr($0, 67) == target`).
2. `evidence/logs/*` regenerated for remediated Lean axioms and checker output below; historical ACL2/Rocq/Verus/x86isa logs preserved verbatim.
3. `checkBatch` bijection (`accepted == 131072` with no duplicates ⇒ complete coverage) is inspected rather than formally proved in Lean.
4. Rust `flag_discipline_ok` lacks a dedicated unit test exercising `FlagClobber` directly (covered in Lean by `clobber_flag_rejected`).
5. Instruction-index `Instr.exec (.jc rel)` uses unsigned `1 + rel.val` while `stepDecoded` decodes `signedRel8 rel` (both agree on `checkedProg` where `rel = 1`).

## Next Executable Action
Proceed to **M01 / PO-01**: freeze the minimal grammar subset, indentation lexer, parser, AST, and canonical formatter with Lean proofs (soundness, completeness, round-trip, idempotence) and Rust implementation + Helium Medium independent acceptance fixtures.
