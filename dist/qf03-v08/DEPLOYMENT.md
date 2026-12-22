# QF-01 deployment runbook • qualification repository

Status: **NOT DEPLOYED**. This tree is prepared locally; no reviewer-controlled
GitHub repository, protected authority ref, environment or runner exists in this
environment. Registration and approval are UNKNOWN and owned by the reviewer.
A workflow that has never run proves nothing about Q4.

## Source and patch delta

- Source workspace: `qualification/85e17a6/q1q4` from detached checkout
  `5b2dd18533cd01870bbd3ea486286aba084c77dd` (branch `hova-qf-v08`). The
  product checkout `85e17a6` was never modified.
- This working copy adds the QF-03 follow-up patch (producer → evidence → gate).
  The patch is kept outside the tree at `/tmp/opencode/hova_work/qf03-qf.patch`.
- Never copy into the qualification repository: `.git`, build output
  (`target/`, `__pycache__/`), locks, caches, credentials, or execution evidence.
  Private evidence belongs in reviewer-controlled storage, not in this repo.

## Target layout (repository root)

| Path | Content |
|---|---|
| `runner/` | `hova_runner.py`, `lib/`, `adapters/` |
| `oracle/` | workflow policy checker and evaluator utilities |
| `observer/` | ptrace syscall/signal observer with seccomp |
| `configs/` | `ci.json` (self-hosted paths), `local.json` |
| `pins/` | `campaign.json`, `TRUST.md` |
| `kit/` | read-only instruction bundle used by `readiness.yml` |
| `hova-t/` | frozen HOVA-T translator, runtime and controls |
| `tests/` | evaluator, evidence, workflow and observer controls |
| `.github/workflows/` | `qualify.yml` (real graph), `readiness.yml` (tooling only) |

## Owner steps (each needs real authority)

1. Create the repository under reviewer control and set its default branch.
   Create a protected authority ref; `qualify.yml` runs only through
   `workflow_dispatch` on that ref.
2. Copy this tree, including dotfiles, to the repository root:
   `rsync -a --exclude .git --exclude __pycache__ ./ REVIEWER:qualification/`
   Then record `git -C <repo> status --porcelain` and the copied file hashes.
3. Register both workflows on the default branch and prove it:
   `gh workflow list --all` and `gh api repos/<owner>/<repo>/actions/workflows`.
   Record repo, workflow ID, path, state, SHA and prerequisite run.
4. Configure self-hosted runners with the labels used by `qualify.yml`
   (`hova-preflight`, `hova-legacy`, `hova-r1`, `hova-r2`, `hova-rt`,
   `hova-compare`, `hova-recovery`, `hova-ddc`, `hova-reconcile`, `hova-attest`,
   `hova-review`) and the `hova-replay` / `hova-decision` environments.
   `hova-replay` approves before replay; `hova-decision` requires a different
   independent reviewer and forbids self-approval.
5. Prepare `/srv/hova-qualification` (or the approved equivalent) with
   `tools/`, `attest/`, `evidence/`, `exchange/`, `work/` and `out/`. The runner
   refuses UNKNOWN storage or approval inputs.
6. Pin every action to a reviewed full SHA in `pins/campaign.json` and approve
   it. `actions/attest@1e69f48acb82d1966a394da916b4c1698aa569d6` is the
   documented example; it stays REVIEW_REQUIRED until the reviewer approves it,
   and the `attest` job guard fails closed before it runs.
7. Pin the plan digests: `oracle.argv_plan_sha256` is read by the B1 gate;
   a value of UNKNOWN keeps B1 BLOCKED. The reviewer must re-pin
   `full07.jsonl` (and `dx.jsonl`) on the protected authority ref.
8. Materialize the B1 setup evidence: `legacy/setup.jsonl` with one row per
   `D0`..`D5`, each `{"id": "D0", "raw": {"path", "sha256", "size"}}` pointing
   inside the attempt store. Without it B1 is BLOCKED by design.
9. Validate before dispatch:
   `python3 -I oracle/check_workflow.py .` must print OK for both workflows.
   `actionlint` is not installed in the authoring environment; the reviewer's
   tooling must close that gap.

## Required proofs still missing

| Proof | Owner | Consequence |
|---|---|---|
| Repository, authority ref and workflow IDs | reviewer | QF-01 cannot be called deployed |
| Environment approvals and reviewer identity | reviewer | no official replay or decision |
| Runner and VM identities for R1/R2/RT | reviewer | B2-B5 stay open |
| Approved attestation and attestation predicate pins | reviewer | `attest` job stays BLOCKED |
| Locked `gh` CLI version and normalized verification policy | reviewer | no verified provenance |
| `review/reviewer-verification.json` from the pinned reviewer authority | reviewer | `review` job stays BLOCKED |
| `attest/normalized-verification.json` and `attest/bundle.json` | reviewer | `attest_verify` stays BLOCKED |

## Trust boundary of verification documents

The runner checks the *decoded claims* in `reviewer-verification.json` and
`normalized-verification.json` against pinned strings and the materialized
subject digest. It does not verify a signature itself. The cryptographic check
is `gh attestation verify` with the locked CLI, and normalizing its JSON into
the policy document is a reviewer-owned step. Whoever can write those files in
reviewer storage is inside the trust boundary; that is why the storage is
reviewer-controlled and why the pins must stay outside the maker's control.

