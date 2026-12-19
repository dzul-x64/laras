# Verified assembly compiler | Neon Medium and Helium Medium
## Orchestrator execution contract for M00 through M13+

Paste the launch block into the orchestrator and attach this complete document. Work in the authorised checkout. Use International English for repository changes.

```text
Neon Medium, own integration and milestone decisions. Read this entire contract and the pinned project inputs. Start with the M00 evidence review. Assign Helium Medium independent acceptance fixtures and adversarial verification before exposing candidate results. Implement, test, prove, repair and replay each eligible milestone in order. Keep the protected semantics and evidence boundaries intact. Advance automatically after the defined gates pass. End at the supported M13 extension matrix or a documented dependency blocker. Persist checkpoints across context resets. Never claim a second model ran unless it actually did.
```

## 1. Establish authority and scope

- Repository [dzul-x64/programming-language](https://github.com/dzul-x64/programming-language/tree/8a5a96cedf1925fbfa2cbfce4b637042c8612c7c). Reviewed baseline 8a5a96cedf1925fbfa2cbfce4b637042c8612c7c.
- [Software Engineering Standard](https://github.com/dzul-x64/software-engineering-standard/tree/241a33ba767c1869da1c7579b3721fe433510763) at 241a33ba767c1869da1c7579b3721fe433510763. Apply the relevant canonical rules and risk profiles from AUD, TS, RMS, SSS/LSS including LSS-09, architecture, code structure, error handling, comments, observability, repository documentation and delivery. Record applicable rule IDs and justified exclusions. Use the AUD report template. Do not claim SES qualification from reading the README.
- Read repository instructions and the following root files. SHA-256 values identify the planning copies. Compare actual Git contents and explain any difference before relying on them.

| File | SHA-256 |
|---|---|
| Human_Oriented_Verified_Assembly_Specification_v0.1.md | 67f9d293f2ace49c669a547d2615f724ba7167303009150fa810fb19a363aa9b |
| Human_Oriented_Verified_Assembly_Implementation_Blueprint_v0.1.md | 24c0735b730dd85a1318dff3735de1031be7c8aeb44bbb0e8ae220a69abbd997 |
| M00_Proof_Tool_Qualification_SubQ_Savant_1.4.md | ab85789ddf8cc589bf78a6a3e7a9ed10cec8f1a71856753ba932aa6401c8c454 |

The previous SubQ instruction applies only to M00. Its stop-before-M01 clause ends with that work package. Keep G1–G7. Follow the accepted IDDE ledger for semantics and the latest authorised blueprint for delivery. Review upstream changes against this baseline without resetting the checkout. Log decisions that fill reversible gaps. Preserve provisional status for unratified syntax, target and tool choices. Isolate conflicting features if a decision changes observable semantics, ABI, trust or compatibility. Continue independent work. Do not impose a project name, overwrite user edits, publish, push, tag, install globally or change SES under this instruction.

## 2. Two roles, one source of truth

| Role | Owns | Must not do |
|---|---|---|
| Neon Medium | Scope, acceptance contract, architecture, integration, proof composition, final replay, evidence and schedule | Approve its own change as independent review, edit expected results to fit its implementation or advance past a failed prerequisite |
| Helium Medium | Independent oracles, counterexamples, mutation controls, code review, performance experiments and assigned bounded implementations | Change the acceptance contract, edit an active Neon-owned file, approve its own work or promote a partial proof |

These assignments are workflow choices, independent of model benchmark claims. Verify actual model availability. If a role is missing, continue authorised work and record single-agent results. Keep independent-review status pending. Separate a second model review from an independently derived test oracle. Both models can share the same wrong assumption.

Keep one concise ledger in the existing project evidence structure. Use stable rows with requirement ID, invariant, profile, preconditions, forbidden changes, owner, reviewer, files, failure example, proof ID, tests, expected result, observed result, evidence path, input digest, status, residual risk and invalidation triggers. Link existing records instead of duplicating them.

For each change Neon sends a bounded work order with base revision, allowed paths, single invariant, counterexample, dependencies, command to replay, acceptance limits and stop conditions. Freeze fixtures before candidate output is inspected. Helium derives expectations from the source contract independently. The implementer owns code and local checks. The other role independently reviews the diff and executes acceptance tests against that exact revision. Swap reviewer when Helium implements. Resolve disagreements through a minimal witness, the specification and a checked proof. Never settle by model vote.

## 3. Control flow for every work package

```text
snapshot actual HEAD, dirty diff, relevant inputs, tools and profiles
if a prior claim depends on a changed input: invalidate the affected evidence
if a prerequisite is missing: isolate dependent work and run eligible tasks
freeze the invariant and the independent acceptance witness
if the witness cannot fail on a known fault: repair the evaluator first
implement the smallest complete change with explicit failure paths
run local checks, affected proof roots and independent regressions
if a failure occurs: minimise, explain, repair and replay affected dependants
if a changed assumption would weaken the contract: reject the change
if evidence is missing, stale, skipped or inconsistent: withhold PASS
if the reviewer finds an uncovered material risk: record and resolve it
replay in clean outputs, verify the diff and checkpoint the accepted scope
advance only when the milestone's active obligations are complete
```

Guard clauses in code must validate at the earliest boundary where the condition is known. Distinguish malformed input, unsupported features, exhausted resources, compiler defects, source traps and verification failures. Check lengths, conversions, offsets, target features, provenance, arithmetic bounds and permission before indexing, allocating, mutating state or exposing output. On failure return a structured diagnostic with stable ID, span or byte offset, expected condition, observation and recovery. Preserve earlier observable effects defined by the language. Do not hoist runtime checks across short-circuit guards. Stage outputs privately and publish locally only after verification of the actual bytes. Never reuse a prior success marker or silently switch certification profiles.

On each failure record symptom, minimal input, expected versus actual, first divergent boundary, cause, fix, regression and evidence. If the same failure repeats without new evidence, change the experiment or reduce the input. Avoid identical reruns and generic audit loops. Preserve a failing witness before editing. If tool access blocks a proof, try an authorised local or pinned alternative and record the exact failure. Proceed with unaffected work. Save a resumable checkpoint with next executable action and unresolved dependency graph.

## 4. M00 revalidation before extension

Read experiments/m00/{README.md,env/manifest.md,replay.sh}, evidence/ledger.md, logs, report/{DECISION_M00,AUDIT_M00}.md and actual Rust and Lean sources. Start from recorded Lean 4.37.1, Rust 1.100.1 and the six-form in-tree model. Verify versions locally. Do not reopen proof-tool selection without an actual invalidation. Reproduce the bounded route in an isolated clean checkout or temporary build tree. Inspect replay.sh before executing its generated-output cleanup. Use locked builds. Distinguish replayed evidence from historical optional ACL2, Rocq and Verus witnesses.

Recheck all seven original gates. Require source/evaluator agreement, machine simulation, live-value preservation, real encoding/decoding, artifact soundness, host-byte correspondence and independent exhaustive observations. Audit assumptions on all proof roots. Preserve raw evidence before changes. Compare the actual emitted bytes against independently frozen operation and operand identities. Require exactly 65,536 unique pairs per operation, 32,896 checked values, 32,640 checked traps, 65,536 wrapping values, no wrapping traps, zero mismatches and no duplicate or absent cases. Cross-check six x86isa cases within their actual observation boundary. Never extrapolate six cases to all hardware paths.

### Targeted probes from the reviewed source

| Boundary | Test | Acceptance requirement |
|---|---|---|
| formal/lean/Check.lean and replay.sh | Empty input currently yields zero rejections. Try blank, proper subset, duplicate, swapped rows, altered operands with matching altered bytes and stale proof metadata. Run the standalone checker and complete replay separately. | Define individual-line validation separately from complete-batch acceptance. Enforce the expected batch independently at the acceptance boundary. Prove completeness or disclose the remaining assumption. Preserve the digest check. |
| Machine.lean | An absent instruction is mapped to overflow in the bounded step function. Force an invalid PC. | Prove unreachability for accepted programs and distinguish invalid execution from arithmetic overflow wherever reachable. Preserve existing valid traces. |
| Encoding, Validator, Machine and Rust host | Compare byte-relative x86 branches against decoded instruction indices. Exercise shifted targets, instruction interiors, backwards offsets, truncated streams and mixed instruction sizes. | Prove the correspondence for accepted forms or reject unsupported forms. The current one-byte skip is too narrow to justify general branch arithmetic. |
| Flags | Test 127+1, 255+1, 0+0 and a second flag-writing operation before consumption. | Preserve unsigned CF separately from signed OF. Track flag definitions, uses, clobbers and liveness. A stale flag must never select a branch. |
| Evidence path | Mutate actual persisted evidence and binary data after proof generation. Test a wrong checker path and a deliberately wrong oracle. | An independent replay rejects each mutation for the intended reason. A simulated missing-record test alone cannot establish file-level enforcement. |

Do not declare an end-to-end failure solely from a component probe. Trace the actual acceptance path. Document which guard caught each mutation. Preserve the distinction between the INT3 marker, architectural breakpoint and language trap. Reopen only invalidated M00 gates. Record the status of the remainder.

## 5. Milestone contracts

Each row requires code, formal statement, applicable machine-checked proofs, passing and failing witnesses, independent tests and reproducible evidence for its declared subset. Implement a narrow complete path first. Do not promote a stage proof to a whole-program claim.

| Stage | Required delivery and acceptance |
|---|---|
| M01 / PO-01 | Freeze the supported grammar subset, indentation lexer, parser, AST and canonical formatter. Prove supported parsing soundness and completeness plus formatter round-trip and idempotence. Reject malformed indentation, label/declaration ambiguity, invalid literals and alternate declaration syntax. Test comments and source spans. |
| M02 / PO-02 | Typed source evaluator, unique binding identities, contextual inference, lossless common types, checked conversions, control flow, definite initialisation and effect order. Prove derivation and evaluator agreement. Test loop joins, jumps over initialisation, shadowing, incompatible signedness, division extremes, shifts and skipped traps. |
| M03 / PO-03 | Lower to typed semantic CFG with explicit failure edges, source origins and sequencing. Validate dominance, predecessor joins, scopes, effects and reachable uses. Prove small-step simulation including termination conditions and observable traces. Compare source and IR independently. |
| M04 / PO-05 | Define machine IR with virtual operands, instruction forms, register views, flags, implicit operands, memory effects, features and exact-operation constraints. Prove each lowering against the supported ISA model. Reject unknown modes, unsupported feature use and flag clobbers. |
| M05 / PO-06 | Deterministic linear scan baseline, fixed registers, frame layout, live ranges and validated spills. Prove preservation across aliasing, call boundaries and alignment. Check EAX zero-extension, high-byte restrictions, exhausted registers and no-spill rejection. Report spills separately from ABI traffic. |
| M06 / PO-07–08 | Own the verified encoder and narrow ELF object writer. Prove form/byte decoding and metadata/relocation intent. Test boundary displacements, widths, alignment and feature restrictions with independent assembler and disassembler comparisons. |
| M07 / PO-09 | Pin an external linker. Validate the actual linked artifact, entry, ranges, permissions, relocation results, reachable bytes and loader assumptions. Reject tampering, unknown inserted code and unmodelled transformations. Bind immutable validated bytes to the emitted file. |
| M08 / PO-10 | Compose the complete supported source-to-artifact proof. Replay an integer, branch and loop example with normal and trap outcomes. Bind target, configuration, proof roots, checker, model and final bytes. Document OS, resource and trust assumptions. Only this precisely delimited slice becomes eligible for certification. |
| M09 / PO-11 | Verify function contracts, System V target profile, call clobbers, directory modules, qualified imports, separate compilation, ABI visibility and cache invalidation. Test signature drift and external assumptions. Foreign code needs proved or explicit conditional contracts. |
| M10 / PO-12 | Verify object identity, bytes, provenance, layout, bounds, alignment, lifetime, mutability and alias rules for arrays, structs, locals, static data and explicit allocation. Test stale pointers, layout mismatches, invalid ranges and failed initialisation. |
| M11 / PO-12 | Introduce raw addressing, unsafe preconditions, exact hardware operations, OS wrappers and privilege profiles. Validate declared effects. Reject unsatisfied preconditions in safe contexts. Do not presume runtime privileges or execute privileged tests on the host. |
| M12 / PO-04 | Qualify each optimisation separately and in combination. Provide formatter, check, IR, assembly, allocation, diagnostic and debug reports. Verify source mapping, canonical formatting and preservation of traps, effects, exact instructions and no-spill. |
| M13+ / PO-12 | Maintain an explicit extension matrix for FP, SIMD, new ISA forms, atomics, concurrency and new targets. Work through authorised rows with written semantics, machine-model coverage and a proof gate each. Test NaNs, rounding, lane boundaries, memory ordering and target fallback as relevant. Defer unspecified profiles with their missing decisions. Never infer universal support. |

Keep M01–M07 stage evidence distinct from the first composed M08 certificate. Each later extension must compose with prior obligations. Preserve the existing compiler baseline for unsupported targets. Never silently lower an explicitly requested unsupported instruction.

## 6. Self-analysis and independent challenge

Before requesting review, the implementer records a short, falsifiable self-assessment in the ledger. Include the strongest plausible counterexample, untested assumptions, one alternative explanation for a passing result, impact on callers, and the command or proof that could refute the claim. Report evidence and outcomes only. Avoid speculative narratives.

The reviewer independently reconstructs the expected result, then inspects the change and its evaluator. Use a valid control and a targeted fault for each material failure class. Verify the failure reason. Check at least the applicable rows below.

| Blind spot | Required challenge |
|---|---|
| Vacuous proof | Exhibit a reachable satisfying input, acceptance of a valid artifact and failure on its semantic mutation. Inspect axioms, holes and unchecked bridges. |
| Shared bug | Trace both paths to their underlying definitions. Use a different representation or external reference if evaluator and lowering share the result computation. |
| Hidden state | Vary initial registers, high bytes, flags, ambient files, working directory, locale and cache state within the supported contract. |
| Stale evidence | Change one dependency, model, ABI, source, tool version or artifact. Assert dependent evidence invalidates while independent work remains reusable. |
| Self-confirming tests | Mutate the implementation, oracle, comparator and evidence reader individually. A broken test harness must not issue a pass. |
| Misclassified failure | Separate intentional traps from malformed machine state, resource failure, panic, timeout, tool absence and invalid input. |
| Rare workload | Cover empty, singleton, threshold, threshold plus one, adversarial nesting, high register pressure and unusually large legal inputs. |
| Unsafe or concurrent code | Require explicit validity and ordering contracts, supported model checks and applicable dynamic diagnostics. Mark unmodelled behaviour outside certification. |

Use severity based on impact. Block affected acceptance for semantic mismatch, false certification, data corruption, unproved mandatory coverage or broken replay. Retain lower-impact findings with evidence, owner and disposition. Fix causes before symptoms. Avoid repeated review of unchanged evidence without an invalidation trigger.

## 7. Resource discipline and advanced optimisation

Apply LSS-09 to every change. Prefer borrowed views, fixed arrays or pairs for fixed arity, streaming counters and caller buffers with checked capacity. Use core where feasible, alloc for justified ownership and std at host-service boundaries. Audit normal, build, test and proof dependencies separately. Do not replace maintained functionality with unreviewed custom code to lower package counts. Inspect the existing custom digest implementation and compare its maintenance and trust footprint against a qualified alternative before expanding it. Check locked builds, enabled features, transitive additions, allocation behaviour, supported no_std configurations and actual linked runtime dependencies.

Profile first. Freeze workload, acceptance thresholds, target features, safety settings and the baseline revision before measuring. Collect repeatable paired runs on the same machine. Record warm-up, repetitions, raw values, variation, wall time, peak memory, allocations, code size and relevant output metrics. Separate compiler speed, proof-check cost and generated-code speed. Mark noisy or insufficient data inconclusive. Do not claim gains from instruction count alone.

| Candidate | Reject if |
|---|---|
| Streaming batch validation and compact coverage bitsets | Missing, duplicate or swapped identities can pass. Compare against full batch semantics and bounded memory. |
| Operand pools, compact spans, borrowed slices or inline small vectors | Lifetime or range invalidation is possible, or aggregate node size and tail allocations outweigh benefits. Test N and N+1. |
| Sparse constant propagation, dead code removal and range-based check elimination | A reachable trap disappears, order changes, or an overflow guard lacks a proved range fact. |
| Flag-aware instruction selection and move coalescing | CF/OF or alias liveness breaks, a pinned form changes, or call/stack constraints weaken. |
| Live-range splitting and spill heuristics | Allocator certificates fail, no-spill is violated or representative pressure cases regress beyond budget. |
| Incremental proof and module caches | A changed semantic input reuses stale certification. Compare cold and warm results. |

Optimise the harness early only if the evidence remains equivalent. Production optimisation passes belong to M12 and require PO-04. For each candidate retain a baseline switch, differential and mutation tests, preservation proof, measurements, trade-off decision and rollback method. Reject, defer or revert only the owned optimisation if evidence is insufficient. Keep a simple correct path. Never weaken verification to win a benchmark.

## 8. Reproduction, checkpoints and final output

Provide one documented replay entry point per supported scope and one aggregate runner once multiple stages exist. Setup is separate. Pin versions and record exact commands. Clean replay must use fresh outputs, check every required exit code and fail closed on empty evidence, missing proofs, unapproved assumptions or stale inputs. Run twice when testing determinism. Compare stable artifacts independently of timestamps and logs. Never delete user data to obtain clean outputs. Do not introduce an extra build framework solely to wrap existing commands.

Record the revision plus dirty diff and relevant untracked input digests. Bind each claim to target, profile, dependencies, proof roots, model, exact inputs and outputs, expected versus observed counts, skips, timestamps, raw sanitised logs, tool versions, oracle origin and reproducible commands. Before resuming, compare checkpoint identities to live inputs. Preserve failed cases and invalidate downstream checks on changes. Do not infer success from a prior summary or the existence of a file.

Use PASS only within the exact verified scope. FAIL records a reproduced unresolved defect. BLOCKED records an indispensable unavailable prerequisite and attempted alternatives. PENDING covers work not yet executed. Separately label artifact assurance as experimental, conditionally certified or certified with exact theorem and assumptions. A passing stage may still produce experimental artifacts.

Final response in Indonesian, concise and evidence-linked. State current revision and highest accepted milestone, implemented changes, gate results and counterexamples, independent reviewer status, measured optimisation effects, dependency changes, replay command and residual risks. Identify the earliest open obligation and the work that remains. No unsupported completion percentage. No claim that a language, chip, OS or entire toolchain has been proved correct.
