# M00 - proof-tool and machine-model qualification

Bounded experiment for the Human-Oriented Verified Assembly project. It
freezes one tiny observable contract (two typed `u8` inputs, checked and
wrapping addition), implements seven gates G1-G7, compares candidate proof
authorities, and records one decision. It does not start M01.

## Scope

- Contract: `checked(a,b)` returns the exact sum when it is below 256 and
  `Trap(Overflow)` otherwise; `wrapping(a,b)` returns the sum modulo 256.
- The outcome tag is observed before the payload; `Value(0)` differs from a
  trap.
- Supported machine subset: `mov al, imm8`; `mov bl, imm8`; `add al, bl`;
  `jb rel8`; `ret`; `int3` as the designated bounded trap marker. No AVX2,
  no OS signal delivery, no ELF claim.
- Excluded: general lexer/parser, optimiser, allocator, object writer,
  linker, CLI suite, language renaming, M01-M13.

## Layout (exact paths)

```text
experiments/m00/
  README.md                     this file
  replay.sh                     one documented replay command
  env/manifest.md               pinned environment and input digests
  formal/lean/                  Lean 4 proof authority for the bounded route
    lean-toolchain              leanprover/lean4:v4.37.1
    lakefile.toml               no external packages
    M00/Basic.lean              frozen contract and widened-sum lemmas
    M00/Source.lean             G1 small-step semantics + evaluator
    M00/Machine.lean            G2 x86-64 subset model, byte-level register views
    M00/Simulation.lean         G2 lowering + simulation theorems
    M00/Alloc.lean              G3 constrained assignment and view aliases
    M00/Encoding.lean           G4 encoder/decoder + decode-after-encode
    M00/Validator.lean          G5 artifact validator + soundness
    M00/Check.lean              G6 byte-ingestion path
    Check.lean                  runnable checker executable
  formal/rocq/Witness.v         comparative Rocq witness
  formal/acl2/Witness.lisp      comparative ACL2 witness
  formal/x86isa/Witness.lisp    x86isa model execution of the actual bytes
  formal/verus/witness.rs       comparative Verus witness
  host/                         Rust host prototype (no dependencies)
    src/lib.rs                  no_std core: oracle, evaluator, emitter, decoder,
                                machine, validator, assignment model, SHA-256
    src/bin/m00_exhaustive.rs   G6/G7 exhaustive driver and negative controls
  evidence/                     ledger, logs, digests
  report/AUDIT_M00.md           scoped SES audit report
  report/DECISION_M00.md        decision record and verdict
```

## Replay

`.lake/` and `host/target/` are disposable build outputs and are not part of the
source identity.

```sh
./replay.sh
```

It writes into `replay-out/` (removed first), rebuilds the Lean proofs and
checker, rebuilds and runs the Rust driver, feeds the actual 131,072-line
artifact through the checked validator, runs the Rocq witness when `coqc` is
available, and verifies the recorded evidence digests. It exits nonzero on a
missing artifact, a failed gate, a digest mismatch or a control failure.

Alternative witnesses are replayed separately (they need tools installed
outside the repository):

```sh
coqc formal/rocq/Witness.v
/path/to/verus formal/verus/witness.rs
/path/to/saved_acl2 < formal/acl2/Witness.lisp
```

## Status

See `report/DECISION_M00.md` for the M00 verdict. Everything here is a
bounded experimental qualification, not a certified product claim and not a
proof about ELF, the linker, the loader, the OS or real hardware.
