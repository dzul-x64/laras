# G01–G08 • Repair instructions and adverse cases

The reason codes in findings.json are audit categories. Before evaluation map them to exact child return, phase, diagnostic, actual effect and source identity. Matching an error string is insufficient. Keep negative tests at the real consumer and at the enclosing decision route. No successful count may be generated from the target count.

## G01 | Candidate provenance

Replace git rev-parse HEAD as candidate_sha256 in tools/collect_evidence.py. Store Git revision and algorithm separately. At e91381a, the 40-character value 2cf590b37095cefe44102ed69544fc162479e90e identifies the parent. Do not infer which working bytes actually produced its historical results.

Have the protected service prepare a deterministic, read-only build input snapshot. Hash all declared sources, consumed untracked files, generated inputs, submodules, locked dependencies, options, ABI, target, proof and runner dependencies separately and as one canonical manifest. Use sorted canonical relative paths, fixed encoding, unambiguous framing, lengths, executable modes and content digests. Reject escaping links, ambiguous aliases, duplicate normalized paths and unknown inputs. Explicitly separate evidence-only changes from the build input tree. Bind builds to the same sealed bytes they read, with monitored accesses or a hermetic allowlist. Never infer coverage solely from git ls-files. Capture both root-specific environments and the common semantic input identity.

Challenge unchanged HEAD with changed worktree, omitted untracked source, stale parent, edited file after hashing, wrong toolchain, swapped root, mixed event set, invalid digest length, restored byte-identical checkout and metadata-only evidence commit. Store actual opened content identity and invalidate descendants. Do not retroactively relabel old events with the latest hash.

## G02 | Mandatory historical inventory

Replace discovery-by-existence. Enumerate exactly experiments/m00/replay.sh and tools/replay_m01.sh through tools/replay_m21.sh in the independently approved historical plan. Enumerate each subordinate invocation, proof and holdout separately. Geometric totals, command presence and console PASS text are not evidence of execution. A missing script remains in the denominator and blocks. Run from the intended working directory, capture process lineage and independently verify final observations. Remove M00, rename a middle script, replace its body with exit 0, hide a failing child, duplicate one ID to maintain count and reorder dependent steps. Reconcile all 22 valid scripts and actual subcommands after restoration. Keep any new tests outside that historical count.

## G03 | Authentic evidence, including F01

Separate the expected plan, protected process capture, independent checking and presentation. Repair tools/collect_evidence.py and generate_r00_r12_deliverables.py and all consuming paths. Never let observed units declare their own expected_rc, allow_empty_log or authoritative argv. Enforce exact argv including executable identity, working directory, constrained environment, start/termination records, child events, exit versus signal, timeouts, typed outcome, artifacts and side effects. Require agreement between sealed observations and independent raw checks. Contradictory output must hold pending diagnosis even if rc=0. Do not solve this by searching for PASS/FAIL words. A legitimate successful rejection can contain failure text.

Run all audit/probes.py variants. After fixing, baseline and restoration must agree with authenticated inputs. Missing log, changed failed log plus updated local hash, rc 127 relabelled expected, removal of R06 plus manifest entry, substituted candidate and argv=true must each fail at the appropriate boundary. Add a real child that returns failure under a parent returning success, stale and truncated records, interrupted collector, simultaneous writers and a prior green output. Derive summaries solely from verified records. A global HOLD does not excuse an invalid local success. Invalidate the historical 39/39 claim and recompute fresh denominators.

## G04 | Authority and policy domain separation

Separate a test-only caller from production. Production cannot trust an arbitrary --policy plus --policy-sha256 pair chosen by the same caller. Verify a protected, independently provisioned trust root, authorised policy revision, issuer, audience, purpose, run freshness and exact candidate. Do not put a signing key in either repo. The local tool can produce diagnostics only. Synthetic success is always unqualified. Reject hova.policy.test.1 on the production route even with a valid digest. Require all outcome entries with exact types and no unconsumed fields.

Reject candidate+policy joint substitution, invalid or nonexistent ELF digests even when equal in both roots, deleted expected_outcomes, extra unrelated proof, unknown status, contradictory summary, stale run, duplicate key and unsigned nominally complete payload. Recompute actual ELF digests from the files, validate machine behaviour independently, and test recovery with genuinely authorised positive controls. Only a separate authority can issue a scoped verdict.

