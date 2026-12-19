# M00 | Proof-tool and machine-model qualification
## Execution instructions for SubQ Savant 1.4

Execute M00 in the authorised language project workspace. Deliver a runnable proof experiment, replayable evidence and a decision. Stop before M01. Use International English for project files. Human-Oriented Verified Assembly is a working description. Preserve existing project names and conventions.

### 1. Pin the inputs before editing

| Input | Required revision or SHA-256 |
|---|---|
| Human_Oriented_Verified_Assembly_Implementation_Blueprint_v0.1.md, Library revision 1, sections 2.2, 3, 7–9, 11, 13 | 24c0735b730dd85a1318dff3735de1031be7c8aeb44bbb0e8ae220a69abbd997 |
| Human_Oriented_Verified_Assembly_Specification_v0.1.md, sections 0, 2–5, 9–10 | 67f9d293f2ace49c669a547d2615f724ba7167303009150fa810fb19a363aa9b |
| [SES](https://github.com/dzul-x64/software-engineering-standard/tree/241a33ba767c1869da1c7579b3721fe433510763) | 241a33ba767c1869da1c7579b3721fe433510763 |

Read applicable AGENTS.md and record starting revision, dirty files and target environment. Read SES software-selection-standard/specification/{SSS,LSS}.md, especially LSS-09. Use testing-standard and audit-standard specifications, applicable canonical rules.yaml entries, risk profiles and audit-standard/evidence/REPORT-TEMPLATE.md. Map applicable resource, failure, code structure, comment and documentation rules to touched components. Identify exclusions. SES tool suggestions carry no automatic approval.

Match the source contract to the specification and the execution gates to the blueprint. Resolve missing inputs from authorised copies. For a digest difference inspect the actual diff and record it. Never silently substitute a stale blueprint or change the approved semantics. Continue unaffected work and mark conflicting or unavailable obligations unresolved. Do not edit SES, unrelated files, user changes or the upstream specification. No publishing, global configuration changes or broad scaffolding.

### 2. Work in one bounded experiment

Reuse an existing equivalent layout or place work under experiments/m00/. Provide a README, pinned environment manifest, formal sources, executable host prototype, independent oracle, tests, replay entry point, evidence manifest, audit report and decision record. Keep large caches and third-party tool installations outside source control. Record exact paths in README.

Maintain a seven-row ledger G1–G7 with claim, failure case, tool, source/theorem, replay command, evidence digest, outcome and limitation. Start UNPROVEN. Update after real executions. On interruption resume from the earliest invalidated row. Do not regenerate passing work unless a relevant input changed. For each failure retain the smallest reproducer, correct the cause, rerun affected checks and log remaining blockers. Never loosen a gate to obtain a pass.

Exclude a general lexer, parser, optimiser, allocator, object writer, linker, CLI suite, language renaming and M01–M13 implementation. A tiny typed AST fixture, constrained allocation witness and narrow byte emitter/checker are sufficient. The external linker remains part of the later hybrid backend. M00 does not certify ELF.

### 3. Compare proof paths using the same experiment

1. Inspect local tools, licenses, supported targets and resources. Pin exact versions, source revisions, hashes, tool features and installation/replay commands. Provision missing tools in an isolated project-local environment when available. Avoid unreviewed install scripts. Record actual failures and try viable alternatives.
2. Evaluate ACL2/x86isa first. Compare a Rust-oriented Verus route and assess Rocq and Lean 4 for the same obligations. Consider Sail x86 only after checking actual form and mode coverage. Screen each route for machine semantics, host correspondence, byte validation and proof composition. Run a comparable proof witness for viable alternatives. Document precise early elimination evidence if a route cannot meet a required gate. Distinguish unavailable, untested, failed and qualified. Never report a documentary comparison as an executed proof.
3. For each candidate record exact theorem scope, proof-check results, trusted computing base (TCB), axioms, unresolved gaps, model compatibility, licence, installation reproducibility, effort, elapsed time, peak memory, host requirements and raw logs. Use unknown for unavailable measures. Keep workload and configurations comparable. Prefer the smallest defensible TCB and maintainable verified interfaces among qualified routes. Document why each alternative was excluded or deferred.
4. Select one proof authority only after it meets all seven gates. An inter-tool translation must have a justified correspondence. Treat an unchecked translation, extracted executable, solver or host bridge as a named trust assumption where applicable. An assumed central correctness theorem fails qualification.

Reference starting points: [ACL2 x86isa](https://acl2.org/doc/index-seo.php?xkey=X86ISA____INTRODUCTION), [Sail](https://github.com/rems-project/sail), [Verus](https://github.com/verus-lang/verus), [Rocq](https://rocq-prover.org/), [Lean](https://lean-lang.org/). Pin actual revisions used. Compare the qualified instruction forms with the relevant AMD or Intel manual sections.

### 4. Freeze the observable contract

Use two typed u8 inputs a and b and two distinct operations. Let s be their exact mathematical sum in 0..510. Checked returns Value(s) for s < 256 and Trap(Overflow) otherwise. Wrapping returns Value(s mod 256). Observe the outcome tag before the payload. Value(0) differs from a trap. Include a conditional path, result transfer and a live value that survives a conflicting register use.

| a | b | Checked | Wrapping |
|---:|---:|---|---:|
| 0 | 0 | Value(0) | 0 |
| 127 | 1 | Value(128) | 128 |
| 255 | 0 | Value(255) | 255 |
| 255 | 1 | Trap(Overflow) | 0 |
| 250 | 10 | Trap(Overflow) | 4 |
| 255 | 255 | Trap(Overflow) | 254 |

Specify machine entry, mode, initial registers/views, allowed feature set, byte region, valid targets, memory and frame preconditions, live outputs, permitted clobbers, return and trap observation. A bounded trace may stop at a designated trap location when the contract and mapping justify it. Do not claim OS signal delivery. Use a baseline x86-64 subset without implicit host features. No AVX2 requirement. Treat a timeout, unrelated fault or model error as a test failure.

### 5. Implement the seven gates in order

| Gate | Required work | Acceptance evidence |
|---|---|---|
| G1 | Define small-step rules, a typed evaluator and terminal observations. | Checked theorem for both operations over all valid input pairs, including progress to a terminal outcome and agreement with the evaluator. |
| G2 | Lower both operations into the qualified x86 model. Model width, unsigned carry, conditional branch, result and trap. | Checked simulation with explicit state relation, permitted internal steps and preservation of observable behaviour. Prove defined inputs reach the intended outcomes. Include a witness that preconditions are satisfiable. |
| G3 | Implement one constrained virtual-to-physical assignment with an interfering live interval or clobber. | Prove live-value preservation across the boundary, including relevant register-view aliases. Show an invalid mapping is rejected or violates the relation. |
| G4 | Emit real x86 bytes for at least one complete sequence. | Prove the qualified decoder maps those bytes at the stated offsets to the intended instructions, lengths, operands and branch targets. Compare independently with a disassembler where available. |
| G5 | Validate a bounded byte artifact against the proved intent. | Check a soundness theorem for accepted bytes or a direct artifact-specific proof. Bind exact input bytes, entry and extent. Reject unsupported forms, missing bytes and unexpected control transfers. List remaining ELF, relocation, loader, entry and OS obligations. |
| G6 | Connect the actual runnable host output to G1–G5. | Prove implementation correspondence or feed the actual emitted bytes into a sound formally checked validation path. Bind the original typed fixture and expected operation independently of emitter output. Record the byte ingestion path and trust assumptions. Demonstrate that swapping the artifact invalidates acceptance. |
| G7 | Run independent exhaustive comparisons and negative controls. | Replayable counts and zero mismatches, all required rejection reasons observed, with independent expected outcomes and distinct evidence for tests and proofs. |

A practical G6 route is an untrusted minimal emitter plus a proved checker over a finite set of supported byte forms. Prove the accepted forms implement the independent intent. Check the exact bytes actually consumed and retain them. A digest alone establishes identity only. Do not hard-code acceptance of a hash, compare two copies of the emitter, or prove a model that never receives the produced bytes. Bound and disclose any trusted loader or conversion step. No requirement to execute untrusted machine code natively.

### 6. Challenge the evaluator as well as the implementation

Use an independent widened-integer oracle with explicit range comparison and remainder. Do not reuse the candidate evaluator, overflow helper, lowering, decoder or generated expected outputs. For each operation enumerate a and b from 0 through 255 inclusive. Compare oracle, source evaluator and actual byte-driven machine observation. Document which paths share components. Retain counters for unique pairs, duplicates, omissions, traps, mismatches and unexpected errors separately per path.

| Coverage per complete run | Required count |
|---|---:|
| Unique pairs per operation | 65,536 |
| Checked successful values | 32,896 |
| Checked overflow traps | 32,640 |
| Wrapping successful values | 65,536 |
| Wrapping traps | 0 |
| Total input-operation cases | 131,072 |

Checked successes equal 256 + 255 + ... + 1. Avoid counting repeated paths as extra input coverage. A successful control must pass first. Inject one fault at a time into temporary copies and require rejection at the intended boundary.

- Substitute signed overflow for unsigned carry. The pair (127, 1) exposes the error.
- Remove or invert the overflow branch. Check (255, 1) and (0, 0).
- Overwrite the preserved live value or introduce an overlapping register assignment.
- Truncate a multibyte instruction, redirect a branch beyond the region, or supply a well-formed instruction requiring a disabled feature. Exercise each class separately.
- Swap checked and wrapping artifacts, change an emitted operand byte, remove required evidence and replay stale proof metadata against changed input.
- Deliberately corrupt one expected observation to demonstrate the comparator fails. Check missing and duplicate input coverage independently.

A failure from a missing executable, crash or timeout cannot count as correct rejection. Record expected and observed reason, failing pair or artifact digest, and clean replay after each mutation. Keep proof roots free of placeholders, disabled checks, circular assumptions or undocumented axioms. Inspect actual dependency/assumption reports and replay from clean outputs.

### 7. SES resource and dependency constraints

For each component record its minimal profile, ownership needs, maximum sizes, access pattern and failure contract. Prefer Rust core and no_std for eligible pure helpers. Aim for zero avoidable standard-library use and zero third-party production dependencies. Isolate std in host I/O, process and tooling adapters. Account separately for alloc, proof tools, development tools, build scripts and transitive packages. Preserve correctness and the proof path.

- Represent the two inputs as scalar fields or a fixed pair. Borrow byte slices. Use arrays for fixed-size data, checked caller buffers where a justified bound exists and streaming counters for enumeration. Avoid retaining all results.
- Measure material choices. For usually short growable data, consider SmallVec only with comparative evidence against Vec covering N, N+1, long tails, allocations, aggregate inline footprint and time. Document each dependency's incremental benefit, enabled features and removal cost. No arbitrary caps, silent truncation or unsafe shortcuts.
- When Cargo applies, pin lockfile and toolchain. Run cargo tree --locked -e normal,build,features with the declared target and profile flags. Check dev dependencies separately. Compile eligible helper libraries with --no-default-features. Record actual build features, allocator use and runtime additions. If a different proof host is chosen, supply equivalent evidence and explain the Rust boundary.

### 8. Deliver and stop

Provide one documented command that replays pinned proof checks, emitter, byte validation, independent comparisons, mutation tests and evidence verification in a clean output directory. It must return nonzero for missing required evidence or a failed gate. Keep setup separate. Repeat on clean outputs and compare deterministic artifacts. Explain variable timing and log fields. Record source SHA plus diff digest, inputs, model, tool versions, target, configuration, assumptions, proof IDs, sanitised raw logs, commands, exit codes, timestamps, measurement units, artifact digests and invalidation rules. Keep secrets and local caches out of evidence.

Use the SES AUD report template. Map each claim to invariant, scope, failure case, oracle, evidence ID, replay and limitation. Distinguish independent tests from agent self-review. Record affected components, corrections, regression checks, residual risk and reopening triggers. Identify the exact subset exercised for PO-02/03/05/06/07 and the prototype artifact boundary. Leave full production obligations open, especially PO-08/09/10.

The decision record must name the selected proof authority, machine model and supported forms, implementation language and correspondence path, exact TCB and assumptions, rejected or deferred alternatives and open obligations before linked ELF. If no path qualifies, report no selection. Do not freeze Rust or a proof assistant based solely on availability.

Return one verdict for M00.

- PASS requires one complete checked route through G1–G7, a justified comparative decision, clean replay, LSS-09 evidence and scoped audit. This qualifies the bounded experiment only.
- FAIL applies when a demonstrated defect remains in the proposed route. Preserve the counterexample and failed gate.
- BLOCKED applies when an indispensable tool, input, proof or bridge is unavailable after practical alternatives. State the specific missing capability and shortest reproducible next action. Keep all partial results experimental.

Final response order: verdict and scope, G1–G7 outcomes with evidence paths, exact counts, candidate decision and TCB, dependency exceptions, replay command, remaining blockers. No new milestone, general compiler implementation or certified product claim.
