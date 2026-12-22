# QF report • HOVA v0.8 package (QF-01..QF-04, B0..B5)

One report. No product change, no release, no v0.9. **RELEASE HOLD.**

## Identity and baselines

| Object | Value |
|---|---|
| Product SHA | `85e17a65179d15e9c2677a34916c5901d2804bd1` (tree `93f7a6a…`) |
| Qualification source (PREP) | `5b2dd18533cd01870bbd3ea486286aba084c77dd` (branch `hova-qf-v08`), clean detached checkout |
| Historical checkpoint | `d759a34d75163722bd29125679a16b8b849230db` (read only, not an oracle) |
| Package integrity | `HOVA_v0.8_QF03_B0-B5_Neon_Helium.zip` root `SHA256SUMS` and `prior/SHA256SUMS` verified; `pin.py` → "Checkout pins match. No qualification verdict." The external reviewer copy of the package was not available, so only its internal sums were checked. |
| New authority (qualification repo) SHA | **UNKNOWN** — no reviewer-controlled repository exists; the local working-copy patch is `qf.patch` in the report directory, not an authority SHA |
| Workflow ID / run / attempt / URL | **none registered, none run** |
| Reviewer identity / independence | **none** — every local result is SELF-REVIEW |
| Roots | historical local R1 only; **no independent R2, no RT** |
| T | local HOVA-T exists, **trust UNASSESSED** (shared origin and shared GCC/binutils risk) |
| Attestation subject / verification | no official attestation; local subject materialization stays **BLOCKED** on UNKNOWN pins |
| Publication | PREP branch `hova-qf-v08` at `5b2dd18` in `dzul-x64/programming-language`; this follow-up patch is local at `/tmp/opencode/hova_work/qf03-qf.patch` and has **not** been pushed |
| F08 | not re-audited and not expanded |

The product checkout was never modified. All patches are in a copy outside it.

## QF results

### QF-02 • closed decision when evidence is incomplete

- **Initial reproduction:** `python3 -I tests/gate_probe.py <workspace> --baseline` →
  "Expected defect reproduced on both incomplete inputs": `{}` and `{"R1": "PASS"}`
  were both accepted as DONE.
- **Change:** `evaluate.loads_strict` rejects duplicate keys at every level,
  NaN/Infinity and overflow to infinity. `eval_review` requires exactly
  `B0..B5`, each value the exact string `PASS`, for DONE; approval field types
  are strict; gate input inside the approval is rejected. `cmd_review` takes
  gates only from the immutable reconciliation snapshot for the exact campaign,
  run and attempt, binds the approval to that snapshot digest and the evidence
  subject digest, rejects expired and reused approvals, and requires reviewer
  identity from a verification document anchored in reviewer pins.
- **Negative tests:** the patched probe passes **125 negative controls and one
  positive**; permanent tests add duplicate keys at top level and nested, NaN,
  Infinity, `1e999`, extra/missing gates, approval gate injection, expiry, reuse,
  and unverified authority.
- **Positive control:** one structurally valid approval is accepted by the
  probe. The complete synthetic authority path writes only `SIMULATED` with
  `official: false`; it never writes an official review document.
- **Deployment:** the workflow guard and decision job were updated; `review`
  now passes `--reviewer-verification` from reviewer storage. **Not run.**

### QF-03 • real reconciliation (follow-up package, base `5b2dd18`)

- **Initial reproduction:** on `5b2dd18`, `python3 -I repro.py "$BASE" "$OUT" baseline`
  printed `SYNTHETIC ONLY baseline ('PASS', '962 planned B1 rows with unique,
  hash-matched raw documents')` for 962 documents that all said `FAIL rc=99`.
  The producer wrote `records.jsonl`/`summary.json`, but no code transformed them
  into `ev.base/legacy/index.jsonl`; `_legacy_gate` accepted whatever index
  existed and used the producer's status as the outcome.
- **Change (producer):** `cmd_legacy` now runs the adapter once and then
  `ingest_legacy` re-reads every recorded byte. It requires record order and
  identity to equal the frozen plan, refuses a prefix/limit, verifies every
  stdout/stderr/target/dest/trace digest and size, refuses symlinked or
  escaping paths, copies each artifact into content-addressed evidence, writes
  one raw document per ID-stage, and writes `index.jsonl` atomically last. An
  incomplete stream keeps partial raws for diagnosis and gets no index.
