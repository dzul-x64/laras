# Scoped audit report - M00

## Metadata

| Item | Value |
|---|---|
| Decision | Qualify one proof route for the M00 bounded experiment and record a tool decision |
| Owner | M00 executor (single agent) |
| Mode | Read/write inside the authorised workspace; no publishing |
| Baseline | Workspace with the three supplied Markdown inputs only; no VCS |
| Candidate | `experiments/m00` as written by this run |
| Candidate diff digest | No VCS in the workspace; source identity is by file digests and the Lean/Rust builds. `evidence/digests.sha256` pins the evidence artifacts. |
| Configurations | Lean 4.37.1 (core only); Rust 1.100.1 release; Rocq 9.0.0; ACL2 8.7/SBCL 2.6.11; Verus 0.2026.12.13 |
| Input manifest identity | Blueprint `24c0735b...d997`; Specification `67f9d293...aa9b`; SES commit `241a33ba...0763` |
| Oracle version | `m00_host::oracle` - widened `u16`, explicit range compare and remainder, in-tree |
| Environment | Void Linux, Linux 6.18.68_1, x86-64, 4 cores, 11 GiB RAM (`env/manifest.md`) |
| Exclusions | General language implementation, ELF/linker/loader/OS/hardware claims, M01-M13 |
| Assumptions | A1: the supplied specification and blueprint semantics are the intended contract. A2: the pinned tools behave as their official implementations. A3: real hardware is out of scope. |
| Budget | One bounded experiment; no fixed wall-clock budget declared |
| Acceptance limits | G1-G7 must be checked or executed for the supported subset; alternatives need a comparable witness or documented early elimination |

Risk profiles applied: `baseline` and `decision` from
`audit-standard/risk-profiles.yaml` (a checker determines acceptance). The
`critical` profile is not triggered: the experiment has no irreversible
effects and no production data.

## Claim ledger

| Claim | Invariant and scope | Failure case | Required method and independent oracle | Evidence ID and replay | Status and limitations |
|---|---|---|---|---|---|
| C1 | The two supplied inputs are the pinned revisions. | A stale or silently substituted input. | SHA-256 comparison against the required values. | E0: `sha256sum` of both files equals the table in `env/manifest.md`. | PASS |
| C2 (G1) | Progress, determinism and fixture agreement with the evaluator for both operations and all pairs. | Stuck state, non-unique successor, evaluator disagreement. | Machine-checked Lean proofs; the evaluator is a separate structural function. | E1: `lake build`; `M00/Source.lean`. | PROVEN for the tiny AST. No parser or general expression language. |
| C3 (G2) | The six-form x86-64 subset executes the intent: width, unsigned carry, branch, result and trap. | Wrong width/flag/branch/trap. | Checked simulation over `MStepStar`, symbolic in `a` and `b`, plus satisfiable preconditions; independent x86isa model execution of the same bytes as a supplementary check. | E1, E13; `M00/Simulation.lean`, `M00/Machine.lean`, `formal/x86isa/Witness.lisp`. | PROVEN for the hand-written model, cross-checked against x86isa on six representative cases (both terminal paths). No memory operands. |
| C4 (G3) | One interfering assignment preserves the live value across a clobber boundary; aliases are respected. | Overlapping assignment loses a live value; EAX write clobbers AH. | Checked preservation theorem and checked rejection/counterexample. | E1; `M00/Alloc.lean`. | PROVEN for two live values and one boundary; not a general allocator. |
| C5 (G4) | Emitted bytes decode at the stated offsets to the intended instructions, lengths, operands and branch targets. | Wrong opcode/length/immediate/displacement. | Checked decode-after-encode; independent objdump and NASM comparison. | E1, E8 (`objdump.log`), E9 (`nasm-compare.log`). | PROVEN for six forms. `int3` is a bounded trap marker, not an OS signal contract. |
| C6 (G5) | Accepted bytes imply the proved intent and the contract outcome; unsupported/missing/swapped bytes reject. | Unsupported form, truncation, wrong program, wrong target. | Checked validator soundness plus checked negative theorems. | E1; `M00/Validator.lean`. | PROVEN for the in-memory bounded artifact. ELF/loader/entry/OS obligations remain open. |
| C7 (G6) | Actual host-emitted bytes are accepted only through the sound validator; fixture binding does not depend on the emitter; swapping invalidates acceptance. | Hash-only acceptance; swapped artifact accepted; parser silently changes the fixture. | Runnable compiled checker over the full artifact; checked `checkLine_sound`; host-side swap and mutation controls. | E2 (`host-exhaustive.log`), E3 (`lean-checker.log`): 131,072 accepted, 0 rejected. | PASS as executed + PROVEN soundness. Trust: Lean compiler/runtime, bounded line parser, file I/O. |
| C8 (G7) | Required counts with zero mismatches; every required negative class observed; no repeated path counted as coverage. | Count mismatch, hidden mismatch, missing/duplicate pair, control that does not reject. | Exhaustive enumeration with three paths; 23 controls; separate coverage checker. | E2, E4 (`cargo-test.log`). | PASS. Concrete testing complements but never replaces the proofs. |
| C9 | The proof-authority decision is justified for this bounded experiment. | Choosing a tool by availability alone or reporting a documentary comparison as an executed proof. | Per-candidate witness, TCB and limitation review; x86isa model execution as an independent machine-model check. | E5-E7, E12, E13; `DECISION_M00.md`. | QUALIFIED for the bounded slice. x86isa is qualified as a model reference, not selected as the single authority (see below). |
| C10 | Dependencies and representation follow LSS-09: zero external packages, fixed buffers, `no_std` pure core. | Unjustified dependency, arbitrary cap, silent truncation. | `cargo tree` and metadata inspection; `--no-default-features` build; code review of buffers. | E10 (`cargo-tree.log`): no dependencies for normal/build/dev. | PASS. SHA-256 and the fixed `[u8; 12]` byte buffer are in-tree, justified by the no-dependency goal. |
| C11 | Independent review by someone other than the author. | Self-review presented as independent. | A separate reviewer or agent would have to inspect the result. | None. | UNPROVEN. This report is agent self-review; the oracles are independent of the implementation under test, the reviewer is not independent. |

