# HOVA | M14–M21 implementation contract
## Neon Medium orchestrator and Helium Medium reviewer

### Launch prompt

> Execute this contract in the authorised programming-language checkout. Neon Medium owns orchestration and integration. Helium Medium owns independent acceptance and challenge. Start with baseline reconciliation, then implement M14–M21 in dependency order. Produce working changes, machine-checked evidence, negative controls and a reproducible handoff. Advance automatically through satisfied gates. Preserve all four deferred feature denials. Keep unrelated work intact. Read the whole contract before editing. A plan, a fixture or a green status string cannot discharge an implementation gate.

## 1. Baseline and authority

- [Project snapshot](https://github.com/dzul-x64/programming-language/tree/9f3cdd47895a95c256da717c3cd4237388f54018) at 9f3cdd47895a95c256da717c3cd4237388f54018.
- [SES snapshot](https://github.com/dzul-x64/software-engineering-standard/tree/241a33ba767c1869da1c7579b3721fe433510763) at 241a33ba767c1869da1c7579b3721fe433510763. Read canonical AUD, TS, RMS, SSS and LSS-09 rules, applicable profiles, AUD report template and relevant architecture, error, documentation and delivery standards. Record applied IDs and exclusions.
- Read applicable AGENTS.md, root Human_Oriented_Verified_Assembly_Specification_v0.1.md and Human_Oriented_Verified_Assembly_Implementation_Blueprint_v0.1.md, earlier M00 and M00–M13 instructions, docs/ledger.md, docs/M08_ASSUMPTIONS_AND_TCB.md and docs/M13_EXTENSION_MATRIX.md. Retain original PO-01 through PO-12. Previous milestone stop points apply to their original assignments only.
- Snapshot actual HEAD, working changes including untracked inputs, tool versions and target. If HEAD differs, map changes to affected claims and validate the live implementation. Never reset to the baseline. Use repository toolchain pins. Respect existing project names. Write repository materials in International English. Report to the user in Indonesian.
- Preserve the IDDE language semantics. This contract extends delivery scope. CLI spellings, output paths and harness formats below are proposed implementation defaults. Reuse equivalents already present. Do not replace Rust or Lean, change language semantics, promote a target, broaden trust assumptions, add a runtime, or silently narrow the accepted profile to obtain a pass. Record an unresolved decision only when it changes observable semantics or authority. Isolate dependent work and continue elsewhere.
- No public push, release, tag, destructive cleanup, unrelated refactor, global installation or modification to SES. Keep generated outputs in owned temporary directories. Review existing scripts before running them.

## 2. Orchestration and guards

Neon maintains one ledger and owns integration. Helium reads the source contract first, freezes independent cases and expected results, then reviews the implementation and executes them on the same candidate. Separate worktrees or disjoint paths for concurrent work. Do not assign overlapping files concurrently. When Helium implements a bounded fix, Neon independently reviews it. A model cannot sign off its own work as independent. Record actual role availability and execution. With one agent, proceed with available checks, label self-review and leave independent qualification pending.

Each work order contains the baseline, requirement and PO IDs, allowed paths, invariants, forbidden changes, expected counterexample, replay command, acceptance limits and dependency list. Each ledger row links input digest → change → proof statement → independent observation → evidence → verdict. Preserve failing witnesses. Never overwrite historical PASS evidence to imply a new result.

Before a stage, ask which observable guarantee could fail despite all current tests passing. Record the concrete failure mode and a falsifying test. At each boundary apply these guards in order.

1. Reject unsupported profiles, unknown features and missing inputs before performing dependent work. Recheck target identity on cache hits and artifact import.
2. Validate types, identities, lengths, conversions, bounds, overflow, lifetimes, ownership, ABI and effects before using the relevant data. Return structured diagnostics with a stable code, operation, span or byte offset, expected contract and observed failure.
3. Distinguish a language trap from invalid IR, malformed machine state, unsupported input, tool failure, resource exhaustion, timeout and missing evidence. Preserve ordered effects and short-circuiting.
4. Stage candidate outputs privately. Verify the precise bytes that will be delivered. Publish locally only after successful checks for the requested profile. A failed certified request must never fall back to experimental output or expose stale success.
5. Refuse PASS on absent, stale, mismatched, vacuous, skipped or fabricated mandatory evidence. Require a satisfiable positive witness and a fault rejected for the expected reason. A harness crash is a test failure.
6. On failure minimise the input, locate the earliest divergent stage, test an alternative explanation, fix the cause and replay the affected dependency closure. If the failure repeats unchanged, change the probe. Never repeat a broad audit without new evidence. Checkpoint blocked work with exact commands and the earliest unresolved obligation.

### Preflight

Inventory all existing replay scripts, Rust workspace tests, Lean proof roots and test fixtures. Replay M00 and tools/replay_m01.sh through tools/replay_m13.sh in an isolated environment where supported. Capture actual statuses and distinguish historical evidence. Verify tool versions, locked dependencies and a clean build. Check Lean theorem assumptions in the transitive closure. Flag proof holes, unreviewed axioms, unsafe bridges and skipped comparisons. Do not rewrite a passing older milestone unless a new test invalidates it.

Audit the following baseline observations against current HEAD before assuming findings remain open.

| ID | Anchor | Failure to prevent |
|---|---|---|
| F01 | compiler/crates/cli/src/main.rs, emit-runnable and verify-runnable | Both can reproduce a fixed instruction template without compiling source. |
| F02 | formal/Compose/EndToEnd.lean | Conjoined fixture facts and separately supplied SIR/MIR can pass without actual lowering correspondence. |
| F03 | compiler/crates/regalloc/src/linear.rs | Standalone check_fixed_abi and parameter zip can leave required constraints unchecked at consumers. |
| F04 | compiler/crates/link/src/lib.rs | Matching bytes within the file can extend beyond the validated executable mapping. |
| F05 | Lean definitions, Rust stages and CLI artifact handoff | A proved model can be unrelated to the actual host output. |
| F06–07 | compiler/crates/opt and CLI report | Isolated expression examples and literal proof flags can misrepresent transformations applied to a given build. |
| F08 | compiler/crates/ext and docs/M13_EXTENSION_MATRIX.md | Policy predicates can be mistaken for executable ISA support. |

## 3. Freeze an independent acceptance corpus

Before implementation, record the existing accepted source grammar and operation/width matrix. Define the promised profile by source features, target, calling convention, resources, diagnostics, operations and trap observations. Include the existing checked and wrapping u8 contract, executable integer and Boolean conditions, mutable locals, branches, a bounded loop and functions within the approved subset. Track missing support explicitly. A narrower first increment cannot silently become final coverage.

Helium derives expected observations independently of compiler lowering and byte generation. Use mathematically widened arithmetic and an independent test harness. Compare typed evaluation, SIR, MIR, allocated execution or translation validation, linked bytes and controlled native execution. Report the first divergence. Include the following cases using accepted syntax.

| Family | Frozen observation |
|---|---|
| Arithmetic | 0+0 → 0, 127+1 → 128 unsigned, 255+0 → 255, 255+1 → checked overflow or wrapping 0. Preserve M00 exhaustive differential counts of 65,536 pairs per operation with 32,896 checked values, 32,640 traps and zero wrapping traps. Report native sample coverage separately. |
| Flags and branches | Distinguish signed and unsigned overflow. Insert an intervening flag clobber in a controlled mutation. Require correct flag preservation or recompilation of the condition. Reach both branch arms. |
| Loop and effects | Sum 1 through 10 → 55, empty range → 0. Verify break, continue and a skipped trapping operand. Never confuse harness fuel exhaustion with a source trap. |
| Independence | Compile changed expressions with identical input values, change values with identical code, rename identifiers and vary control-flow shape. Use held-out generated well-typed cases and record seeds. No example-name dispatch or constant-return oracle. |
| ABI and resource limits | Zero arguments, last register argument, first stack argument, live value across calls, aliases, high pressure, no-spill and invalid fixed mapping. Expect explicit rejection where unsupported. |
| Negative controls | Wrong type, use before initialisation, unapproved target, altered intermediate value, bad branch, invalid segment, stale proof, empty suite and skipped required check. Check exact failure category. |

Use full-width result observation for results over 255. Do not infer value equality from process exit status alone. Distinguish a legitimate exit 132 from signal termination, and an unrelated illegal instruction from the declared trap site. Execute only controlled generated test programs in an isolated bounded harness. Keep mutated malformed binaries as validator inputs.

## 4. Milestones

### M14 | Real source-to-executable path | F01

Build a shared compiler driver. Accept source files and a declared Linux x86-64 profile through a command equivalent to `hova build <source> -o <output>`. Use the actual parser, check_module, lower_module, validated SIR, lower_sir_module_to_mir, validated MIR, allocation, instruction selection, encoder, ELF object writer, external linker and final validation. Derive instruction operands, labels, branches and stack accesses from the allocated program. Resolve byte displacements after layout and range-check them. Keep startup and trap stubs explicit and separate from function bodies.

Keep legacy fixture commands as labelled research utilities only. Prohibit routing normal builds through hand-authored checked-add templates, interpreter precomputation of arbitrary programs, or an emitter used as its own oracle. Expose stage identities, source origins and artifact paths. Reject unimplemented constructs before producing output. Provide an experimental path while later proof gates remain open.

**Exit** — Independent programs for arithmetic, branching and loops reach runnable ELF via the shared driver. Replacing a lowering output changes the downstream observation or causes validation failure. A source mutation cannot be hidden by a fixed template. Record remaining profile gaps for M20.

### M15 | Host correspondence | F02, F05

Trace actual source bytes to typed AST, SIR, MIR and allocated output. For each edge implement a proved transformation or a proved sound acceptance checker applied to the actual inputs and outputs. Reuse private canonical serialisation only when parsing, field widths, ordering, duplicate rejection and completeness are specified. Bind source identities independently of compiler-provided intent. Document trusted ingestion and host execution assumptions.

Replace reliance on #eval for checkModule with a checked theorem for the supported domain or an instance certificate accepted by a proved checker. Establish the relation between actual frontend output and formal source semantics. Require proof of lowering or translation validation between the actual SIR and MIR. Treat po10_actual_pipeline_compiles as a fixture regression until that connection exists.

**Exit** — Swap well-formed IR between different programs of the same signature, alter a condition and change a typed operand. Each must invalidate the appropriate relation. Include a valid acceptance witness and proof-root assumptions. Hash identity and differential tests alone cannot discharge this gate.

### M16 | Mandatory ABI, storage and machine-state integrity | F03

Make the acceptance API require the originating MirFn, target ABI and AllocResult or an equivalent validated context. Wire check_fixed_abi into every required validation path, including CLI reports, code generation and formal counterparts. Prevent unchecked construction of validated allocations. Distinguish entry locations from legal later moves. Check all parameters beyond register capacity via modeled stack handling or explicit rejection. Eliminate silent zip truncation. Check return placement, caller/callee clobbers, stack alignment, frame bounds, spill ownership, live aliases, EAX zero-extension and flag use/definition across joins and calls. Enforce no-spill independently of explicit memory or ABI traffic.

For supported memory operations validate object bounds, provenance, lifetime, layout, alignment, alias rules and static mutation. Reject missing evidence for unsafe preconditions. Record limits for unsupported pointers and external calls.

**Exit** — Mutations of an argument assignment, unhandled extra argument, restored register, live alias, flag producer, spill offset and out-of-bounds access fail before acceptance. Prove preservation across supported allocation and frame operations. Unsupported forms must fail explicitly.

### M17 | Verified object and linked executable | F04, F05

Preserve the hybrid backend. Verify object metadata and encoding against actual allocated intent. Treat the pinned external linker as untrusted within the validated profile. Validate the final immutable file, including ELF identity, header table arithmetic, alignment, supported segment kinds, permissions, entry, file-backed executable ranges, virtual/file correspondence, relocation types and values, symbols and reachability under the declared loader assumptions.

For the initial narrow profile require each intended executable interval to be fully covered by its authorised mapping using checked arithmetic. Reject ambiguous mappings, conflicting overlaps, unexplained executable bytes, unknown injected code and unmodelled dynamic loading. Permit padding only under a documented validated layout policy. Derive expected code from independently checked intent. Verify branch targets at instruction boundaries and signed displacements. Never assume a decoded instruction ordinal equals a byte offset.

**Exit** — Test a valid control, matching file bytes crossing an executable segment end, a conflicting mapping, altered relocation, entry drift, permission mutation, truncated header, changed code and an unrecognised transformation. Establish validator soundness on the actual supported artifact representation. Reconcile docs/M08_ASSUMPTIONS_AND_TCB.md with the residual linker and loader trust actually required.

### M18 | Compose observable semantics | F02, F05

Prove a single connected preservation statement for the frozen profile. The following is the intended theorem shape, not Lean code.

```text
profile_supported(P, T) AND assumptions(A, T)
AND accepted_chain(P, T, E, evidence)
IMPLIES behaviours(load_and_run(E, T)) refine source_behaviours(P, T)
```

Quantify over supported programs, inputs and accepted outputs. Thread the same intermediate values through every premise. Include an actual source parsing relation, type/effect acceptance, semantic lowering, machine lowering, register mapping, object bytes and linked file bytes. Bind observations of values, traps, ordered effects and termination according to the specification. Provide progress or termination preservation where claimed. Exclude vacuous acceptance by constructing successful nontrivial examples. Explicitly handle divergence, resource assumptions and OS observations. Specify the relation between AL, any widened MIR representation, the source u8 and the observed return. Distinguish M00 INT3 from later UD2 and require a justified trap-site mapping.

**Exit** — Kernel-check the composed root and inspect transitive assumptions. Accept real normal, checked-trap, branch and loop artifacts. Cross-pairing source and ELF, changing the target, or swapping a valid middle-stage witness must fail. Report exact remaining assumptions. If only selected instances qualify, state instance scope and keep the general gate open.

### M19 | Verified optimisation and honest reports | F06, F07

Establish a reproducible unoptimised baseline first. Integrate supported constant folding and copy propagation into the actual compilation path with before/after IR, pass identity and proof evidence. Remove literal soundness booleans from compiler/crates/cli/src/main.rs. Distinguish available theorem, applied pass, accepted artifact evidence, disabled pass, missing proof and failed proof. A no-op run must never count as a demonstrated transformation.

Evaluate advanced candidates in order of measured impact. Consider sparse conditional constant propagation, dead-code elimination, proven range-based bounds/overflow check removal, flag-aware instruction selection, coalescing, live-range splitting and spill reduction. For each candidate define legality, counterexample, proof, isolated switch, expected metric and rollback. Preserve traps and their order, exact-form requests, aliasing, call effects, volatile accesses, no-spill, atomic order and target restrictions. Never infer purity from an unused result. Prove composition with M18 for every enabled pass and supported pass sequence.

Pair identical workloads, toolchains, profiles and CPU features. Record cold/warm conditions, raw repeated samples, variation, phase time, proof time, peak memory, binary size, allocation/spill counts and generated program performance separately. Freeze budgets before comparison. Reject unproved or materially regressive changes. Keep an inconclusive optimisation disabled. No universal speedup target.

**Exit** — Demonstrate actual transformed programs and programs where transformation must be refused. Mutate a pass, strip its proof and replay a stale pass result. Reports must change according to real evidence. Record enabled, rejected and deferred optimisations with reasons.

### M20 | Language coverage and extension boundaries | F08

Build a traceability matrix from all eleven IDDE domains. Track syntax, type/effect checking, interpretation, lowering, machine execution, formal coverage, diagnostics, accepted profiles and exclusions for every applicable row. Close gaps in the frozen supported subset. Include canonical declarations and updates, checked conversions, explicit wrapping, short-circuit conditions, jump legality, function and module contracts, memory and hardware boundaries. Reconcile manifest, lockfile, separate compilation and external dependency assumptions. Do not invent syntax for unresolved design decisions.

Keep fpF64CanonicalNan, simdSse2Lane128 and atomicAcqRel labelled at their actual demonstrated scope. A NaN rule, lane bounds predicate or permitted memory-order list cannot stand in for full instruction execution. Exercise policy checks through the real build and validation paths. Extend proofs for every newly enabled feature.

**Exit** — The matrix has no silent unsupported behaviour. Each promised feature has executable and proof evidence or remains a documented failed/blocked obligation. A separate policy-only result cannot satisfy language execution.

### M21 | Independent qualification and release decision

Helium freezes a holdout suite independently of Neon. Rebuild the exact candidate from isolated clean outputs twice. Run baseline and new milestone regressions, proof roots, differential cases, negative controls, mutation tests, feature-denial matrix and performance comparisons. Validate stale-cache invalidation by changing one relevant input at a time. Compare stable artifacts, explain permitted metadata differences and keep raw logs. Confirm all CLI acceptance paths agree with the authoritative checker.

Audit the evaluator itself. Corrupt a known result, skip a required test, remove a proof, replace a manifest identity and alter an artifact after validation. Every injected fault must be observed at its intended boundary. Use SES AUD to report assumptions, covered callers, exclusions, controls, results, independent review and residual risks. Reconcile README, ledger, trust document, extension matrix and actual CLI help. No release publication.

**Exit** — Deliver a single aggregate replay command with a nonzero failure status for unmet mandatory evidence, a fresh decision record for the exact revision and a list of unsupported profiles. No full-language or whole-hardware certification claim. A milestone can finish its review with a negative release decision. Keep incomplete implementation gates marked open.

## 5. Four deferred features | mandatory preparation, zero activation

All four existing identifiers remain DEFERRED throughout M14–M21. No user-facing enable flag, implicit fallback, host auto-selection or certified output may activate them. Keep requireAuthorized and Rust policy guards aligned. Apply denial at the earliest applicable boundary and revalidate on import, cache reuse and final acceptance. Preserve the existing authorised rows. Future priority below reflects planning only.

| Priority and row | Preparation within this contract | Future activation prerequisites |
|---|---|---|
| 1. relaxedWeakMemory | Start a non-normative semantic design note in M14. Document atomic event identity, reads-from, modification order, synchronises-with, happens-before and candidate restrictions on invented values. In M19 ensure transformations do not assume stronger ordering than declared. Record expected message-passing and store-buffering cases as design witnesses only. | Explicit ratification of allowed executions, model and target mapping, checked refinement and litmus coverage. Preserve existing acquire/release and seq_cst policy. No relaxed execution. |
| 2. riscv64Target | In M14–M17 isolate target layout, register classes, flags or direct comparison branches, instruction widths, relocations and ABI contracts behind the smallest useful target-specific boundary. Document RV64 extension selection and psABI questions. | Ratified base and extension set, formal ISA coverage, ABI/encoder/relocation proofs, independent execution and artifact validation after x86-64 stabilises. |
| 3. aarch64Target | Reuse the same boundary. Note SP and zero-register roles, W/X views, condition state, calling convention, alignment, memory ordering and relocation differences. No second backend implementation. | Approved AArch64 profile, AAPCS64 contract, qualified ISA/memory model and composed validation. |
| 4. avx512 | Keep vector width, lane type, masks and target feature requirements explicit. Record EVEX, ZMM, mask merge/zero behaviour, CPU and OS state support, dispatch and fallback as unresolved. | Prior SSE2, AVX and AVX2 qualification, precise AVX-512 feature subset, verified encoding and lane semantics, dispatch policy and target evidence. |

Build a table-driven regression for each deferred identifier. Test explicit requests, mixed authorised/deferred requests, crafted intermediate metadata and stale or wrong-target cache entries through each applicable boundary. An input requesting two features must fail if either is denied. Reject unknown identifiers. Require a valid x86-64 control on the same harness, no newly emitted artifact on denial and no false success through report or validation commands. Where an interface does not exist, test the actual nearest consumer and document its scope. No speculative framework or stub backend solely to satisfy tests.

## 6. Resource budget, evidence and handoff

Apply SES LSS-09. Prefer borrowing and fixed arrays when shape is invariant. Use bounded buffers only with proved capacity or explicit failure. Compare pooled storage and Vec before adopting SmallVec for usually short variable lists. Measure the common and tail sizes, inline footprint per node, spill behaviour and aggregate memory. Keep pure helpers core-only where feasible, justify alloc and isolate std host services. Review direct, transitive, build, test and proof dependencies separately. No unsafe rewrite for dependency-count optics. Keep supported builds independent of AVX2 and AVX-512 by default. Avoid unbounded parallelism on constrained hardware.

Reuse existing tools/replay_m*.sh conventions. Provide discoverable replay entry points for M14–M21 and an aggregate runner. Prefer existing tools over new dependencies. Record exact commands, pinned revisions, input digests, seeds, raw exit statuses, environment, output digests, counts, skips, checker versions, theorem assumptions, reproducibility limits and owner/reviewer identity. Never report a planned command as executed. Separate test success from proof and artifact acceptance. Preserve a minimal regression per resolved root cause.

Use the existing docs/ledger.md as the index. Link evidence instead of copying logs everywhere. Include the supported profile matrix, deferred design note, proof dependency map, benchmark decisions, target/ABI trust limits and SES AUD qualification. Use one row per claim. Reopen a closed row only for a changed dependency, newly discovered counterexample or unsupported earlier assertion.

Final response must fit the evidence. Report actual revision and uncommitted diff identity, highest contiguous accepted milestone, M14–M21 verdicts, F01–F08 status, four denial outcomes, exact tests and proof coverage, independent review status, measured improvements and regressions, commands to reproduce, remaining assumptions and first open obligation. Use PASS, FAIL, BLOCKED or PENDING. Keep experimental, conditionally certified and certified scope separate. No percentages inferred from milestone counts. No additional milestones without explicit direction.