## G05 | Semantic reachability

For tools/generate_r00_freeze.py and check_r00_obligations.py keep all old empty-field and placeholder checks. Resolve the symbol in the exact language, module, overload, configuration and build revision. Trace its contribution to the promised consumer. A source grep or reachable symbol in an unrelated test is inadequate. Use a reviewed symbol map and causal challenge at the operation. Each ID needs a semantically relevant oracle. Requirement 1.1 cannot close by executing the matrix validator. Reject fake symbols for all 150 prior anchors and individually for each active consumer. Add real but dead, shadowed, wrong feature, test-only and unrelated functions. Pending features remain visibly pending, never silently removed. Validate the old ledger plus eight new anchors with a strict rolling migration that cannot select the old scope for a new claim.

## G06 | Sound VC generation

Inspect semantic/src/{check,vcgen,eval}.rs, frontend, cli/src/main.rs, SIR erasure and actual build admission. Run regression/contradictory.hova and bad_branch.hova. Capture parse, typed form, obligations, oracle evaluation, solver status and qualified output separately. A syntax error, omitted contract or arbitrary rejection does not discharge the test.

Prove satisfiability of the conjunction of preconditions in the exact type domain before accepting non-vacuity. A witness must be checked. Distinguish unsatisfiable, unsupported, timeout and unknown. Neither a nonliteral predicate nor a conjunction of individually satisfiable predicates suffices. Include signed/unsigned bounds, hidden contradictions and a valid narrow domain.

Generate obligations on a path-sensitive CFG or a proved equivalent. Track incoming environment, guard, branch, return site, effects, traps, short circuit, loop entry and every back-edge, break, continue, early exit and join. Unsupported executable forms yield an explicit unproven obligation. No wildcard that drops material statements. Check postconditions in the state at each return. Preserve widths, checked overflow, conversions, aliases and frame effects. Do not conflate divergence with fuel exhaustion. A valid program with no contract may legitimately have no user postcondition. A required verification run cannot become successful by emitting zero mandatory VCs.

For bad_branch test x=1 against result 0 and x=0 as a safe control. Add the reversed branch, nested condition, conditional assignments, two returns with one broken, and an infeasible path with checked proof of unreachability. Unsupported is safe containment but remains open for promised support. Verify the actual CLI decision and erasure semantics on the same artifact.

## G07 | Independent VC inventory

Derive the expected obligations independently from original source, binding and control-flow semantics. Do not generate both lists with the same traversal. Assign stable identities including function, source node, normalized path or equivalent proof region, property, occurrence, type and premise lineage. Compare exact multiset, formulas and binding. A shared name, a type set or a matching count is insufficient. For a merged obligation provide a machine-checked mapping to every original one.

Fault-inject before solving and downstream proof consumption. Remove one of five same-kind postconditions, duplicate another, swap two path bindings, replace the formula with True, weaken a signed comparison, delete a premise origin, omit an entire branch and recompute all incidental checksums. Require rejection by the production inventory checker. Show a legitimate alpha-renaming and a proved equivalent merge remain valid when supported. Never test merely by filtering printed lines.

## G08 | Implementation-to-proof connection

Map every formal theorem to exact inputs accepted by the production pipeline. Prove that the actual admitted typed representation and VC list correspond to the bound source. Verify generator correctness directly or check actual instances with a sound validator. Compose source validation, non-vacuity, condition completeness, proof kernel, erasure, lowering, actual optimisation, register/ABI validation, decoding and all ELF mappings. A theorem over Lean CExpr alone does not imply Rust VCGen soundness. An existing checkedAddU8 proof remains useful regression evidence only.

Retain theorem types and domains, transitive premises, actual invocation and imported axioms, trusted translations, clean kernel output, nonempty acceptance and full-profile coverage. Cross-pair a valid proof with a different program, formula, candidate or artifact. Mutate a single implementation edge while preserving valid Lean model proofs. The actual route must reject. Reject conclusions assumed as premises. Narrow per-feature proofs remain explicitly partial. No source contract can stand in for proof of emitted machine behaviour.
