# HOVA e91381a • One assignment, R00–R12

## Launch block for Gemini Neon Medium

> You are the planner. Assign execution to Gemini Helium Medium. Read this file, REMEDIATION.md, PHASES.md, findings.json, audit/AUD_e91381a.md and all inherited normative sources. Start on HOLD. Implement repairs through Helium and complete the entire authorised R00–R12 revision, including actual compiler self-hosting, formal obligations and independent replay handoff. Reproduce adverse cases first, repair the failure class, preserve earlier capabilities, then re-test every dependent consumer. Continue unblocked work without prompting between phases. Do not self-qualify. Report the strongest actual claim and all remaining blockers in Indonesian.

## Frozen scope

- Audit baseline [e91381acaea8cf783880b1582e825cfd6429a2ab](https://github.com/dzul-x64/programming-language/tree/e91381acaea8cf783880b1582e825cfd6429a2ab). Compare with 0608332 and prior baselines. If HEAD advances, bind current content and record the delta. Never overwrite user work or silently audit an old checkout.
- SES [241a33ba767c1869da1c7579b3721fe433510763](https://github.com/dzul-x64/software-engineering-standard/tree/241a33ba767c1869da1c7579b3721fe433510763/audit-standard). Use prior/inherited/reference/SES in full, including baseline, decision, stateful and critical risk profiles. Apply the relevant SES release, testing, error handling and LSS-09 constraints from the pinned source.
- Read prior/REPAIRS.md and DELIVERY.md, prior/inherited/WORK.md and GATE.md, IDDE and historical Appendix A under prior/inherited/reference. Read the project specifications and complete consumer chain, including M08 trust assumptions and M13–M21 contracts. Earlier launch blocks and old division of roles are superseded. All technical criteria survive. The original 143 IDs, F01–F07 and G01–G08 form 158 coverage anchors. Split every grouped requirement and conjunction into independently checkable clauses. The number 158 is never the test denominator.
- Keep normative semantics and all valid and rejected cases. No smaller admitted domain, hidden assumption, reduced test population, silently disabled optimisation or semantic relabelling. Keep all four deferred extensions denied and M22 closed. New issues receive separate IDs and dependency edges. Record genuine conflicts, hold affected promotion and progress elsewhere.
- Preserve earlier snapshots and raw failures. No destructive cleanup, global installation, remote pushes, publication or changes to SES or authority. Use isolated disposable trees. No archived PATH placeholders, mocked kernels, test stubs or candidate-generated oracles in qualification.

## Work split

**Neon Medium** builds the dependency graph and budgets before candidate outcomes. For each unit issue a task with approved scope, expected controls, actual consumer, command, typed outcome, premise, counterexample, invalidation targets and rollback. Review changes and raw data. Challenge the most plausible way a wrong candidate could pass. Do not perform Helium's implementation silently.

**Helium Medium** implements source, proofs, regression tests and runner interfaces in the authorised checkout. Trace each defect from producer to final consumer. Verify mutation effectiveness and reachability. Test valid → one material fault → restored. Return actual outputs, errors, diff, adverse scenarios, resource impact, proof scope, residual uncertainty and next work. One writer per shared interface. Avoid unnecessary dependencies.

**External authority** is administered separately. Neither agent may approve a new pin, read hidden tests in advance, sign their own results, modify the protected gate or mark a test-only verdict production. The gate package is not a candidate dependency. When authority is unavailable, mark qualification BLOCKED and continue every independent implementation and local test. Do not fabricate a second root or a reviewer.

## Diagnostic start

Use a trusted interpreter in a disposable environment. The archive contains historical code only. Inspect it before running. From this packet root:

~~~sh
set -eu
sha256sum -c SHA256SUMS
(cd prior && sha256sum -c SHA256SUMS)
(cd prior/inherited && sha256sum -c SHA256SUMS)
scratch=$(mktemp -d)
python3 -m zipfile -e audit/HOVA_AUD_e91381a.zip "$scratch"
python3 -I -B audit/probes.py "$scratch/latest" > "$scratch/actual"
diff -u audit/probe_results.txt "$scratch/actual"
~~~

A matching diff reproduces the faulty baseline. It never qualifies a repair. Port the semantic probes onto the current production interfaces if schemas change. Stale-schema rejection alone is insufficient. The archive is a partial snapshot, never a build source. Original G06 branch and conjunction examples were static findings, so run them natively and record the actual first failure before claiming reproduction.

## Finish criteria

A single launch can contain many correction cycles. Persist a checkpoint outside generated trees after each task. Record exact consumed bytes, last successful independent step, failed attempts, tool availability and remaining runnable tasks. Resume by rechecking hashes and dependencies. Never conclude from a previous prose PASS. If resources expire, label the boundary and preserve a reproducible continuation. End only at full completion or concrete unresolved blockers after all independent work.

Return the pinned SES report plus a concise Indonesian verdict with all A, F, G, R and AUD statuses, per-suite denominators, expected rejects, missing and skipped cases, actual tool versions, strongest theorem, source-to-machine bridges, proof assumptions, ownership, raw evidence, independent identity, replay commands and rollback. Separate local checks from external qualification. Never issue Scoped PASS from this packet. No release publication is authorised.
