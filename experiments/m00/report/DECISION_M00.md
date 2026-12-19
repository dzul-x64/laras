# M00 decision record - proof authority and machine model

**Verdict: PASS for the bounded M00 experiment only.** One complete checked
route (G1-G7) exists, the replay is clean and deterministic, the SES evidence
is scoped, and the comparative decision is recorded below with its limits.
This is not a certified product claim and does not start M01.

## Selected proof authority

**Lean 4.37.1** (core only, no mathlib, no SMT solver), provisioned through
elan at `/home/da578/.cache/m00/elan-home`, pinned in
`formal/lean/lean-toolchain`. Selection is based on a checked G1-G7 route,
not on availability alone.

## Machine model and supported forms

The selected machine model for this experiment is the in-tree model in
`formal/lean/M00/Machine.lean`: a byte-indexed 64-bit register file, a carry
flag, a program counter and an instruction list. Supported forms:

| Form | Bytes | Meaning |
|---|---|---|
| `mov al, imm8` | `B0 ib` | write low byte only |
| `mov bl, imm8` | `B3 ib` | write low byte only |
| `add al, bl` | `00 D8` | 8-bit add, AL result, CF = unsigned carry |
| `jb rel8` | `72 cb` | branch on CF |
| `ret` | `C3` | terminal value observation (AL) |
| `int3` | `CC` | designated bounded trap marker |

Register views are modeled by byte index, so AL/AH/EAX/RAX aliasing is
structural, not conventional. AVX2 is not required and no OS signal is
claimed for `int3`.

Independent corroboration: the same byte sequences were executed on the
certified ACL2 x86isa model for six cases, including both terminal paths
(`:OK` for AL, CF and RIP in all six; `evidence/logs/x86isa-witness.log`).

## Implementation language and correspondence path

Implementation language: **Rust 1.100.1**, `no_std` core with zero external
packages.

Correspondence path:

1. An untrusted Rust emitter produces the actual bytes for every pair.
2. The bytes are decoded by the proved narrow decoder.
3. The proved validator (`validate_sound`) accepts only bytes whose decoded
   instruction list equals the intent derived from the typed fixture
   `(op, a, b)` and whose control transfer is consistent.
4. The compiled Lean checker consumes the real artifact file and applies the
   same validator (`checkLine_sound`).
5. The Rust driver independently compares the widened oracle against the
   source evaluator and the byte-driven machine observation.

No hash is used for acceptance: a digest only identifies the artifact. The
emitter is not trusted; swapping or mutating its output is rejected.

## Exact TCB and assumptions

Trusted:

- the Lean kernel (proof checking) and the Lean compiler/runtime that
  executes `m00_check`;
- the bounded line parser (`parseLine`) and file/stdin I/O in the checker;
- the Rust SHA-256 implementation, used only for evidence identity, not for
  acceptance;
- the hand-written machine model and its six instruction semantics, read as
  a faithful description of that subset;
- the arithmetic of the host CPU executing the tools.

Assumptions:

- A1: the supplied specification/blueprint semantics are the intended
  contract for this slice.
- A2: the pinned tool implementations behave as documented.
- A3: real hardware and the OS are outside M00.

Explicitly not assumed: that tests replace proofs; that a passing checker
validates ELF; that x86isa or any external model is correct without
checking; that the Rust emitter is correct.

## Candidate evidence detail

