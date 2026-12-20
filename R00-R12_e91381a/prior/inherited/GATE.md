# Evidence and independent decision protocol

## Three distinct checks

1. SHA256SUMS detects inconsistent packet contents. Authenticate the archive hash through a separate protected channel. A digest stored beside editable data cannot establish provenance.
2. tools/preflight.py checks a limited final evidence projection for structure and exact matching. It never authorises release, verifies a theorem, authenticates a root, reads raw logs or proves a build occurred. Fabricated but well-formed inputs can match. Never use its exit code as the release decision.
3. The independent qualification service must capture the actual execution, validate raw evidence, enforce the original semantic contract and issue its own verdict. Implement or integrate this outside the trust of the candidate, with review before use. Without that service the only permitted overall outcome is HOLD. The tool in step 2 supplements this service.

## R00 external lock and R01 integration

Neon proposes the expanded policy before observing candidate outcomes. An independent authority reviews every inherited requirement and material failure class, freezes the expectation manifest, checker code, oracle, historical inventory roots, tool identities, validity interval and resource bounds. Use a protected CI revision or separate read-only authority unavailable for candidate writes. Pin exact versions rather than mutable branch labels. No key or secret belongs in the checkout. Verify authority provenance before starting the candidate. Reject writable overrides and candidate-provided trust anchors, including proofs, checker paths, command resolution and environment. A changed authority opens a new decision and cannot erase earlier failures.

Separate stable expected outcomes from later run binding. Bind that unchanged policy to one immutable candidate, two independently materialised roots and a unique run before qualified execution. Never learn expectations from the observed outcome. Prevent candidate processes writing the collector, oracle, lock, other roots or adjudication store. Collect raw child statuses via the parent process boundary. Protect output identity, record order, attempts and cancellation. Retain raw logs and both build manifests. Hashes must be recomputed on the actual consumed bytes. Verify source-to-output continuity, not just names. Fail if the independent controls cannot establish these boundaries.

## Files to deliver outside generated trees

| Artifact | Required content |
|---|---|
| authority.json | Policy version and digest, provenance, protected source, scope, trusted tools and roots, capabilities, resource limits and exception history |
| obligations.json | Expanded atomic IDs, parent index IDs, exact source locations, profile, claim, invariant, actual consumer, dependency edges, expected and forbidden observations, independent oracle, method, risk, units, invalidation triggers |
| inputs.json | Base, working snapshot, final tree including consumed untracked inputs, exclusions, environments, tools, configuration, seeds, target, timestamps and command descriptions |
| observations.jsonl | Key, independent collector identity, start/end, cwd, argv, child process, actual exit/signal, cause, typed results, fixture identity, phase reached, effects, logs and output hashes for every attempt |
| proofs.json | Exact theorem expressions and quantified domains, instantiated values or binding IDs, complete premise graph, axioms, kernel command/status, trusted translation and residual assumptions |
| replay/ | Valid, fault and restored outputs for both roots, nonsemantic differences, regression seeds, mutation effects, old versus repaired causes, unreduced raw logs |
| decision.json | Derived per-obligation outcomes, denominators, mandatory failures, scope and final decision. Never consumed as its own authority. |
| REPORT.md | Completed SES template, claims versus evidence, independence, limits, commands, recovery and next blocking edge |

Provide the exact setup, single-root replay and two-root comparison commands with real paths in the report. Preserve tools/setup_env.sh and tools/replay_a1_a7.sh where applicable. Integrate controls into the actual release route and demonstrate direct failure propagation from child to final adjudication. Do not replace the historical M00–M21 inventory with a count of passing text lines.

## Projection format for the packet tool

contract/requirements.json contains 111 decision IDs, 13 work packages, 11 findings including subfindings and eight SES rules. Each entry is an index anchor, not a complete acceptance test. The primary field is a navigation hint. Every conjunct, target, configuration and failure class must expand into the external policy. Apply AUD throughout. Historical approval of Domain 01–02 is not proof of implementation.

Use an external exporter to create the following two UTF-8 JSON objects. Values below are format notes. Do not generate a production policy from the synthetic self-test. Failure to export complete raw evidence blocks qualification. Never silently filter failed rows or collapse different units into a single run count.

- POLICY has exactly schema (hova.preflight.1), scope (R00-R12), index (SHA-256 of exact requirements.json bytes), candidate (SHA-256 of canonical input manifest), run (fresh ID), roots (two distinct root IDs), checks (array of expected rows).
- Each row has exactly key, status, rc, reason, phase. Key is an array of seven strings [index ID, root ID, R-phase, atomic case ID, configuration ID, mutation ID, attempt ID]. Phase in the row identifies the exact consumer, distinct from R-phase in the key. Tokens use ASCII letters, digits, period, colon, dash or underscore, beginning with a letter or digit. Use unique cases to preserve every atomic obligation. Attempt is "1" for a fresh final run. Prior failed attempts remain in the append-only raw history. A retry may not replace a mandatory failure.
- Each index ID needs at least a positive and negative control in each root for this final projection. For process and proof claims, challenge the decision mechanism itself. Keep every additional mandatory case. Positive row uses PASS, integer 0, reason OK and mutation none. Negative row uses REJECTED_AS_EXPECTED, a specified adapter exit 1–125, a distinct non-OK reason and actual mutation ID. Keep raw signals and native statuses separately. A trap-specific adapter must validate the true site and effect before mapping to its own status. Infrastructure faults cannot be reclassified as semantic rejection.
- EVIDENCE has exactly schema, policy (SHA-256 of locked POLICY bytes), candidate, run, observations. Each observed row has the same fields as its expectation plus raw_sha256 for the independent record. The external gate must verify the digest, record authenticity, typed outcome, exact side effects, origin and timing. No summary is accepted by the projection.
- This restricted final projection handles one fresh attempt only. Separate performance repetitions by predeclared case IDs. Reject incompleteness, unknown fields, malformed encodings, duplicate keys, unsupported outcomes and extra observations. Store prior attempts and all invalidations under their original identifiers. Never use a new run ID to launder a failed candidate.

~~~sh
python3 -I -B tools/preflight.py "$LOCKED_POLICY" "$OBSERVED_PROJECTION" "$EXTERNAL_POLICY_SHA256"
~~~

Obtain the digest from the trusted service. Computing it from a candidate-supplied file defeats A4.2. The full adjudicator must detect a well-formed projection referring to missing, forged or semantically wrong raw records even when this structural test succeeds.

## Non-negotiable decision rule

For every atomic obligation verify full source coverage, authorized premises, nonempty domain, checked evidence, genuine positive and material negative controls, exact cause and restored result. For every release decision independently reconcile units in both directions. Reject omissions, surpluses, order changes where significant, equivalent-looking IDs with different meanings, skipped commands, empty tests, unresolved debt and unsupported scope changes. Do not treat an expected rejection as a generic process failure. Preserve raw status and reason.

HOLD if any dependency is unknown or any mandatory condition fails. A tool failure is BLOCKED, an unconnected theorem is UNPROVEN, an unresolved demonstrated defect is FAIL. All prevent promotion. Only the protected authority can issue scoped PASS for the exact candidate with all mandatory obligations satisfied and no unapproved narrowing. Preserve the earlier HOLD decision as a separate historical result.

Challenge the final service with valid but unrelated proofs, a stale manifest with regenerated local hashes, changed theorem type, wrong target, wrong return value with correct exit, wrong trap site, falsified success text, substituted independent reviewer, truncated logs, concurrent replacement and forced unconditional rejection. Restore good inputs after each case. An evaluator that always returns HOLD cannot qualify itself.
