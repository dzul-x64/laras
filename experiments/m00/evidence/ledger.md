# M00 gate ledger G1-G7

Every row starts UNPROVEN and is updated only after a real execution. The
proof authority for this bounded route is Lean 4.37.1 (see
`env/manifest.md`); the executable host is Rust 1.100.1.

| Gate | Claim | Failure case | Tool | Source / theorem | Replay command | Evidence digest | Outcome | Limitation |
|---|---|---|---|---|---|---|---|---|
| G1 | Small-step source semantics has progress and determinism, and the canonical fixture reaches a terminal observation agreeing with the typed evaluator for both operations and all input pairs. | A stuck configuration, two different successors, or a terminal outcome different from the evaluator. | Lean 4.37.1 | `formal/lean/M00/Source.lean`: `progress`, `Step.deterministic`, `fixture_reaches_evaluator`, `evalExpr_fixture` | `cd formal/lean && lake build` | `b81c713677fd0c9a4d52ceccfaa8c871b850f71a5151341271747f733a89c8af` (`logs/lean-build.log`) | PROVEN (bounded AST) | Tiny AST; no parser, no general expression language. |
| G2 | Both operations lower to the x86-64 subset (8-bit add, unsigned carry, conditional branch, result, trap) and the machine's terminal outcome equals the contract for all input pairs; preconditions are satisfiable. | Wrong flag, wrong branch direction, wrong width, trap/value confusion, unsatisfiable entry. | Lean 4.37.1; ACL2 x86isa as independent model check | `formal/lean/M00/Simulation.lean`: `checked_simulation`, `wrapping_simulation`, `checked_observes`, `wrapping_observes`; `M00/Machine.lean`: `preconditions_satisfiable`, `Reg.writeAl_ah`, `Reg.writeEax_high`; `formal/x86isa/Witness.lisp` | `cd formal/lean && lake build`; `saved_acl2 < formal/x86isa/Witness.lisp` | `b81c713677fd0c9a4d52ceccfaa8c871b850f71a5151341271747f733a89c8af` (`logs/lean-build.log`), `de71853f222112d7160aa5d0755ac72f900159536c35d24bd1082585730b6ad3` (`logs/x86isa-witness.log`) | PROVEN (bounded instruction subset), cross-checked on x86isa for six cases | Hand-written six-instruction model; x86isa corroborates six representative cases, not all 65,536. No ELF, no OS, no memory operands. |
| G3 | One constrained virtual-to-physical assignment with interfering live intervals preserves the live value across a clobber boundary through register-view aliases; invalid mappings are rejected or violate the relation. | Overlapping assignment loses the live value; EAX write silently clobbers AH. | Lean 4.37.1 | `formal/lean/M00/Alloc.lean`: `valid_ah_al`, `invalid_ah_eax`, `invalid_ah_ah`, `valid_assignment_preserves`, `invalid_assignment_violates`, `eax_write_zeroes_high` | `cd formal/lean && lake build` | `b81c713677fd0c9a4d52ceccfaa8c871b850f71a5151341271747f733a89c8af` (`logs/lean-build.log`) | PROVEN (two live values) | One register file, one boundary; not a general allocator. |
| G4 | The emitted bytes decode at the stated offsets to the intended instructions, lengths, operands and branch targets; an independent disassembler and assembler agree. | Wrong opcode, wrong length, wrong immediate, wrong displacement. | Lean 4.37.1; objdump 2.44; NASM 2.16.03 | `formal/lean/M00/Encoding.lean`: `decodeProgram_encode`, `decodeStep_append`, `encode_length_ge` | `cd formal/lean && lake build`; `objdump -D -b binary -m i386:x86-64 -M intel checked.bin`; `nasm -f bin checked.asm` | `b81c713677fd0c9a4d52ceccfaa8c871b850f71a5151341271747f733a89c8af` (`logs/lean-build.log`), `be5fe117a5705978ab8d444f0489c86d22fd21c91a4150872f1403b7cccbe94f` (`logs/objdump.log`), `d5dc9e52b4d5c6204d55b3d50f4ae731eaa640eb07ff59c587825513a4eeafe8` (`logs/nasm-compare.log`) | PROVEN (supported forms) | Six instruction forms only; `int3` is a designated trap marker, not an OS signal contract. |
| G5 | Accepted bytes imply the proved intent and the contract outcome; unsupported forms, missing bytes and swapped/redirected artifacts are rejected. | Unsupported opcode, truncation, wrong program, wrong branch target. | Lean 4.37.1 | `formal/lean/M00/Validator.lean`: `validate_sound`, `validate_decode`, `validate_program`, `swap_checked_under_wrapping`, `swap_wrapping_under_checked`, `redirect_rejected`, `truncated_rejected`, `unsupported_rejected` | `cd formal/lean && lake build` | `b81c713677fd0c9a4d52ceccfaa8c871b850f71a5151341271747f733a89c8af` (`logs/lean-build.log`) | PROVEN (bounded artifact) | In-memory byte list, not a file or an ELF; loader/entry/OS obligations remain open (PO-08/PO-09/PO-10). |
| G6 | The actual runnable host output is fed into the sound checked validation path, binding the typed fixture independently of the emitter, and swapping the artifact invalidates acceptance. | Checker accepts swapped or mutated bytes; acceptance depends on an artifact hash instead of structure. | Lean 4.37.1 + Rust 1.100.1 | `formal/lean/M00/Check.lean`: `checkLine_eq_validate`, `checkLine_sound`; runnable `m00_check`; host `src/bin/m00_exhaustive.rs` | `cd host && cargo run --release -- ../replay-out/artifact.cases`; `.lake/build/bin/m00_check < artifact.cases` | `aeaa4c91de4aac94b5707b9b8eddc370804f501e92c322802499a59d2d8ae1af` (`logs/lean-checker.log`, 131072 accepted / 0 rejected), `d256b486a294c8c4aa81284c0f0ce753c75e646e2408f95365610687d13992d0` (`logs/host-exhaustive.log`) | PROVEN (bounded) + executed | Trust assumptions: Lean compiler/runtime executes the checked definition; line parser is a bounded unverified adapter; no native execution of untrusted machine code. |
| G7 | Independent exhaustive comparisons report the required counts with zero mismatches and all required negative classes are observed, without counting repeated paths as coverage. | Count mismatch, any oracle/candidate/machine mismatch, a control that fails to reject, missing or duplicate pair, a failure counted as correct rejection. | Rust 1.100.1 | `host/src/bin/m00_exhaustive.rs`, `host/src/lib.rs`; `cargo test` | `cd host && cargo run --release -- ../replay-out/artifact.cases`; `cargo test` | `d256b486a294c8c4aa81284c0f0ce753c75e646e2408f95365610687d13992d0` (`logs/host-exhaustive.log`), `f1a992cf82f98a055d36ec919d096850337dde994afb8b5dabc640f60e5bd2ac` (`logs/cargo-test.log`) | PASSED (all 23 controls, zero mismatches) | Concrete testing complements, never replaces, the proofs; the oracle and machine share the frozen contract by construction of the intent. |

