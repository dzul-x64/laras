# AUD — Audit Standard

Proposed v0.1.0. The [catalogue](../rules.yaml) defines mandatory rules when adopted and applicable. The following procedure explains their use. A project may adopt AUD independently. Existing stricter obligations remain in force.

## 1. Define the decision before inspecting results

Write one falsifiable claim for each decision, identify the consumer of the result and state the cost of a false pass. Freeze the baseline, candidate revision including local changes, configurations, supported inputs, trust assumptions, exclusions, hard constraints and measurement tolerances. Assign stable IDs to claims, invariants, failure cases and evidence. Preserve prior versions of the manifest when scope changes.

Map the affected path from producer to final consumer, including state, retries, concurrency, persistence, authority, dependencies, resource limits, failure and recovery paths. Include the collection, aggregation, grading and release logic that produces the decision. Use a reasoned exclusion where an interface cannot affect the claim. Escalate scope when a finding reveals a missing dependency.

## 2. Establish verification obligations

For each invariant record the precondition, observable postcondition, forbidden outcome, smallest counterexample, method, oracle, supported configurations and evidence required to decide it. Include successful, failed and unknown outcomes. Cover interactions that can violate the invariant even when each component passes alone. Identify which obligations are mandatory before observing the candidate.

Choose the least expensive adequate combination. The [profiles](../risk-profiles.yaml) are cumulative and project risks can add obligations.

| Failure risk | Candidate evidence |
|---|---|
| Wrong boundary or feature combination | Specification examples, boundary and end-to-end checks, pairwise coverage plus explicitly dangerous higher-order cases |
| Lost identity, precision or attribution | Typed independent oracle, differential and property tests, metamorphic checks that preserve or change one relation |
| State, resource or recovery faults | State-machine traces, interrupted writes, cancellation, reordered events, fault injection and bounded stress |
| Weak evaluator | Passing control and deliberately wrong inputs, implementation mutations, missing or stale reports, checks of intermediate and final verdicts |
| High-consequence universal claim | Formal proof under named assumptions, or exhaustive enumeration of a declared finite domain with a completeness argument |

A test generator's seed, a high coverage percentage or a fixed number of clean runs cannot prove a universal property. Scope claims to observed evidence. Document untested platforms and combinations.

## 3. Challenge the decision mechanism

Derive expected outcomes from the contract independently of production logic. State whether independence covers the implementation, expected data, environment and reviewer. A separate pass by the author is a self-review. If a project requires a different reviewer, that obligation stays UNPROVEN until such review occurs.

Start with a valid passing case. Change one relevant fact at a time. Confirm rejection for the intended reason at the consumer and at the final gate. Include two individually valid values with swapped ownership, false success on missing data and a correct original paired with a wrong visible result. For scores and benchmarks, reconcile input identities, eligibility, failures, retries, denominators, units, uncertainty and evidence provenance. Separate independent measures so missing cost data cannot hide a correctness regression.

Keep the trusted list of required cases separate from the report under test. Reconcile every expected identity exactly once, even if storage or usage events are shared. Reject contradictory or incomplete records. Preserve reasons when several failures coexist. A critical failure cannot be averaged away.

## 4. Repair and reverify in one assignment

When authorised to edit, minimise the counterexample, retain it, fix the responsible layer and look for the same failure class in adjacent consumers. Recheck affected invariants, controls, integrations and final decisions. A change to an oracle invalidates every dependent result until replayed. Reuse unaffected evidence only with a recorded dependency argument. A read-only audit records findings and replay instructions without modifying the target.

Repeat until all mandatory obligations have a defensible disposition or a specific blocker prevents more evidence. Resolve independent checks first. A timeout, unavailable platform, lack of authorisation or untested deployment remains visible. Use explicit test and resource budgets. Exhaustion does not turn unknowns into passes.

## 5. Decide separately for each claim

Use PASS for a demonstrated expectation, FAIL for a counterexample, UNPROVEN for insufficient, stale, inconsistent or unavailable evidence, and NOT_APPLICABLE only with a reviewed rationale against the applicability rule. Never remove a mandatory case by declaring it optional after failure.

- Any applicable mandatory FAIL makes the claim unqualified. Keep all unknowns in the report.
- Missing, invalid or unproven mandatory evidence without a known failure gives insufficient evidence. Empty and wholly excluded scopes cannot qualify.
- Qualify only the named revision and configuration after all applicable mandatory obligations pass and exclusions are justified. Report advisory findings separately.
- Implemented means a behaviour exists. Tested means checks ran. Verified identifies discharged obligations. Qualified describes the scoped decision. Reserve proven for a precise proposition with a checkable proof or justified exhaustive result and explicit assumptions.

A qualification does not authorise publication, spending or a default change. Reopen it on material code, environment, requirement, data, oracle or assumption changes and on new counterexamples.

## 6. Worked example

A batch contains two requests A and B. The obligation is that each result restores its own input. A checker compares the set of restored byte strings to the set of originals. Swapping A and B passes that checker. An independent check keyed by request ID rejects both mismatches. The evaluator fails even if the unmodified application passed its examples. Retain the swap as a regression, repair the check and replay every qualification that relied on it. Two identical inputs may legitimately share one reference and still require two verdicts.
