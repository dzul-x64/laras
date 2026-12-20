# Scoped audit report

Record decision, owner, mode, baseline, candidate SHA and diff digest, configurations, tool versions, input manifest identity, oracle version, environment, exclusions, assumptions, budget and acceptance limits.

| Claim | Invariant and scope | Failure case | Required method and independent oracle | Evidence ID and replay | Status and limitations |
|---|---|---|---|---|---|
| C1 | I1 | F1 | | E1 | UNPROVEN |

For each evidence ID record command, fixture or seed, expected and observed results, timestamps, counts including skips, sanitised artefact digest and provenance. State which dependencies invalidate it.

| Control or mutation | Intended rejection | Observed reason | Final verdict | Evidence |
|---|---|---|---|---|
| Valid control | None | | | |
| Wrong ownership | Identity mismatch | | | |
| Missing required record | Insufficient evidence | | | |

List affected callers, corrections, regression tests, replays and remaining risks. Document excluded obligations and the reviewing authority. Separate independent checks from self-review. Conclude per claim with qualified, unqualified or insufficient evidence, the exact scope, assumptions, residual uncertainty, rollback and reopening triggers. Attach proof references only where justified.