## Evidence records

| ID | Command / fixture | Expected | Observed | Artifact and digest |
|---|---|---|---|---|
| E0 | `sha256sum` of the two inputs | Required digests | Exact match | `env/manifest.md` |
| E1 | `cd formal/lean && lake build && lake build m00_check` | All theorems check | `Build completed successfully (25 jobs)`; clean library build 17,716 ms, checker build 20,310 ms | `logs/lean-build.log`, `b81c7136...c8af` |
| E2 | `cd host && cargo run --release -- ../replay-out/artifact.cases` | Required counts, zero mismatches, all controls pass | 131,072 cases; checked 32,896/32,640; wrapping 65,536/0; mismatches 0; 23/23 controls | `artifact.cases`, `c5f5757e...3f62`; `logs/host-exhaustive.log`, `d256b486...92d0` |
| E3 | `m00_check < artifact.cases` | Every line accepted | `accepted=131072 rejected=0`, exit 0, 956-1,931 ms | `logs/lean-checker.log`, `aeaa4c91...e1af` |
| E4 | `cargo test` | Unit tests pass | 4 passed, 0 failed | `logs/cargo-test.log`, `f1a992cf...d2ac` |
| E5 | `coqc Witness.v` (Rocq 9.0.0) | Checked arithmetic witness | `Witness.vo` produced, 10,342 ms | `logs/rocq-witness.log`, `26375def...6b83` |
| E6 | `verus witness.rs` (Verus 0.2026.12.13) | Checked arithmetic witness | `2 verified, 0 errors`, 16,063 ms | `logs/verus-witness.log`, `01ccd494...cf57` |
| E7 | `saved_acl2 < Witness.lisp` (ACL2 8.7) | Checked arithmetic witness | `:M00-ACL2-WITNESS-OK`, zero ACL2 errors, 1,350 ms | `logs/acl2-witness.log`, `fc641fc0...67ff` |
| E8 | `objdump -D -b binary -m i386:x86-64` on `b0 c8 b3 37 00 d8 72 01 c3 cc` | The intended six instructions, `jb 0x9` | Exactly that | `logs/objdump.log`, `be5fe117...e94f` |
| E9 | NASM assembly of the equivalent source | Same ten bytes | `bytes_identical` | `logs/nasm-compare.log`, `d5dc9e52...afe8` |
| E10 | `cargo tree --locked -e normal,build,features` and `-e dev` | No dependencies | Only `m00-host` | `logs/cargo-tree.log`, `31c07a1b...b52f` |
| E11 | `#print axioms` on the main theorems; scan for `sorry`/`admit`/`axiom`/`partial`/`unsafe`/`native_decide` | Only Lean's standard kernel axioms | `propext`, `Classical.choice`, `Quot.sound` on some theorems; no custom axioms, no placeholders, no `native_decide` | `logs/lean-axioms.log`, `4b38891f...9374` |
| E12 | x86isa certification (`make JOBS=2 X86ISA_EXEC=t ACL2=saved_acl2`), resumed from a persistent cache | A certified x86 model | `machine/x86.cert` and `tools/execution/top.cert` built; `make` exit 0 at 2026-12-19 20:54 UTC | `logs/x86isa-certified-tail.log`, `b4896a9e...6dd7`; earlier terminated attempt `logs/x86isa-attempt.log`, `66f2f2de...bf6b` |
| E13 | x86isa concrete execution of the actual bytes (`formal/x86isa/Witness.lisp`, 4 instructions per case) | AL/CF/RIP as the contract says | 6/6 `:OK`: (200,55)->255/0/8; (127,1)->128/0/8; (255,1)->0/1/9; (0,0)->0/0/8; (250,10)->4/1/9; (255,255)->254/1/9; assertion `:PASSED` | `logs/x86isa-witness.log`, `de71853f...6ad3` |