- **Change (gate):** `_legacy_gate` loads the plan authority strictly, binds
  the tables to the authority `SHA256SUMS`, requires the pinned plan digest,
  expands argv literally (no eval) and compares it to the frozen plan, verifies
  every index/raw reference once, and decides each of the 962 stages with
  `runner/lib/legacy_rules` (pure facts + authority tables). Producer
  `status`/`reason` are never consulted. `RECORDED`, unknown kinds, missing
  rules and missing setup cannot pass. Cross-stage binding requires every
  executed target to be the artifact built earlier in the same attempt; the
  `V04/export_c` client path requires exact `h_mix/h_neg/h_put` symbols and the
  executed ELF to be the linked object. D0–D5 setup is required separately.
- **Negative tests:** 18 new controls in `tests/test_qf03.py`: wrong bytes with
  consistent digests fails that ID; producer PASS/FAIL labels cannot change the
  verdict; raw inode alias, missing log, old attempt, wrong root, changed
  snapshot, plan change, authority-table tamper and duplicate index row are all
  refused. Predicate tests reject a non-SIGILL trap, a RIP that is not UD2, a
  wrong client symbol set, an unlinked executed ELF and an undecidable stage.
- **Positive control:** a full isolated fixture with 962 B1 entries in the real
  producer format plus all 136 boot identities reaches
  `READY_FOR_REVIEW` through the real `reconcile` CLI with all six gates PASS.
  The fixture uses test-only trust; the official review path still rejects
  synthetic authority. This is simulation, not B0–B5 evidence.
- **Deployment:** not run. The legacy job still needs a reviewer-owned runner,
  the real `$AUTH`/`$P5`/`$V06` prefixes, the observer binary and a full replay
  (hours, 962 stages) before any real B1 number exists.

### QF-04 • verifiable attestation

- **Initial reproduction:** `cmd_attest` returned 0 with
  `github_attestation: "NOT_RUN"`; the subject document carried its own digest
  and the signature wrapper instead of materialized payload bytes.
- **Change:** the subject is a canonical payload containing product and tree,
  workflow digest, S/L/T pins, run and attempt, every raw entry hash, the index
  digest, the reconciliation result and the trust boundary. The exact bytes
  given to the attestation action are the bytes hashed. Attestation status lives
  in a separate document. `attest_verify` requires a positive, non-synthetic
  verification bound to the same subject digest and to pinned repository,
  workflow, commit and predicate. The `attest` job uses a pinned
  `actions/attest` step behind an approved-pin guard and verifies afterwards.
- **Negative tests:** no verification → rc 3, `attestation: BLOCKED`; synthetic
  verification → BLOCKED; UNKNOWN provenance pins → BLOCKED; duplicate and
  non-finite JSON rejected.
- **Positive control:** the materialized subject file hash equals the attested
  digest exactly.
- **Deployment:** the attestation action SHA is **REVIEW_REQUIRED**; the job has
  **not run**.

### QF-01 • deployment

- **Change:** `DEPLOYMENT.md` is the owner runbook: repository, protected
  authority ref, workflow registration proof, runner labels, environments,
  storage layout, action pins and prohibited contents. The workspace is already
  rooted at the target layout (`runner/`, `oracle/`, `observer/`, `configs/`,
  `pins/`, `kit/`, `hova-t/`, `tests/`, `.github/workflows/`).
- **Verification:** `python3 -I oracle/check_workflow.py .` prints OK for both
  workflows. `actionlint` is unavailable here (recorded gap).
- **Status: NOT DEPLOYED.** No GitHub repository, workflow ID, protected ref or
  environment exists locally. That cannot be claimed as done.

## B0..B5

No number below is independently accepted. The local column is SELF-REVIEW only.

