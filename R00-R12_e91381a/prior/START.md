# HOVA • Repair 0608332 and complete R00–R12

## Single launch instruction for Gemini Neon Medium

> Plan and supervise the complete authorised revision. Assign all implementation, proof construction, diagnostic executions and repairs to Gemini Helium Medium. Read this packet and inherited requirements in full. Start on HOLD. Reproduce F01–F07 before patching. Repair their failure classes, invalidate dependent evidence and complete all remaining R00–R12 work. Continue independent work without waiting between phases. Never promote a candidate from locally generated results. Do not end at a plan, a local milestone, or a demonstration. Report unresolved obligations precisely. Use the Indonesian final report format below.

## Inputs and order of authority

1. Honour the user's decisions, the applicable checkout instructions and protected authority. Source [0608332384fb7a1afb08f79b7c8bb80199fd1cb4](https://github.com/dzul-x64/programming-language/tree/0608332384fb7a1afb08f79b7c8bb80199fd1cb4). Compare against 798ca69 and inherited baselines. Capture HEAD, tree, dirty and untracked inputs before changes. Preserve newer work and re-evaluate affected claims if revisions differ.
2. Read inherited/reference/HOVA_IDDE_01-11.md, the full project language and milestone specifications, inherited/WORK.md, inherited/GATE.md, inherited/START.md and inherited/reference/legacy including Appendix A. Apply [SES AUD 241a33ba](https://github.com/dzul-x64/software-engineering-standard/tree/241a33ba767c1869da1c7579b3721fe433510763/audit-standard) including all material profiles and report template in inherited/reference/SES. Follow related SES engineering rules including LSS-09. The initial package digest was dc3de9635e51a150523535d308faea7403748033407ee546e560ffb75c910bf2.
3. Read audit/AUD.md, results.txt, probes.py, REPAIRS.md, DELIVERY.md and contract/faults.json. This packet adds requirements. Its current role split overrides historical assignments. All prior technical obligations survive. Preserve 111 decisions, 13 phases, 11 historical finding IDs and 8 AUD rules, plus 7 new findings. These 150 anchors are a lower bound. A row count never establishes coverage.
4. If a normative conflict remains, preserve stronger obligations, record both sources, isolate the affected claim and carry on elsewhere. Do not silently invent semantics. Use provisional isolated experiments for unresolved choices. Only the project owner can authorise a change of scope.

## Operating boundary

Neon plans tasks, maps consumers, checks counterexamples and invalidation, reconciles actual outputs and reviews defects. Helium implements, tests, proves, repairs, records failures and checkpoints. Neither controls the external policy, held-out cases, signing identity, release evaluator or verdict. Do not move external authority into the candidate. Never let a candidate workflow supply the trusted runner revision. An extra account name, a writable /tmp folder, a second directory or a second invocation does not establish independence.

The external packet HOVA_0608332_Authority.zip belongs in a separate protected environment. Its offline receipt check is necessary under this delivery protocol but has no release authority. Do not give the agents credentials. If no authorised independent environment exists, prepare the complete replay handoff and run local challenges. Mark external qualification BLOCKED and overall HOLD. This must not prevent implementation or isolated research on other phases.

## Session protocol

- Work in bounded transactions. One writer for each interface. For every task Neon records scope IDs, actual consumer, proposed invariant, independent expected and forbidden observations, affected configurations, assumptions, budget, rollback and dependencies before results. Helium returns exact diff, commands, actual outcomes, strongest contrary example, failed attempts and affected downstream consumers. Neon rejects nominal or self-referential evidence.
- Use guards before state mutation, side effects and publication. Keep functional semantics and explicit local ownership. Justify every extra library, allocation and performance claim with measured workloads. Never trade correctness for a smaller dependency count.
- Persist the task graph and all attempts outside generated trees. On restart verify inputs, environment, history and outstanding obligations. Reopen all downstream claims after material edits. Preserve old evidence unchanged, clearly mark it superseded. Never erase failures to get a clean retry.
- No remote writes, release publication, deletion of existing user output, global installation or policy edits. Do not start M22. Keep avx512, aarch64Target, riscv64Target and relaxedWeakMemory denied through all entry points. Treat historical archives as data. Inspect scripts before executing in isolated disposable environments. Never use archived placeholder tools in qualification.

## First diagnostic commands

From the worker packet root with a trusted interpreter, check the supplied packet digest separately before extraction. Use a disposable copy of the audit snapshot to reproduce the old failures.

~~~sh
set -eu
sha256sum -c SHA256SUMS
python3 -I -B inherited/tools/selftest.py
d=$(mktemp -d)
python3 -m zipfile -e audit/HOVA_AUD_0608332.zip "$d"
python3 -I -B audit/probes.py "$d/snapshot" > "$d/baseline.txt"
diff -u audit/results.txt "$d/baseline.txt"
~~~

The historical probe prints observations. A matching diff confirms reproduction of defects only. If the production API changes, preserve tests of equivalent inputs at the actual consumer. A parser error on an obsolete format never discharges a semantic test.

## Required final response in Indonesian

Lead with HOLD or the signed scoped decision. Identify exact final candidate, diff from 0608332, authority and independence limits. Give one row per F, historical A including subfindings, R and AUD rule. Distinguish implemented, tested, kernel-checked, externally assessed and open. Give real per-unit denominators, missing and skipped observations, strongest theorem and assumptions, blocker and next runnable task, evidence locations, rollback and exact commands for setup, clean replay and two-root adjudication. Do not count requested work as executed. Only a separately authenticated external decision permits reporting qualification. No release action is authorised.