## Control and mutation table

All 23 controls pass in the host run (E2). The required classes:

| Control or mutation | Intended rejection | Observed reason | Final verdict |
|---|---|---|---|
| Valid artifact (control) | None | Accepted; oracle, evaluator and machine agree | PASS |
| Signed overflow substituted for unsigned carry | Wrong trap at (127, 1) | Mutant traps where the oracle returns `Value(128)` | PASS (exposed) |
| Overflow branch removed | Wrong value at (255, 1) | Mutant returns `Value(0)` where the oracle traps | PASS (exposed) |
| Overflow branch inverted | Wrong trap at (0, 0) | Mutant traps where the oracle returns `Value(0)` | PASS (exposed) |
| Valid AH/AL assignment | None | Live value preserved | PASS |
| Overlapping AL/AL assignment | Lost live value | Second write overwrites the first | PASS (rejected by the interference rule) |
| EAX write over AH | Lost live value | Byte 1 is overwritten | PASS (rejected by the view rule) |
| Truncated multibyte instruction | Decode error | `Truncated` | PASS |
| Branch redirected beyond the region | Rejection | `WrongProgram` at the intent boundary (displacement is pinned there); `branchOK` remains an independent required condition | PASS |
| Well-formed instruction requiring a disabled feature (VEX) | Rejection | `BadOpcode` | PASS |
| Swapped checked/wrapping artifacts (both directions) | Rejection | `WrongProgram` | PASS |
| Changed emitted operand byte | Rejection | `WrongProgram` | PASS |
| Removed required evidence | Rejection | `Missing(1)` | PASS |
| Stale proof metadata against changed input | Rejection | `Stale(2)` | PASS |
| Corrupted expected observation | Comparator failure | `Mismatch` | PASS |
| Missing input coverage | Rejection | `Missing(0)` | PASS |
| Duplicate input coverage | Rejection | `Duplicate(7)` | PASS |

## SES rule mapping (touched components)

| Rule | Component | How it is addressed |
|---|---|---|
| SSS-03/05, LSS-02/04 | proof-tool selection | Version, licence, provenance and limitation recorded per tool; primary docs are not treated as correctness evidence |
| LSS-09, RMS-003/007/008/009 | Rust host, byte buffers | Zero external packages; `no_std` core; caller buffers; fixed `[u8; 12]`; bounded loops; no arbitrary caps or silent truncation |
| RMS-004, RMS-035 | machine and validator | Every terminal path explicit (value/trap/error); claims bounded to the supported subset |
| RMS-031 | bridge | Trust boundary documented (compiled checker, parser, file I/O) separately from the proved validator |
| TS-001/002/004/007/010 | test design | Contract first; independent oracle; boundary cases; exhaustive finite domain instead of sampling |
| TS-016/022 | failures | Failure classes asserted with reasons; malformed/truncated/oversized inputs rejected |
| TS-026/034/035 | evidence | Exact commands, versions and raw logs retained; PASS/FAIL/UNPROVEN separated; no skipped check reported as pass |
| CSS-003/005/006/009/010/016/021 | host and formal code | Typed domain states, explicit alternatives, no hidden mutation, dependency boundary at zero, precise types (`Fin 256`, `u8`) |
| CS-002/004/005/006/013 | source comments | Contracts and invariants documented; no signature parroting; no unsupported guarantees; unsafe/unchecked boundaries (none in Rust core apart from indexing) not claimed |
| RDS | `README.md` | Scope, exact paths, commands, status and limitations recorded |