| Gate | Independently accepted | Local evidence (SELF-REVIEW) | Unproven and why | Status |
|---|---|---|---|---|
| B0 | none | product pin and cleanliness verified this session at 85e17a6; source checkout 600e60b clean and hash-verified | reviewer workspace control, runner image, TCB closure, official metadata | **BLOCKED** |
| B1 | none | historical report: 337/337 IDs, 962/962 stages, 228 ELF, 38 trap, 41 sysrun, 10 injections, 961 PASS + 1 RECORDED (`V04/export_c`). New producer/gate path passes a 962-row simulation; a real replay has not run on this base. | independent observer, official index, per-ID records, D0–D5 setup; no real replay yet | **BLOCKED** |
| B2 | none | historical R1: seed→C1, C1(S)→C2, C2(S)→C3 | R2 has no independent root; no second build set | **BLOCKED** |
| B3 | none | historical R1_23 and recovery | R2_23, roots_22, roots_33, cross_12, cross_21 | **BLOCKED** |
| B4 | none | historical R1: 36/72 compile, 24/48 exec, 12/24 negative, 3/6 trap | R2 corpus and its traps; official oracle | **BLOCKED** |
| B5 | none | T controls pass locally; practice `cmp Z X` equal (`aedecf24…` fingerprint only) | T trust, independent RT, official X, compare_X, 136-row reconciliation | **BLOCKED** |

## Verdict

- **Product verdict: BLOCKED.** No frozen-contract violation was confirmed
  (`FAIL` is not justified), and the independent obligations are not proven
  (`DONE` is not justified). **RELEASE HOLD.**
- **Infrastructure defects:** QF-02, QF-03 and QF-04 defects were reproduced and
  fixed with permanent controls; QF-01 is prepared but not deployed.
- **Operational readiness:** not ready. Missing reviewer control, two roots, RT,
  trusted T, registered workflows, environments and approved action pins.

## Rulings

1. **Did not replay B1.** Historical artifacts exist on this host but remain
   SELF-REVIEW and cannot gain independence from a rerun here. Cost if wrong:
   B1 evidence stays uncredited.
2. **Did not simulate R2** with a container or second folder; the authority
   forbids it. Cost if wrong: B2–B4 stay open.
3. **Did not attest anything.** No approved action SHA, predicate, OIDC job or
   reviewer exists. Cost if wrong: provenance remains unproven.
4. **Did not credit the historical flat-summary evidence.** It has no per-ID
   producer records; the strict reconciler indexes 0/136. Cost if wrong: 65
   local claims stay local-only.
5. **Kept the product checkout untouched**; all changes are in a copy. Cost if
   wrong: none observed; the patch is captured in `qf.patch`.

## Deferred minors

- `actionlint` and a real GitHub Actions dry run are not available locally.
- Normalizing `gh attestation verify` JSON into the policy document is a
  reviewer-owned step; the interface is documented, not implemented.
- The REJECT diagnosis check only accepts codes with a frozen marker
  (`SEM_*`, `PROJECT_ERR NAME/WRITE/TYPE/RESULT`). Other authority codes stay
  BLOCKED until a reviewer freezes their mapping; no mapping was invented.
- `dx.jsonl` is not bound by an authority checksum; only `full07.jsonl` is
  bound by a campaign pin. A reviewer must pin both on the authority ref.

## Evidence artifacts

Working copy `/tmp/opencode/hova_work/qf03-work/`; patch
`/tmp/opencode/hova_work/qf03-qf.patch`. Verification: `tests.txt`
(124 tests, OK), `workflow-check.txt`, `probe-baseline.txt`,
`probe-patched.txt`, `repro-baseline.txt`, `repro-patched.txt`.

## Trust boundary and remaining gaps after review

- Reviewer and attestation verification documents are decoded claims checked
  against pinned strings; the signature check itself is `gh attestation verify`
  with a locked CLI, and normalizing its JSON is reviewer-owned. Whoever can
  write those documents in reviewer storage is inside the trust boundary.
- The 962+136 positive fixture proves the mechanism, not the product. It uses
  synthetic facts and test-only trust; no official campaign was run.
- B1 still needs a full real replay with the reviewer observer, the real
  authority prefixes and D0–D5 setup before any B1 number is real.
- The legacy adapter's observations (`before`/`after` snapshots, events) are
  recorded by the same producer; the gate verifies their shape and cross-checks
  them against the authority, but cannot independently re-observe a past run.