## Counts (G7, one complete run)

| Coverage per complete run | Required | Observed |
|---|---:|---:|
| Unique pairs per operation | 65,536 | 65,536 |
| Checked successful values | 32,896 | 32,896 |
| Checked overflow traps | 32,640 | 32,640 |
| Wrapping successful values | 65,536 | 65,536 |
| Wrapping traps | 0 | 0 |
| Total input-operation cases | 131,072 | 131,072 |

Independent paths: widened-integer oracle (explicit range comparison and
remainder), candidate evaluator (`u8::checked_add` / `u8::wrapping_add`), and
byte-driven machine observation (emitted bytes -> decoder -> interpreter).
Shared components: all three start from the same typed fixture `(op, a, b)`;
the oracle does not call the evaluator and the machine does not call either.
Mismatches: 0 for oracle vs evaluator and 0 for oracle vs machine.

## Measured resources

| Item | Value | Unit / condition |
|---|---|---|
| Lean clean library build | 17,716 | ms, 4-core host, default lake profile |
| Lean checker executable build | 20,310 | ms |
| Checked validation of 131,072 artifact lines | 1,931 | ms |
| Rust exhaustive driver | 1,476 | ms, release profile |
| Rocq witness (`coqc`) | 10,342 | ms |
| Verus witness | 16,063 | ms |
| ACL2 witness | 1,350 | ms |
| Peak memory | unknown | no measuring tool installed; not estimated |

Variable timing: build and validation times depend on host load and caches.
Counts, artifact bytes and digests do not.

Capture window: 2026-12-18 to 2026-12-19 (UTC), taken from file
modification times. Exact wall-clock timestamps of individual runs are not
part of the deterministic artifacts; the raw logs in `evidence/logs/` are the
authority for what ran.

x86isa certification: resumed across several chunks and two environment
restarts; completed 2026-12-19 20:54 UTC (`top.cert`). An exact cumulative
elapsed time is unknown because the work was interrupted; it is not
estimated. The concrete x86isa witness ran in the same session and its ACL2
log records the checks (E13 in the audit report).
