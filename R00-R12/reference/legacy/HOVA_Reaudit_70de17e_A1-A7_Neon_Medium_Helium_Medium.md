# HOVA | Requalification after the 70de17e reaudit

**Neon Medium leads implementation. Helium Medium leads independent qualification. Start on HOLD.**

> Execute this document including Appendix A in the authorised checkout. Repair, prove, test and independently adjudicate A1–A7. Start with a frozen inventory and real negative controls. Continue independent work when a prerequisite fails. Reopen affected claims after every change. Publish no release, start no M22 work and enable no deferred feature. Report HOLD wherever the evidence falls short.

## 1. Authority and scope lock

- Original obligations and baseline are preserved verbatim in Appendix A. SHA-256 of the appended source is 4cf869c4f55beb9037b13c68a7f3cf093572e7d5486cf273e472d090d3c80fab. Its baseline 6a10eaa is the historical reference. Its line numbers and descriptions of defects concern that revision.
- Reproduce the reaudit against [70de17e8be53155b9f2e18d94f9007b1c9c2e63e](https://github.com/dzul-x64/programming-language/tree/70de17e8be53155b9f2e18d94f9007b1c9c2e63e). Repair the actual working revision. Record all three identities separately, including any local changes. Preserve the original audit, both ledgers and failed evidence. Mark the previous 7/7 decision superseded pending requalification.
- Use [SES AUD at 241a33ba](https://github.com/dzul-x64/software-engineering-standard/tree/241a33ba767c1869da1c7579b3721fe433510763/audit-standard) as pinned in Appendix A. Read its complete sources. The controls here supplement that standard. Historical PASS text, example counts and implementation choices cannot authorise a scope change.
- The required set is cumulative. Keep every original positive capability, rejection, test identity, proof obligation and trust limit. For each obligation assign a stable ID and a locator into the original contract or project specification. Split conjunctions into separately observable checks. Mark previously fixed defects as regression obligations. If scope sources genuinely disagree, keep disputed claims on HOLD and preserve both interpretations. Do not resolve conflicts by choosing the weaker one.
- Before inspecting candidate outcomes, Helium freezes the required IDs, allowed input domain, oracle, forbidden outcomes, phase, diagnostic, command, expected unit count, prerequisites, trust boundary and invalidation edges. Neon independently enumerates consumers from CLI to final publication. Reconcile omissions against the specification and historical fixtures. Store the approved manifest digest outside candidate control. Verify its provenance in both roots. Changing the manifest together with the checker cannot authorise a new baseline.
- Reject any reduction in accepted valid cases, reclassification as experimental, added assumption, weaker theorem conclusion, forced optimisation disablement, ignored error, fixture replacement, silent skip, reduced denominator or changed observation granularity. Compare both the enumerated IDs and their meanings. Prove domain coverage for unbounded claims. A supported input rejected by a stronger checker is a regression. New findings get separate IDs and dependency edges.

## 2. Execution protocol

Neon sets up clean roots and the final theorem interface immediately. Helium seals independent expected results and holdouts before receiving implementation results. Use the order A4 → A2/A3/A5/A6 → A1 → A7. Parallelise only disjoint edits. One integrator owns shared driver, proof interfaces and evidence formats. No author adjudicates their own change. Record actual reviewer identity and source of independence.

For each ID retain the unaided historical witness or explicit static gap, valid control, single-fault challenge, restored control and regression on the final candidate. For a historical bug already fixed, replay on the affected revision or induce an isolated equivalent mutation and label it accurately. Require proof that the mutation took effect, reached the intended consumer and changed the expected observation. A failure to reproduce is an investigation result. Never invent a baseline failure. Keep mutants out of production.

Before each handoff record the claim, strongest contrary example attempted, shared assumptions between oracle and implementation, blind spots, first failing edge, evidence and affected downstream IDs. Check guard clauses before mutation, allocation or publication where practical. Preserve diagnostics and atomicity. Review unnecessary allocations and dependency cost under LSS-09 only after correctness. No unrelated redesign or unmeasured speed claim.

## 3. Repair the evaluator first | A4

At 70de17e the direct inventory checks passed in isolation. The eleventh control accepted rc 127 from missing Cargo after the outer prerequisite check was bypassed for diagnosis. This demonstrates a defect in the control. It does not establish that the real aggregate accepted corrupt data.

1. Inspect tools/test_a4_corpus_gate.sh, tools/env.sh, tools/verify_corpus_inventory.py, tools/replay_m21.sh, tools/replay_all.sh and tools/replay_a1_a7.sh. The copied aggregate with only a few helpers can fail for unrelated missing files. Exercise complete isolated trees, with setup finished. Avoid recursive self-tests. Keep production gates enabled. Run the unmodified aggregate on valid and restored snapshots.
2. For the changed known fixture require the direct verifier's exact rc 16, HASH_MISMATCH, correct relative path, original expected digest and independently computed changed digest. Preserve that causal result through every wrapper. If the public wrapper specifies a different rc, freeze the mapping in advance and require the original child status as well. Require proof of actual child execution, same run and snapshot, no downstream qualification and no new output. Capture real process status before piping or cleanup. For deletion use the distinct missing-manifest contract. Apply the same discipline to all controls in Appendix A.
3. Helium challenges the evaluator with missing Cargo, missing verifier, missing subordinate script, unrelated rc 16, unrelated stderr containing HASH_MISMATCH, correct code with wrong path, earlier failure, timeout, signal, stale success, output truncation and suppressed child failure. Each must fail the self-test or block the run. A deliberately induced infrastructure failure can satisfy its own evaluator test only. It cannot satisfy a corpus rejection.
4. Demonstrate that bypassing the real inventory call fails the qualification test even if a later script fails. Test valid → corrupt → restored with identical tooling. Independently compare the expected 20 paths, 52 case IDs and three holdout file identities with actual records. Count holdout executions separately. Confirm the frozen roots against historical bytes. Distinguish inventory verification from program execution.

## 4. Bind the actual implementation

### A2 | Preserve information at each edge

At formal/Compose/Correspondence.lean, coreOpKinds drops operands and sorts kinds. At compiler/crates/cli/src/driver.rs trace every producer and consumer, including export, cache, optimisation and final publication. Replace lossy acceptance with a typed, unambiguous, versioned witness and sound per-edge relation. Reject old ambiguous records on qualified paths. Check complete consumption, unique definitions, well-formed use sites and basic blocks, reachable effects and trap sites. A proved renaming or legal reordering may pass. Sorting opcode names cannot establish legality.

Bind exact source bytes, parsed and checked module, actual checkModule result, types and widths, literal bit patterns, ordered operand references, CFG successors including edge arguments, memory and flag effects, pre/post-pass MIR, live ranges, allocation, spills, ABI clobbers, emitted intent and target. Derive trusted identities independently of candidate metadata. Recompute or verify each edge over actual values. A Rust acceptance path must invoke the proved checker on the exact transaction or have a proved equivalence. Reject certificate-only success disconnected from emitted code.

Helium mutates one upstream field and regenerates downstream data, including hashes. Use 9−4 versus 4−9, x+1 versus x+100, and checked u8 (250+10)−10 versus (250−10)+10. The last pair distinguishes an intermediate trap from a normal result. Add successor swap, wrong immediate width, stale same-signature function, dropped live value and ABI clobber. Keep earlier stages valid. Require rejection at the first invalid edge. Include valid repeated opcodes and legal renaming as positive controls where allowed.

### A3 | Requalify arithmetic without assuming a new bug

Preserve the width-specific corrections. Run every Appendix A witness and reconcile the old 104 native and 393,216 Rust claims by actual unique tuples. Independently derive the full Cartesian domain from supported operations, signedness, widths, arithmetic semantics and optimisation profiles. Keep model, theorem, Rust and native counts separate. For each supported 8-bit binary operation and arithmetic mode require the full ordered pair set. Do not multiply counts by optimisation modes unless those modes actually executed. Use an independent exact-integer oracle and genuine full-width ABI observations.

Inspect implicit RAX/RDX/RCX aliases, register saves, spills, partial writes, sign extension and flag lifetime through the consuming branch. Test CF versus OF, live flags, skipped trap branches, boundary values and register pressure. Match trap kind and site against the source map. Show an unrelated SIGILL, timeout, shell status 132 or truncated result cannot pass. Connect lowering lemmas to the actual encoded sequence including preservation of live state. Keep unexecuted coverage UNPROVEN.

### A5 | Proof identity and actual optimisation

At driver.rs check_opt_proof_status accepts nonempty regular files by metadata. Reproduce with two one-byte files under an isolated HOVA_PROOF_DIR. Capture the helper result, actual CLI decision and publication separately. Do not assert that artifact publication happened without observing it.

Build reviewed Lean sources with pinned tools and dependencies in a clean isolated root. Verify theorem statements, transitive assumptions and the actual checker identity from an independent trust root. Never load arbitrary candidate-controlled binaries as proof authority. Tie acceptance to the exact ordered pre/post MIR and configuration for every enabled pass. Show the actual accepted pair is the pair supplied to subsequent lowering. Verify the checker invocation, exit, parsed response and transaction binding before publication. If using cached results, key and validate all semantic inputs and proof dependencies. Reject stale or substituted results, including a different valid theorem. Separate available, enabled, executed, unchanged, transformed, validated and published.

Challenge single-byte, truncated, unrelated valid, stale and swapped proof artifacts, forged success, missing checker, wrong pass order, post-check MIR substitution, flag clobber and altered trap. Verify disabled and genuine no-op controls. A replay-only call to opt_check does not qualify the driver. Revalidate M19 benchmarks and claims for changed passes.

### A6 | Check the actual loader model

Treat the page mismatch as a static hypothesis until tested. In compiler/crates/link/src/lib.rs and formal/Link/ElfExec.lean prove load-page congruence independently of p_align. For the approved 4096-byte profile require p_offset % 4096 = p_vaddr % 4096 for loadable segments, in addition to the profile's ELF alignment rules. Keep allowed values 0 and 1 subject to page congruence. Check arithmetic before slicing or rounding.

Construct paired synthetic fixtures with identical intended bytes, valid lengths, headers and entry mapping. Use offset 0x100 and vaddr 0x401100 for the congruent control, then 0x401000 with entry adjusted consistently for the mismatch at p_align 1. Repeat at 0 and a smaller power of two where permitted. Isolate the cause. Compare Rust and Lean verdicts and prove the accepted mapping relation over parsed bytes. Exercise Appendix A overlaps, aliases, padding, zero-fill and relocation controls. Validate the exact staged file and prevent replacement before publication. Never execute malformed ELF. Use genuine valid outputs for native loader tests.

## 5. A1 | Close the theorem over the promised profile

Inspect formal/Compose/Connected.lean, especially checkActualChain and compileProg. At 70de17e certificate consistency and equality to a model program's bytes are separate checks. Preserve checkedAddU8 and all witnesses as regression lemmas. Do not use AdmittedProg membership, four examples, a finite list of byte strings or a smaller model compiler to redefine the original domain.

1. Freeze the original profile predicate from normative sources independently of checker success. Establish coverage of promised valid cases and an inhabited valid initial state. Reject an always-false checker and any predicate that assumes the desired behaviour. Separate successful compilation coverage from semantic soundness of accepted outputs.
2. Bind program P to the actual source parsed for the certificate. Bind all intermediate values through A2, A3, A5 and A6 to the very same loaded executable E. Parse ELF metadata from E or prove the supplied metadata equal to that parse. Derive entry, inputs, machine state and trap map from validated inputs. Do not assume hashes injective or accept two self-reported equal digests as identity.
3. Prove the universally quantified implication in Appendix A for every promised program, configuration and valid input, under only approved assumptions. Require a checked bridge from the real acceptance decision to the theorem premises. Cover termination obligations, effects, normal values, exact traps, branch short circuit and loops. Distinguish fuel exhaustion from source divergence. No unproved semantic bridge may move into the TCB.
4. Helium first pairs a complete internally valid certificate and its matching digest for program Q with program P and P's valid artifact. Keep target and signatures alike. Change Q's constant or operand order. Require rejection for the missing program binding even though each component is independently valid. Reverse the pairing. Repeat with forged PHDRs, wrong entry, a changed branch and stale optimisation evidence. Confirm that changing legitimate inputs can change observations on a fixed executable.
5. Rebuild Lean from clean inputs. Retain exact theorem types, imports, unfolded premises, kernel results, transitive axiom reports and each proved bridge. Review the mathematical statement independently of its proof. Mutate one required relation at a time in isolation and show its counterexample is detected. Record the strongest proven proposition separately if any link remains missing. A1 stays open in that case.

## 6. A7 | Decision integrity and independent replay

Use tools/setup_env.sh and tools/replay_a1_a7.sh as the documented setup and root replay entry points. Preserve a separate independent adjudication step across the two roots. Require one documented command to reproduce the final comparison from retained inputs. Configure explicit fresh run directories. Prevent stale green results after interruption, disk failure, concurrent runs, evidence substitution or a previous successful run. Preserve earlier immutable evidence under its original identity. Never overwrite unrelated user output.

Freeze a content manifest of all consumed inputs, including untracked sources, scripts, toolchains, oracle and proof dependencies. Record exclusions and verify excluded outputs cannot affect the build. Separate generated evidence from candidate inputs to avoid a self-referential digest. Bind reports to the final source tree and identify any later evidence-only revision explicitly. Any changed consumed input invalidates dependent results and the final decision.

Neon runs Root A and Helium runs Root B from independently materialised, byte-matched inputs with separate build outputs and caches. Neither imports the other's generated proof or test results. Keep both raw logs, command statuses, case identities, native observations, proof manifests and artifact digests. Reconcile M00–M21 by exact script and subordinate command identities, the frozen holdouts and G1–G7 separately. Verify duplicate, absent, extra, reordered where order matters, skipped and unexpectedly empty records. Compare deterministic outputs byte-for-byte. Explain permitted metadata variation using a rule frozen before execution. Reconcile release decision against raw evidence in both directions.

### Mandatory decision logic

For every expected observation use a unique key including obligation, root, phase, case, configuration, mutation and attempt. Freeze the required occurrence count for each logical case independently of attempts. Retain failures and disallow retry selection. A repaired candidate needs fresh evidence. Reject unknown statuses, duplicate keys, missing records, invalid denominators and inconsistent totals. A negative control passes only when the mutation, reachability, exact causal rejection and absence of forbidden effects are all verified. An infrastructure fault cannot discharge a semantic obligation.

| AUD | Evidence that Helium must independently check |
|---|---|
| 01 | Pinned scope, budget, assumptions, manifest authority and unchanged criteria |
| 02 | Complete consumer and dependency graph including the adjudicator |
| 03 | Precommitted independent oracle, forbidden outcomes, units and proof statements |
| 04 | Genuine positive, single-fault, restored and evaluator-fault controls |
| 05 | Recomputed identity sets, counts, retained errors and missingness propagation |
| 06 | Baseline witness or documented gap, repair, regression and invalidation replay |
| 07 | Exact nonempty scope, same candidate and independently recomputed decision |
| 08 | Replay commands, both roots, raw evidence, limitations, reviewer and provenance |

Helium must corrupt copies of the decision inputs individually. Delete a record, replace one with a duplicate preserving counts, reuse an earlier root, swap the candidate hash, forge PASS text, remove a theorem dependency, suppress a child failure, substitute a failed attempt with a successful retry and omit a promised capability. Each must prevent qualification for its assigned reason. Restore valid inputs between challenges. Confirm the decision logic can accept complete valid evidence without fabricating production evidence.

**Decision rule** — Begin on HOLD. Require all Appendix A deliverables and every added obligation, no unresolved material finding, stable scope, actual independent review, verified nonempty coverage and matching candidate identities. Any missing prerequisite, unexplained discrepancy, failed proof or unchallenged gate keeps the decision on HOLD. No score or exception can override it. A scoped PASS names the original approved scope and residual assumptions. Never claim universal absence of bugs.

Update docs/A1_A7_LEDGER.md, docs/M21_DECISION_RECORD.md and linked records consistently. Include a machine-readable mapping from every original obligation to the final evidence. Report in Indonesian with the exact first blocking edge, executed versus required counts, confirmed failures versus static hypotheses, strongest theorem, residual trust, independent reviewer and replay commands. Do not claim independent checks for unavailable tools.

---

## Appendix A | Original mandatory contract, unchanged

# HOVA | A1–A7 corrective implementation and independent qualification
**Neon Medium · Helium Medium | M14–M21 reopened | Initial verdict HOLD**

## Launch block for Neon Medium

> Execute this entire file in the authorised dzul-x64/programming-language checkout. Implement the corrections, prove the specified properties, challenge the actual acceptance path and reproduce the final decision from clean inputs. Assign Helium Medium the independent controls and final challenge. Preserve the frozen scope. Do not stop after writing a plan, producing a demonstration or obtaining green replay scripts. Continue eligible repairs and reruns until all obligations are satisfied or a concrete blocker remains. Leave unresolved claims on HOLD. Do not begin M22.

## 1. Freeze the decision before changing code

Read AGENTS.md where applicable. Use these fixed references.

- [Project](https://github.com/dzul-x64/programming-language/tree/6a10eaae4282fc61f95429f66fcfb5910e1eab7a) at 6a10eaae4282fc61f95429f66fcfb5910e1eab7a. Read the root specification, implementation blueprint including LSS-09 and M14–M21 execution contract. Read docs/ledger.md, M08 assumptions, M13 matrix, M19 benchmarks, M20 traceability, M21 qualification and decision records. Inspect actual code and callers before patching.
- [SES AUD](https://github.com/dzul-x64/software-engineering-standard/tree/241a33ba767c1869da1c7579b3721fe433510763/audit-standard) at 241a33ba767c1869da1c7579b3721fe433510763. Read rules.yaml, risk-profiles.yaml, specification/AUD.md and evidence/REPORT-TEMPLATE.md. Apply baseline, decision and critical profiles, plus stateful obligations for cache and evidence recovery. Use relevant SES TS, RMS, SSS/LSS-09, error, delivery and documentation rules.
- Original audit HOVA_AUD_6a10eaa.md, SHA-256 9330a00d8b7f7b69630dbfb9d302ef18c07eb520956b7742fef045c92b1c410c. This contract includes the essential reproductions for execution without the attachment. Record absent inputs. Preserve earlier evidence exactly.

Capture live HEAD, uncommitted and untracked input digests, differences from baseline, tool versions, target, allocated resources and environment. If HEAD advanced, recheck affected claims and avoid reverting valid changes. Do not discard user work. Use isolated scratch worktrees for baseline and fault injection. No publication, push, tags, destructive clean, global installation, SES changes or unrelated restructuring.

**Decision under review** — Whether this exact candidate deserves the existing conditional static Linux x86-64 baseline64 qualification. Key safety criteria are zero known false accepts, zero unexpected mismatches, no mandatory omissions and checked proofs of the claimed semantic relations. Preserve the promised M14–M21 subset. A smaller proved subset may be documented separately. Removing promised functionality or relabelling a broken path experimental keeps the original obligation open. Keep relaxedWeakMemory, riscv64Target, aarch64Target and avx512 denied. Preserve the distinction between the three M13 contract predicates and executable support.

## 2. Ownership and evidence protocol

Neon owns the change set, integration, proof composition, invalidation graph and candidate freeze. Helium owns the independent fixture manifest, reference observations, held-out negative cases, second clean build and candidate assessment. Helium first records expected outcomes from the language contract without consulting candidate output. Use distinct worktrees. If Helium implements a fix, Neon independently tests that fix. Record actual model identity and availability. Self-review is labelled as such. If the second role is unavailable, continue all possible checks and withhold independent qualification.

Use this dependency order. Set up A7 isolation immediately. Repair A4 first. Then A3 and A2, A5 and A6, followed by final A1 composition and A7 qualification. Start A1 theorem design early. A1 cannot close until the actual A2/A3/A5/A6 path is bound. Preserve M16 ABI validation throughout.

For each finding execute the same loop.

1. Pin the requirement, direct consumer, expected and forbidden outcome, fixture ID, exact command, proof obligation and resource budget before observing results.
2. Reproduce on baseline, or record why only a source-level counterexample exists. Demonstrate the harness accepts a valid control. Freeze the failing witness outside the candidate generator.
3. Locate the first divergent boundary. Record a short cause, one plausible blind spot, a test capable of falsifying the proposed fix and the affected callers. Repair the root cause. Retain a minimal regression.
4. Run the repaired path and inject a single controlled fault into a temporary copy. Require the intended rejection code or failed theorem for the expected reason. Crashes, missing tools, malformed test setup, unrelated syntax errors and timeouts do not count as rejection.
5. Invalidate dependent evidence after a material change. Rerun the affected closure and then the final clean aggregate. Never refresh expected results from the implementation. Keep original and corrected outcomes separately.
6. If an attempt recurs with identical evidence, change the hypothesis or reduce the witness. Save the next actionable command and continue independent work. Do not claim PASS from unresolved assumptions.

## 3. Corrective work orders

### A4 | P0 | M21 | False acceptance in corpus verification

At tools/replay_m21.sh section 2 the fourth backtick-delimited field is descriptive text on actual rows and the pipeline ends with unconditional success. The original audit independently matched all 20 files. The extracted gate returned success after a change and after a missing manifest. Removing error suppression alone broke valid input.

- Replace the fragile Markdown extraction with a strict machine-readable inventory and a separate independent baseline identity. Use the frozen original paths and hashes, reviewed by Helium against the pinned revision. Keep the manifest root outside the data being verified. Reject a jointly modified manifest and corpus unless a separately authorised baseline change exists. Include expected.json identity and the M21 holdouts separately. Never bless baseline mismatches.
- Validate safe canonical relative paths, exactly one record per expected regular file, no symlink escape, correct digest syntax, exact file set, record count and operation IDs. Check 13 positive and 7 negative corpus files. Reconcile the declared 45 positive and 7 negative cases against actual expected.json records and independently recorded execution IDs. Investigate a discrepancy before updating a count. Holdouts use their own denominator.
- Fail closed on empty/missing inputs, malformed rows, duplicate or replaced identities with unchanged totals, stale oracle, extra files, unreadable paths, changed fixture, changed expected result and command failure. Separate malformed data from an unavailable verifier. Log actual expected and observed counts.
- Invoke this gate before dependent work and before final acceptance for the consumed snapshot. Propagate failure through standalone verification, replay_m21.sh and replay_all.sh. Remove masked mandatory checks across the dependency path, including tools/replay_m19.sh nested M12 status. Inspect pipes, subshells and exception handling. A failed mandatory command cannot be hidden by a later success.
- Deliver a self-test that changes one fixture in a copy, repeats after deleting the manifest, and runs each additional mutation separately. Show valid → accepted, faulty → rejected with expected reason, restored → accepted. Exercise both the real gate and aggregate propagation, not only a mock.

**Close A4** only with independent identity reconciliation and demonstrated final failure propagation. Re-evaluate all prior claims that consumed this corpus.

### A3 | P0 | M14, M16, M19, M20 | Width and signedness

Inspect compiler/crates/mir/src/lower.rs, MIR validation/evaluation, cli/src/codegen.rs, cli/src/driver.rs, encode/src/x64.rs, register allocator and Lean counterparts. The original IMUL64 instruction probe returned 256 with CF=0 for 16 × 16. Confirm the complete HOVA output first. The original probe did not execute the whole compiler.

- Derive result type, operand extension, signedness, operation mode and width from typed IR. Keep that information across lowering, allocation, codegen, optimisation, comparisons, calls and return observation. Reject illegal combinations early. Validate the emitted sequence, including implicit clobbers and actual flag lifetime.
- For checked arithmetic compute against the mathematical target range. For unsigned multiplication verify the high part or an equivalent exact range test. Signed IMUL flags alone cannot implement full-width unsigned overflow. For narrower results check the target range before discarding bits. For signed values preserve sign extension. For wrapping use modular low bits with the approved interpretation. Do not silently add new wrapping operations to the language.
- Inspect add/sub fallbacks treating non-W8 operations as W64, zero extension after signed byte arithmetic, comparison handling and optimiser checked_in_width. Preserve actual CF/OF semantics under interference. A result being representable in the host integer type does not establish target validity.
- Use an independent mathematical oracle with enough precision, including u64 × u64. Enumerate all 65,536 input pairs for each supported u8 binary arithmetic operation and mode. Repeat for signed i8 where supported. Distinguish native, model and evaluator coverage separately. Run representative real ELF cases with optimisations off, fold, copy and all. Use full-width outputs and designated trap-site checks.

| Required witness | Expected source observation |
|---|---|
| u8 15 × 17, 16 × 16, 255 × 2, 0 × 255 | 255, overflow, overflow, 0 |
| u8 127 + 1, 255 + 1, 0 − 1 | 128, overflow, underflow according to the specified trap taxonomy |
| u8 wrapping.add(255,1) | 0 without trap |
| i8 127 + 1, −128 × −1, −2 + 1 | overflow, overflow, −1 if supported |
| u64 MAX × 1, MAX × 2, 2^63 × 2 | MAX, overflow, overflow |
| i64 MIN × −1, MAX + 1 | overflow, overflow |
| u16/u32 MAX + 1 and signed boundaries | Correct target-width trap when supported. Otherwise explicit pre-emission rejection. |

Test normal value 132 separately from SIGILL and distinguish a declared UD2 site from an unrelated fault. Mutate width, carry source, signedness and branch target. Prove the corrected supported lowerings preserve results and trap behaviour. A declined previously promised case is a regression.

### A2 | P0 | M15 | Independent stage correspondence

In compiler/crates/cli/src/driver.rs around 798–814 one mir_ops_cert result feeds AST, SIR and MIR records. Inspect formal/Compose/Correspondence.lean, corr_check and every build/export path.

- Capture the exact source and independently serialise actual AST, typed module, SIR, MIR, allocated operations, target, selected optimisation passes and emitted intent at the stage where each exists. Preserve constants, operand identities, signedness, widths, control-flow edges, effect and trap ordering, liveness and ABI constraints. Use a versioned unambiguous representation. Reject missing, repeated, unconsumed or mismatched records.
- Verify each adjacent transformation against a proved translation relation. Distinct representations need a semantics-preserving relation. Repeated summaries, comparisons of hashes and equality of operation counts are insufficient. Bind untrusted host data to a reviewed source identity and the actual transaction. State the ingestion trust boundary. Follow the approved scope for any parser assumption.
- Require a checked checkModule relationship or instance proof for the supported input. Connect the actual lowerings and allocation validation. Reject stale certificates from an alternate target, pass profile, different source or prior successful build. Integrate the check before a qualified artifact can be accepted. Keep diagnostics and export paths consistent.
- Helium changes a typed constant, reverses noncommuting operands, swaps one branch successor and substitutes a same-signature SIR/MIR. Inject upstream of export, then regenerate all downstream summaries normally. Recompute incidental digests to make identity-only detection insufficient. Test loss of a live register and an ABI mismatch. Require the first invalid semantic edge to reject each case.

**Close A2** with a valid real chain, independent expected identities, changed-middle-stage rejections, and proof of checker soundness over supported representations. Do not equate #eval or agreement on a fixture with general correctness.

### A5 | P1 | M19 | Proof identity and actual optimisation

In compiler/crates/cli/src/driver.rs around 467–476 and 686–690 an existing Opt/Proofs.olean path suffices to report availability. Inspect both build and report plus tools/replay_m19.sh.

- Replace path existence as authority with a checked proof root and a verifiable binding to the actual pass, input and output IR, order, configuration, toolchain, target and proof dependencies. An approved cache must validate these inputs against an independently established root. Do not trust a self-issued JSON success flag, env override, version string or file digest alone.
- Separate proof availability, pass enabled, pass executed, no-op, transformed, accepted transformation and final certificate. Disabled and missing evidence are distinct. Derive CLI output from the same verified result. A missing proof may only produce explicitly experimental behaviour when requested. A qualified request must reject without publishing a candidate.
- Tie the actual MIR fold/copy implementation to proved semantics or verify its actual transformations with a sound checker. A theorem about a separate expression datatype needs a proved bridge. Include pass composition under A1. Validate flag use, repeated assignments, joins, traps and skipped operands.
- Inject missing, empty, directory-instead-of-file, stale but well-formed, wrong-revision and unrelated proof artifacts. Change pass implementation or order while keeping the old proof, mutate the transformed constant, and force a nested M12 nonzero result. Check status and exit code through every actual consumer. Prove a correct optimisation changes real IR and that an unsafe fold is refused.

**Close A5** with raw proof-check evidence, exact pass applicability, positive and negative reports and propagation of required failures.

### A6 | P1 | M17 | Whole executable mapping

Preserve the corrected segment-end check in compiler/crates/link/src/lib.rs. Inspect parse_phdrs, validate_elf64_exec, formal/Link/ElfExec.lean, formal/Link/Proofs.lean, actual writer and final driver acceptance. The earlier audit identified missing guarantees. Verify the direct consumer before claiming a reproduced acceptance bug.

- Freeze a precise narrow loading policy for static baseline64. Derive approved intervals from independently verified intent. Use checked arithmetic for all file, virtual and alignment endpoints, including p_memsz and page rounding. Reject overflow rather than saturating or wrapping. State file-backed, zero-fill, mapping offset, page size and permissions. Preserve rejection of dynamic and interpreter segments where the profile excludes them.
- Enforce unambiguous mapping of the complete intended range, not only e_entry. Include permissions of overlapping mappings and aliases. Validate all executable regions, padding rules, relocation outcomes and reachable transfer targets. Prevent writable/executable aliasing under the declared loader model. Permit only explicitly modelled layouts. Do not invent a hard restriction that silently drops required valid artifacts.
- Bind actual bytes to intended instructions and validate the precise file staged for publication. Ensure failure leaves no new artifact or misleading success. Existing unrelated output must remain unchanged. Prove the validator acceptance implication for this profile and the concrete Rust/Lean correspondence, or keep the gate open.
- Generate synthetic validator fixtures only. Exercise a valid linked output, conflicting mapping beginning after entry, conflicting permissions, extra executable range, unapproved padding, code crossing segment end, invalid file/memory size, overflowing address, offset mismatch, unknown relocation and wrong target. Never execute malformed binaries. Confirm each rejection reaches the intended check rather than an earlier unrelated header error.

### A1 | P0 | M18 | Remove circular semantic preservation

Inspect formal/Compose/Connected.lean lines 61–120, EndToEnd.lean, correspondence definitions and all theorem consumers. The baseline acceptedChain already contains obsRefines. Its proof projects href. Both normalEvidence and trapEvidence reuse the same artifact and certificate while changing supplied observations.

- Preserve the original as a historical counterexample. Define the language observation from execution semantics on the source and inputs. Define machine observations from the validated linked bytes, initial machine state and permitted environment. Neither result may be an arbitrary equality asserted by the emitter or supplied as an unvalidated field.
- Remove the desired result from acceptedChain, HostAssumptions, instance constructors, typeclass premises, imported axioms and every equivalent wrapper. Trace the transitive premise graph. Local simulations and proved checker soundness are legitimate only when established independently and instantiated on the same actual intermediates.
- Bind parsing, static acceptance, actual lowering, pass composition, allocation, instruction semantics, emitted bytes and ELF loading. Thread the identical source, input, target, artifact and stage identities. Derive the conclusion by composing proved relations. Include observable effects, result widths, normal return, exact trap class/site and stated termination/progress guarantees. Keep divergence and fuel exhaustion distinct. Retain explicit loader and host assumptions within the approved boundary.

Required proof shape, schematic only:

```text
admitted_profile(P, T) ∧ valid_input(P, I) ∧ environment_assumptions(T, H)
∧ check_actual_chain(P, T, E, C) = accept
  ⇒ behaviours_of_loaded_bytes(E, I, T, H) refine source_behaviours(P, I)
```

For specialised input artifacts include I in the checker relation. Prove nonempty acceptance with actual builds and a valid entry state. In deterministic cases fix I and H and show an unchanged source/artifact pair cannot acquire an incompatible observation by editing metadata. A different runtime input can legitimately change the same executable's result.

- Helium inspects unfolded premises, proof dependencies and axiom reports. Challenge the theorem with unchanged artifacts plus a forged result or trap, a changed executable with regenerated manifest, cross-paired source and ELF, swapped lowerings, altered flags and inconsistent site metadata. Require a valid normal run, overflow, branch and loop case. Include a case where a failing operation is skipped. An example theorem or proof over sampleText alone cannot close the profile.
- Run pinned Lean kernel checks from clean outputs. Retain theorem types, transitive assumption reports and exact replay commands. Reject admitted holes or unreviewed axioms. A no-sorry grep is supplemental. If the proof covers only individual instances, report that narrower result and leave A1 open for the promised profile.

### A7 | P1 | M21 | Reproducibility and final independent review

- Remove hard-coded developer paths from the actual replay dependency chain, including tools/replay_all.sh and individual scripts. Respect explicit local settings and pinned tools. Fail with a precise prerequisite diagnostic. Keep optional historical witnesses distinguished from mandatory checks.
- Build the same frozen candidate twice in independent clean roots. Include authorised uncommitted inputs in both snapshots. Use separate Rust targets, Lean build directories, proof outputs, caches and staging paths. Pin read-only toolchains and locked package sources. Do not reuse candidate binaries, generated proofs or success files. Record candidate digest before and after, commands and environment.
- Neon runs root A. Helium independently executes root B and the frozen tests/m21/helium_holdout set. Capture actual case IDs and expected full-width observations, program identities, target, optimisation mode and exit/signal classification. Independently inventory required script IDs M00–M21 and their subordinate checks. Verify execution records and exit codes instead of counting PASS text. Compare deterministic ELF outputs, acceptance records and stable evidence. Retain and explain differences in nonsemantic metadata. Any unexplained mandatory divergence blocks qualification.
- Inject skipped script, missing case, duplicate replacing another ID, stale cache, corrupted oracle, failed checker, wrong candidate digest and a changed post-validation artifact. The aggregate decision must reject these, including the case of internally consistent but stale outputs. Re-establish a clean green control after fault removal.
- Reconcile the M16 fixed ABI path, valid and invalid allocations, changed call clobbers, prior M00 regressions, all four deferred denials and actual CLI reports. Keep original G1–G7 arithmetic counts distinct from added A3 runs. Confirm the 22-script inventory separately from proof, benchmark, holdout and mutation counts. Audit the actual evidence consumed for the final decision.

## 4. SES verdict contract and deliverables

Use SES AUD rules as a checklist against the actual diff.

| Rule | Mandatory evidence |
|---|---|
| AUD-01 | Scope, owner, revision, input manifest, target, exclusions, time/resource limits, frozen criteria |
| AUD-02 | Claim → consumer → dependencies → failure modes → obligation or justified exclusion |
| AUD-03 | Independent expected and forbidden outcomes, methods, fixtures, theorem scope, runnable commands |
| AUD-04 | Valid controls and evaluator challenges, omitted records and false attribution rejected for intended reasons |
| AUD-05 | Independent identity and unit reconciliation, retained errors, missing observations propagated to dependent claims |
| AUD-06 | Baseline witness, fix, regression, invalidation graph and fresh dependent runs |
| AUD-07 | Nonempty exact scope and fail-closed release decision for the actual candidate |
| AUD-08 | Replayable report, provenance, residual assumptions, reviewer independence and limits |

Reuse existing evidence structure. Provide a single documented corrective replay entry point and a separate setup command. Prefer extending current scripts over duplicate runners. Keep machine-readable evidence outside generated build trees. Stage output atomically. A partial run must not inherit an earlier green verdict. Preserve distinct baseline and candidate evidence, including failures. Exclude secrets and local caches. Use minimal dependencies under LSS-09. No extra framework solely to format results.

Required artifacts:
1. A1–A7 ledger in docs/ledger.md or a linked companion. Each row identifies affected scope, baseline and candidate revision, owner/reviewer, reproducer, modified paths, proof IDs, exact commands, expected and actual result, evidence location, invalidation triggers and residual risk.
2. Deterministic regression fixtures, frozen independent inventory, accepted and rejected control logs, native test harness, checker and proof sources. Keep large evidence bundles reproducible and accessible to the authorised reviewer.
3. Updated M08 trust assumptions, M19 proof and benchmark statements, M20 capability matrix, M21 AUD qualification report and M21 decision record. Preserve history. Correct any unsupported success statement immediately, even when a fix remains blocked.
4. Per-root environment and evidence manifest with digests, timestamps, tool versions, command statuses, checked theorem statements, assumptions, expected/observed denominators and holdout IDs. Include the SES AUD report template fields and rollback/reopening triggers.
5. Final scoped decision. Reconcile all fields independently of the candidate report. Require one valid control and every assigned negative control for each finding. An upstream change reopens all dependent claims. No averaging, majority voting or treating unavailable evidence as zero.

Status vocabulary:
- CLOSED only for a repaired, independently challenged finding with complete required evidence on the final candidate.
- FAIL for a demonstrated unresolved defect or false acceptance.
- BLOCKED for a named unavailable prerequisite after authorised alternatives.
- UNPROVEN for missing, incomplete or unconnected evidence. PENDING for unexecuted work.

Overall HOLD if any A1–A7 finding remains open, any mandatory evidence is missing, independent qualification is absent, or any declared scope changed without approval. Only issue scoped PASS after all requirements hold for the same candidate. An AUD process pass does not itself prove mathematical preservation. A machine-checked proof does not itself establish native host behaviour outside its assumptions.

Respond in concise Indonesian. Lead with HOLD or scoped PASS. Give candidate identity, A1–A7 outcomes with evidence links, confirmed bugs versus remaining hypotheses, exact executed counts including skips, the strongest proved proposition, residual TCB, independent reviewer identity, one-command replay and earliest unresolved dependency. Never fabricate outputs, claim future work as executed, start M22 or activate deferred features.