| Field | ACL2 + x86isa | Rocq 9.0.0 | Verus 0.2026.12.13 | Lean 4.37.1 |
|---|---|---|---|---|
| Theorem scope | u8 arithmetic witness; x86isa concrete model execution (6 cases) | u8 checked/wrapping arithmetic witness | u8 checked/wrapping arithmetic witness | Full bounded G1-G7 route for the frozen contract |
| Proof-check result | `:M00-ACL2-WITNESS-OK`, zero errors; x86isa certified and 6/6 concrete observations matched | `Witness.vo` checked; 5 theorems closed under the global context | `2 verified, 0 errors` | All theorems check; no placeholders |
| TCB | ACL2 kernel + SBCL + x86isa books | Rocq kernel + stdlib | Verus + bundled z3 + Rust 1.100.1 | Lean kernel + compiler/runtime, hand-written machine model, line parser |
| Axioms | no user-defined axioms; ACL2 defthm rules only | none (Print Assumptions: closed) | SMT solver trusted; not inspected | `propext`, `Classical.choice`, `Quot.sound` only |
| Unresolved gaps | No G1-G7 route in ACL2; no Rust correspondence | no x86 model; no Rust correspondence | no x86 model; solver trust | Memory operands, ELF, loader, OS, hardware fidelity, general allocator |
| Model compatibility | x86-64 ACL2 model (independently certifies the byte behavior); not Rust | none in-tree | none in-tree | Custom six-form subset, cross-checked against x86isa; Rust path through proved validator |
| Licence | BSD-3-Clause | LGPL-2.1 | MIT | Apache-2.0 |
| Installation reproducibility | Source build from tag 8.7 with SBCL; books build unpinned by time | Void package 9.0.0 | Upstream release archive | elan binary release + pinned toolchain file |
| Effort | Two attempts; several hours of build | Minutes | Minutes | The main development of this run |
| Elapsed time | Witness 1,350 ms; x86isa unknown | 10,342 ms | 16,063 ms | Clean build 17,716 + 20,310 ms; checker 956-1,931 ms |
| Peak memory | unknown | unknown | unknown | unknown (no measuring tool) |
| Host requirements | 4-core x86-64, SBCL; x86isa needs substantial RAM | x86-64 Linux | x86-64 Linux | 4-core x86-64, ~2 GiB usable |
| Raw logs | `evidence/logs/acl2-witness.log`; x86isa log lost with `/tmp` | `evidence/logs/rocq-witness.log` | `evidence/logs/verus-witness.log` | `evidence/logs/lean-*.log` |

## Alternatives considered

| Candidate | Evidence obtained | Reason rejected or deferred |
|---|---|---|
| ACL2 + x86isa | ACL2 8.7 built from tag `8.7`; arithmetic witness checked (`:M00-ACL2-WITNESS-OK`). The x86isa books are certified in this environment after resuming from a persistent cache across two restarts (`machine/x86.cert`, `tools/execution/top.cert`, 2026-12-19 20:54 UTC). The actual checked-program bytes were then executed on the model: 6/6 cases matched AL/CF/RIP, including both terminal paths (`evidence/logs/x86isa-witness.log`). | NOT SELECTED as the single authority, though qualified as a machine-model reference. Reasons: the seven-gate route was not built in ACL2 in this experiment, the TCB is very large (ACL2 + Lisp + books), and there is no proved Rust correspondence path. The model independently corroborates the hand-written Lean machine model for the six supported forms. |
| Rocq 9.0.0 | Arithmetic witness checked (`formal/rocq/Witness.v`, 10.3 s). | DEFERRED. No x86 model in this environment and no Rust correspondence; extraction targets are not Rust by default. |
| Verus 0.2026.12.13 | Arithmetic witness checked (`2 verified, 0 errors`, 16.1 s). | DEFERRED. No x86 machine model; the SMT solver is an additional trust assumption. It is the natural complement for Rust-side proofs, not a machine-model authority. |
| Sail | Not installed. The old Sail x86 model is a 32-bit user-mode fragment that was never ported to revised Sail; the 2026 sail-x86 specification is comprehensive but not provisioned. | DEFERRED. No executable evidence in this environment; a documentary screen is not a proof. |

No candidate was selected on availability alone: Lean is the only one with a
complete checked G1-G7 route in this experiment, and its limits are stated.

## Open obligations before a linked ELF

- PO-08: a formal ELF object description, section/symbol/relocation intent.
- PO-09: a verified linker validator over the actual linked bytes, with a
  loading model (segments, permissions, entry) and explicit external
  contracts.
- PO-10: source-to-actual-artifact composition, binding the certified
  feature set.
- The Linux entry, stack and syscall/exit contract, and raw vs normal entry.
- A general register allocator and frame lowering, including calls and
  spills.
- Formal hardware fidelity for the ISA model, or an explicit statement that
  the model is the authority.
- A general parser, grammar and language static checker (PO-01/02).
- Independent review of this report.

## Reopening triggers

A changed input digest, a changed instruction form or contract, a certified
x86isa model becoming available, a counterexample in any count, a changed
oracle/evaluator, or a new environment in which the pinned tools differ.