Inherited exclusions: SES profiles for Python/TypeScript/Dart/Go are not
applicable; no network service, persistence or concurrency exists in M00.

## Proof-obligation subset

| Obligation | Exercised subset | Status |
|---|---|---|
| PO-02 static analysis | Typed fixture only: types are `Fin 256` and `Option Outcome`; no language checker | PARTIAL (fixture)
| PO-03 source → IR | No IR exists; G1's step semantics is the analogue | NOT EXERCISED
| PO-05 ISA lowering | Six instruction forms, 8-bit add/carry/branch | BOUNDED PROVEN
| PO-06 allocation/frame | One register, two live values, one clobber boundary; no frame | PARTIAL
| PO-07 encoding | Six forms; decode-after-encode | BOUNDED PROVEN
| PO-08 object | None | OPEN
| PO-09 link validation | None | OPEN
| PO-10 composition | None | OPEN
| PO-11 interfaces | None | OPEN

Prototype artifact boundary: an in-memory/list byte sequence with a checked
validator and a compiled checker. No ELF file, no linker, no loader, no
entry point and no OS contract are claimed.

## Comparative result

| Candidate | Actual evidence | TCB / gaps | Status |
|---|---|---|---|
| ACL2 + x86isa | ACL2 8.7 built; arithmetic witness checked (E7). The x86isa model is now certified in this environment (`machine/x86.cert`, `tools/execution/top.cert`; E12) after resuming from a persistent cache across two environment restarts. The actual checked-program bytes were executed on the model for six cases and all AL/CF/RIP observations matched the contract (E13). | ACL2 + Common Lisp + the x86isa books (very large TCB); no Rust correspondence path; no G1-G7 route built in ACL2 | QUALIFIED AS AN INDEPENDENT MACHINE-MODEL REFERENCE for the six supported forms; NOT SELECTED as the single proof authority because the seven-gate route was not built in ACL2 and the TCB/Rust-correspondence trade-off is worse for this experiment. |
| Rocq | Arithmetic witness checked (E5) | No x86 model in this environment | WITNESS QUALIFIED; route not qualified |
| Verus | Arithmetic witness checked (E6) | No x86 machine model; SMT solver is trusted | WITNESS QUALIFIED; route not qualified |
| Lean 4 | Full G1-G7 bounded route checked (E1-E3) | Small hand-written machine model; Lean kernel/compiler trusted | QUALIFIED for this bounded experiment |
| Sail | Not installed. Documentary screen: the old Sail x86 model is a 32-bit user-mode fragment and has not been ported to revised Sail; the 2026 sail-x86 specification is comprehensive but not provisioned here. | No checked witness | UNTESTED / deferred; not a proof |

## Corrections and regression checks

- The signed-overflow mutant initially reused the post-add AL value, so it was not exposed at (127, 1). Corrected to compute signed overflow from the pre-add operands; the control now fails as intended. This is a mutant bug, not a product bug, but it is retained as evidence that the control is meaningful.
- The branch-redirection control initially expected `BranchTarget`; the strict intent check rejects it earlier as `WrongProgram`. The expectation was corrected and the reason recorded rather than weakening the check.
- After the environment restart, the artifact was regenerated and its SHA-256 again equalled `c5f5757e...3f62`, and the full checker again accepted 131,072 lines. This is a clean replay of the deterministic artifacts.

## Remaining risks, rollback and reopening

Residual risks:
1. The x86 machine model is hand-written and tiny; it has no memory operands, no ELF and no hardware validation. It cannot certify x86-64.
2. The Lean compiler/runtime and the line parser are trusted when executing the checker. The parser is not formally verified.
3. No independent human/agent review has occurred (C11).
4. The artifact is not a linked executable; PO-08/09/10 and the Linux entry/OS contract remain open.
5. The proof decision is scoped to this experiment; it does not freeze Rust or Lean as the final project authorities.

Rollback: delete `experiments/m00`; no other files were touched and no
global project configuration changed (proof tool installations live outside
the repository).

Reopening triggers: a changed input digest; a changed instruction form; a new
x86 model candidate that certifies; a machine restart that invalidates logs;
any counterexample in the counts; any change to the oracle or the evaluator.

## Reviewing authority

No independent reviewer has reviewed this report. It is an agent
self-review, with independent oracles inside the experiment. Any statement
of "qualified" here is scoped to this report and does not authorise
publication or a default change.
