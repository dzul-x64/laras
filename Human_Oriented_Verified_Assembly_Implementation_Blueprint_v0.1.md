# Human-Oriented Verified Assembly — Implementation Blueprint

**Version:** 0.1.0-draft  
**Companion:** Human_Oriented_Verified_Assembly_Specification_v0.1.md  
**Status:** implementation plan, not implementation or proof evidence

## 1. Mandate and stop conditions

Build a statically typed human-oriented low-level language targeting x86-64, with canonical syntax and explicit physical-control escape routes. Integrity is the overriding priority. Implement incremental end-to-end formal verification and a hybrid verified backend. Do not build the whole language and then attempt to prove it retrospectively.

All implementation changes must maintain the approved IDDE direction. Architectural decisions not yet ratified in Domain 08 are working assumptions: Rust host/compiler, dual IR, linear scan baseline, Linux x86-64/ELF first, no mandatory language runtime, verified optimization, essential tooling. The proof stack is unselected. The exact language name, grammar, manifest format, public API, ISA subset and proof integration are still subject to qualification.

Stop with an explicit finding if a proof obligation fails, a target assumption cannot be justified, an external tool cannot be brought within the declared certificate scope, or a requirement conflicts with the authoritative semantics. Do not replace proof by passing tests, skip checking through an unsafe escape, mark incomplete work as certified, or weaken a theorem to conceal a defect.

## 2. Architectural decomposition

The following is a functional architecture, not a mandate to split every box into a crate before there is useful code. Prefer small cohesive modules; extract crates only when boundary and independent testing justify them.

```text
Source + locked manifest + target profile
    -> lexer / indentation normalizer / parser
    -> AST / symbol and type/effect analysis
    -> typed, target-independent Semantic IR
    -> local verification and approved optimization
    -> target-aware Machine IR (virtual registers, effects, control flow)
    -> constrained allocation + stack layout + ABI lowering
    -> allocated Machine IR / instruction-form selection
    -> verified x86 encoder + verified ELF object writer
    -> external linker (pinned and not assumed trustworthy)
    -> formally justified executable validator
    -> proof/evidence manifest + output artifact
```

Cross-cutting components:
- Single canonical formal semantics and proof definitions; no divergent human/documentation and checker models.
- Target database: feature predicates; encoding legality; CPU register/view aliases; implicit operands and clobbers; preconditions; memory and flag effects.
- Source/IR/machine traceability, structured diagnostics and lowering reports.
- Independent reference evaluator/diagnostic oracle for spec validation, linked artifact and hardware differential tests.
- Explicit certified/experimental profile enforcement at every relevant phase.

There is no mandatory language VM, GC, allocator, exception unwinder, or startup runtime. A normal executable may select a startup component with a defined ABI. Raw entry mode omits that component subject to target contract. The host compiler's own allocator/runtime does not imply a runtime in generated programs.

### 2.1 Proposed repository layout

```text
/
  docs/                 # normative specification and decision ledger
  formal/               # sole proof authority and target/reference relation
    source/
    semantic_ir/
    machine_ir/
    isa/
    compiler/
    validation/
  compiler/
    frontend/
    semantic/
    ir/
    backend/
    diagnostics/
  tooling/
    formatter/
    artifact/
  tests/
    conformance/
    differential/
    negative/
    fixtures/
  examples/
  tools/                # reproduce builds, proof checks, and test reports
```

Suggested Rust implementation may use an integrated crate initially. Avoid a plugin architecture, microservices, full package manager, general-purpose assembler, and all-target backend framework until needed. Use a locked toolchain, deterministic build scripts, clear dependency trust boundaries, small interfaces and auditable modules.

## 2.2 Dependency and allocation policy

Apply [SES LSS-09](https://github.com/dzul-x64/software-engineering-standard/blob/241a33ba767c1869da1c7579b3721fe433510763/software-selection-standard/specification/LSS.md#lss-09--minimum-dependencies-and-data-representation) throughout M00–M13+. Target zero unnecessary standard-library use and zero external dependencies wherever feasible. Preserve proof coverage, correctness and maintainability first.

| Component | Initial budget | Permitted expansion |
|---|---|---|
| Pure type rules, instruction descriptors, encoding helpers | Rust core only, zero external packages | Use caller buffers and checked lengths. Document any requirement that exceeds this profile. |
| Parser, IR, allocator, object processing | Borrowed input, bounded scratch where justified | Allow alloc for input-dependent graphs, tables and owned buffers. Avoid fixed limits derived from sample programs. |
| CLI and host adapters | Isolate std | Use only necessary file, process and diagnostic services. Keep host types out of pure interfaces. |
| Tests, linker and proof tools | Track separately | Pin necessary tools and review trust assumptions. Keep them out of generated runtime dependencies. |

Use no_std for eligible Rust library targets. A no_std build may still use alloc. Check both heap use and third-party packages independently. Do not rewrite proven primitives using unsafe code or sacrifice formal validation to meet a numerical budget.

### Representation decisions

- Borrow a slice when a pass only reads existing data. A literal with exactly three owned values can use `let x = [1, 2, 3];` in Rust. In the source language `x := [1, 2, 3]` retains fixed length.
- For a binary IR node use two fields or a fixed pair. For variable call operands consider a range into an existing operand pool before adding a container per node. Check range lifetime and bounds.
- For a usually short growable list compare Vec with SmallVec on representative inputs. SmallVec is an external dependency. Cover lengths zero, N, N+1 and the long tail. Record inline bytes per live node, allocation count, spill frequency, peak memory and pass time. Adopt only with justified capacity and net benefit. Neither container alone enforces a no-heap contract.
- For unknown or large growth, use Vec when it fits the resource budget. Check input-derived capacities and propagate allocation failure where the contract requires it. Do not silently truncate data.

### Acceptance evidence

At M00 record the minimal profile per component. For every relevant change compare enabled features and direct/transitive dependencies with the previous lockfile. Review each addition by purpose, alternatives, impact and proof obligations. Inspect build dependencies and procedural macros separately. For Rust run `cargo tree --locked -e normal,build,features` for the declared target and features, inspect development dependencies separately and compile eligible libraries with default features disabled on their supported targets. Inspect actual linked artifacts for runtime additions. Record justified exceptions and repeat measurements on material representation changes. Keep simple fixed-size decisions lightweight.

## 3. P0 — Proof-tool and machine-model qualification (mandatory)

Formal verification is the architectural constraint, so select the tools by a demonstrated proof slice, not by language preference alone.

### 3.1 Candidate proof stacks

| Candidate | Relevant strength | Material uncertainty / qualification risk |
|---|---|---|
| ACL2 + x86isa | Formal/executable x86 model already exists in same proof ecosystem; suitable machine-code reasoning starting point | Rust implementation correspondence, compiler semantic proof ergonomics, exact required ISA/ABI/ELF coverage |
| Rocq | General interactive proofs and program extraction; CompCert is relevant compiler proof precedent | Extraction targets are not Rust by default; concrete x86 instruction encoding/object/link validation need qualification |
| Verus | Rust-based verification and SMT proof automation, can specify and verify supported Rust code | Supported subset and solver trust/limitations; qualified x86 model and cross-model/theorem interoperability |
| Lean 4 | General theorem prover with executable definitions and extensible proof automation | Existing compatible x86 target coverage, implementation correspondence and artifact verification path need qualification |

Existing ISA candidates: ACL2 x86isa and Sail x86 (user-mode fragment); qualify supported instructions, modes, operand widths, flags, exceptions, encodings and relevant memory model. Use Intel/AMD manuals as authoritative references; model validation against hardware is evidence, not proof that hardware conforms. A second formal ecosystem can provide evidence, but cannot be silently treated as interchangeable: prove/validate the model relationship explicitly and include its provenance.

**Recommendation:** evaluate the ACL2/x86isa path first because it removes a major target-model integration uncertainty, then compare against a Rust-oriented Verus path and a proof-assistant path such as Rocq or Lean as necessary. Preserve a single authoritative semantic model for the production proof chain. This ordering is proposed, not a qualification outcome or a final tool selection.

Do not claim any candidate proves generated ELF executables or Rust compiler correctness out of the box.

### 3.2 Minimum comparative experiment

Define one tiny source fragment with exactly specified semantics:
- inputs a:u8 and b:u8;
- checked addition returns exact sum or an overflow trap;
- wrapping addition returns (a+b) mod 256;
- one conditional path and a basic result/return contract.

Prove and check the following using the actual candidate tool:
1. Source small-step semantics and a typed evaluator agree.
2. Two source operations lower to machine operations with explicit width, flags and trap control; machine simulation is proved (including all u8 pairs, not merely test inputs).
3. A constrained virtual register assignment preserves the state relation through a clobber boundary or interfering live range.
4. At least one real emitted x86 instruction sequence has a formally justified decode/encode relation.
5. Prove or validate the result at a bounded machine-byte artifact boundary; identify the additional obligations to reach linked ELF and the execution entry.
6. Prove one genuine implementation-correctness or checked-artifact-validation relation between the executable host implementation and the formal definitions, not just a theorem about a toy abstract function.
7. Run independent differential tests for the same fragment. Enumerate all u8 input pairs for arithmetic (65,536), test trap path and include malformed encodings/unsupported features as negative cases.

Record per candidate: pinned version and license, setup reproducibility, actual proof checker result, theorem statement and assumptions, unproved axioms/holes, required trusted code, artifact interface, proof development effort, hardware/tool requirements, runtime/build resource measurements, failures and compatibility. Do not fill unavailable metrics with estimates disguised as measurements.

The winner must satisfy the required assurance path first. If multiple qualify, prefer the smallest manageable trusted computing base, best ISA and implementation correspondence, stable language/tool support, deterministic builds, and measured engineering effort. If no stack qualifies, retain the vertical slice as experimental and report the blocker. Do not commit to an implementation route requiring a formally unjustified interoperability bridge.

### 3.3 Actual current status

No prototype proof has been executed in this planning turn. The current scratch environment's command lookup found GNU as and ld, but not rustc, Lean, Rocq/coqc, Verus, ACL2 or Sail on PATH. Tool presence is not qualification; absence on PATH is not evidence the tools are generally unavailable. Running P0 requires provisioned toolchains and actual proof execution. Rust remains a working implementation assumption; if P0 favors a verified extracted component, revisit the implementation language boundary explicitly rather than mislabeling unverified Rust as proved.

## 4. IR contracts

### 4.1 Semantic IR

A small typed control-flow graph, with explicit ownership of data identities and evaluation order. Use SSA or an independently checked equivalent representation for temporary immutable values; mutable source bindings can lower through explicit versioned state/phi nodes. The exact SSA implementation is a design proposal, not an IDDE ratification.

Suggested node categories:
- constant, typed binding/value, phi/block parameter;
- exact conversion, checked conversion, checked arithmetic, wrapping arithmetic, comparison, bit operations;
- load/store with access, effect and provenance contracts;
- explicit trap and conditional transfer;
- internal/external call with signature and effects;
- source-origin mapping and certification metadata.

An operation with failure must represent its possible trap/control edges. Ordinary evaluation order, allocation/effects, and observable operations must not be hidden in generic expression trees after lowering.

The verifier checks well-typedness, CFG consistency, definition/use dominance, valid effect summaries, initialization, scope, and phase-specific invariants. A successful verifier alone is not a semantic preservation theorem unless its soundness has been established.

### 4.2 Machine IR

Target-specific instruction forms, typed virtual registers, fixed-register operands, flag input/output, live ranges, memory operands, feature predicates, branch targets, ABI and stack contracts. Include alias constraints for register views (e.g. RAX/EAX/AX/AL), implicit clobbers and exact-operation contracts. Physical register assignment is a distinct phase.

Instruction selection must prove each emitted sequence refines the semantic operation with valid preconditions. Example (illustrative, not verified code): u8 checked add may use an 8-bit ADD that updates carry plus a conditional transfer to the overflow trap; wrapping add does not require the checked failure branch. Verify the actual encoding and any implicit state changes, not just the mnemonic.

An exact instruction requested by programmer is tagged so the optimizer/allocator preserves the required form, operand constraints and observable effects, or rejects the request if impossible.

## 5. Register allocation and frame lowering

Begin with deterministic linear scan on suitable live intervals, because it is a narrow, understandable baseline. This does not imply it handles all cases without extensions, is optimal, or has already been proved. Machine constraints take priority over heuristic allocation quality.

Allocation invariants:
- No overlapping live incompatible values in the same physical register or overlapping register view.
- Assigned register class, width, ISA encoding, reserved state and fixed operand restrictions are satisfied.
- A write including an implicit clobber or 32-bit zero-extension cannot destroy a still-needed live value.
- Spill slots have sufficient alignment and lifetime; spill/reload correctness follows a storage/value correspondence.
- Pre/post-call values obey declared clobber/preservation and parameter/return ABI contracts.
- Stack frame and outgoing argument area obey alignment, lifetime, nonoverlap, initialization and raw-mode contracts.
- No-spill region contains zero allocator-generated spill operations, with compilation failure if the chosen allocator cannot satisfy that contract. This does not certify that finding a no-spill allocation was mathematically impossible.
- Explicit placement and raw constraints may fail but never get silently ignored.

Use an independent allocation certificate/checker (prefer formally justified local validation plus proof of inserted spill/reload operations) even if the allocator itself is also verified. Report live allocation, inserted moves/spills, register conflicts, stack bytes and the actual failure reason. Only introduce graph coloring or adaptive algorithms if verified input/output contracts remain intact and measurements justify complexity.

## 6. Hybrid backend and artifact verification

### 6.1 Encoder and object writer

The certified backend must own and verify its instruction encoder and object-file generation for the supported target subset. Start with only instruction forms actually selected by the first certified compiler. Encoder proof should establish valid form/operands and the relation to a qualified decoder/ISA model; a byte-roundtrip test alone is insufficient. Cover operand width, REX constraints, ModRM/SIB, immediates/displacements, branch encoding, and relocations only when supported. Unsupported cases must reject.

Object writer requires a formal description of emitted ELF sections, symbol/relocation tables, alignment, permissions and relevant loader contract. The initial object format must be narrow and explicitly constrained. The first certificate should not claim generic ELF correctness.

GNU as may be used as an independent comparison oracle during development (not the trusted production encoder). Comparison is not proof: different valid byte encodings can be semantically equivalent; exact instruction contracts must distinguish when byte equality is required.

### 6.2 External linker and validator

The external linker is pinned for reproducibility but its binary output is not automatically trusted. The certified path consumes the **actual linked bytes** with a verified validator and an intended artifact description.

Initial acceptance scope should minimize allowed linker behavior: one target, restricted section/segment layouts, known relocation types, no unsupported code insertion, no dynamic/interposable symbols unless explicitly modeled, statically constrained dependency contracts. The validator must prove its accepted artifact corresponds to the intended layout/relocation, executable bytes, entry/control-flow targets and memory permission assumptions. Reject unsupported relocations, linker thunks or relaxation transformations until equivalence is formally established.

A sound validator theorem has the form:

```text
validate(intent, actual_binary, target, evidence) = accept
    -> artifact_semantics(actual_binary, target) refines intent
```

Validation must account for possible execution of linked code, not merely compare an object checksum. Validate entry and executable segments, allowed relocation patching, and target byte decoding; enforce or prove required external contracts and loader assumptions. A hash binds the validation to exact bytes and configuration but does not prove correctness.

At early milestones, external tools may build experimental artifacts while validation is incomplete; never advertise those as certified. If a verified validator cannot cover a required linker behavior economically, narrow scope or evaluate a verified linker/writer. Do not silently trust the linker as part of an unconditional claim.

## 7. Proof obligations and evidence chain

Use one versioned source semantics. Every verified transformation has a theorem or sound validator relating input and output representations.

| Obligation | Evidence expected |
|---|---|
| PO-01 lex/parse | Formal grammar and lexer relationship, parser soundness; completeness for supported grammar; formatter round-trip and idempotence property |
| PO-02 static analysis | Typed/effect derivations, initialization and scope soundness, valid accepted-state invariants |
| PO-03 source→IR | Small-step simulation/refinement under well-typedness and explicit assumptions |
| PO-04 IR transforms | Per-pass semantics preservation incl. traps and ordered observable effects |
| PO-05 ISA lowering | Proof for each supported instruction sequence and applicable feature/operand preconditions |
| PO-06 allocation/frame | Allocator correctness or checked certificate plus proof of spills, aliasing, calls and stack layout |
| PO-07 encoding | Machine instruction↔emitted bytes model correspondence for supported forms |
| PO-08 object | Correct sections, symbol mappings, permissions/alignment and relocation intents |
| PO-09 link validation | Verified acceptance theorem over exact executable bytes and required loading model |
| PO-10 composition | Source→actual artifact theorem with all assumptions and certified feature coverage |
| PO-11 interface/contracts | Separate compilation interface and module linking, external/unsafe precondition soundness |
| PO-12 extension-specific | Pointer/lifetime/alias proofs, floating-point, SIMD, atomic, privileged semantics, any added ISA feature |

Proofs must be machine checked by the pinned authority; no admitted/unchecked placeholder, arbitrary axiom, proof bypass or unlisted trusted shim in certified claims. If legitimate assumptions remain, disclose precisely what is assumed and how it conditions the theorem. Track trusted computing base, tool/version, checker configuration, model version and proof source hash. Validate spec via independent implementation and real-target tests; these are supplemental checks rather than replacements for PO obligations.

A proof over a compiler's mathematical model does not establish the faithful execution of its unverified host implementation. Establish implementation correspondence, use verified extraction within its assumptions, or verify a sound validator over the actual emitted artifact. A certified build must be tied to current compiler/proof/model inputs, not a stale proof for an older implementation.

## 8. Implementation milestones and acceptance gates

The scope is a sequence of vertical slices. Each certified increment is end-to-end for its precise feature subset; there is no requirement to formalize the entire unimplemented language before an initial research artifact, and no release may claim broader assurance than its evidence.

| Milestone | Deliverable | Gate |
|---|---|---|
| M00 | P0 comparative proof slice, tool/ISA/host decision record, pinned build | Proof actually checked; model/TCB documented; no invented metrics; blocker if no viable route |
| M01 | Ratified core grammar, lexer, parser, AST, formatter for minimal subset | Grammar ambiguity audit; parser/formatter obligations PO-01 for certified subset; exact positive/negative witnesses |
| M02 | Source semantics + evaluator + static checker for integer/bool declarations, control and checked/wrapping operations | PO-02 and evaluator relation; exhaustive small-width arithmetic and negative definite-initialization/ambiguity tests |
| M03 | Typed Semantic IR and baseline lowering, no optimizer needed | PO-03 for same subset; compare source and IR evaluator including traps/evaluation order |
| M04 | Machine IR + qualified tiny x86 user-mode subset | PO-05; feature gating and exact-width/flag semantics; machine model correspondence |
| M05 | Deterministic allocator, simple frame, register effect constraints | PO-06 incl. overlapping register views, register pressure, no-spill fail, clobber cases |
| M06 | Verified encoder and restricted ELF object writer | PO-07/08; decode/encode and relocation intent contracts; independent assembler/disassembler comparison |
| M07 | Restricted executable linker validator, raw/normal entry contract for first resource profile | PO-09; positive and tampered/unsupported-result negative tests; loader/OS assumptions explicit |
| M08 | First **certified vertical slice**: accepted small integer/branch/loop program → executable | PO-10 composed and machine-checked; artifact certificate binds actual bytes; runnable conformance; zero hidden unsupported features |
| M09 | Functions, ABI, module identity/interfaces, separate compilation; restricted foreign contracts | PO-11; ABI integration harness, cross-module symbol/visibility and signature validation, call/clobber preservation |
| M10 | Static/local memory, fixed arrays/structs, checked indexing, provenance, explicit heap-library contracts | PO-12 for memory; lifetimes, alignment, byte layout, mutability and alias obligations; adversarial memory tests |
| M11 | Raw address, unsafe and exact instruction interfaces; validated effects; OS/privileged contract profiles | Explicit preconditions/effects and target checks; no unconditional safety claim for broken contracts |
| M12 | Verified optimization profile and essential developer tooling | PO-04 for each pass; exact-form/no-spill preservation; formatter/check/emit/report/debug mapping validation |
| M13+ | Qualified FP, SIMD, extra instructions, atomics/concurrency, further ABI/OS/object formats | Separate model extension and compositional proof; target support matrix updated; no automatic certification |

The first slice may expose inputs through a verified callable function and/or a restricted target entry wrapper; for an executable invoking the Linux exit service, its OS contract must be listed. Do not treat a bare arithmetic theorem, assembler output, or runnable example alone as completion of M08.

Sequence dependencies matter: M00 can reject the initial Rust route; M04 defines ISA limits before certifying register lowering or encoding; M07 is required for artifact-level certification; M10 memory rules must exist before certifying arbitrary pointer dereference; M13 atomics and floating-point require qualified additional semantics. Continue research in experimental profiles without confusing progress with certified scope.

## 9. Verification test matrix

Required test families complement proof checking and independently challenge the model. Generate deterministic reproducible seeds, record failing inputs, and minimize counterexamples.

| Family | Mandatory representative cases |
|---|---|
| Lexer/grammar | indentation/dedent errors; comments; labels vs uninitialized declarations; declaration vs assignment; rejected alternate syntax; malformed literals; formatter round-trip |
| Types | default i64, contextual u8; exact implicit widening; ambiguous i64/u64 common type; invalid narrowing; immutable reassign; read-before-init and branch join |
| Integer arithmetic | All u8 pairs for each supported binary operation where feasible; signed/unsigned extrema; -7/2; divisor zero; signed min/-1; shift counts -1, 0, width-1, width; checked vs wrap |
| Effects/control | short circuit preventing trap; observable evaluation order; break/continue; jump over initialization rejected; unreachable branch |
| Allocation | Two interfering live values; register alias views; 32-bit write zero-extension; implicit register/clobber conflicts; call preservation; spill/reload; no-spill refusal |
| Encoding/features | Known byte fixtures, equivalent assembler/disassembler results, invalid register/width/feature modes, incompatible high-byte encoding, AVX vs AVX2 target restrictions |
| Object/link | exact relocation offsets, addends and width; malformed headers; invalid segment rights; wrong entry, overlapping/unsupported relocation, altered bytes, unknown injected code |
| Functions/ABI | typed arguments and return, aggregates in supported profile, stack alignment, public signature and module import, declaration mismatch, clobber contract |
| Memory (when certified) | OOB/unaligned/invalid/uninitialized access; expired stack lifetime; alias conflict; mutable/static rights; raw invalid contract; byte order and layout |
| Proof policy | deliberately corrupted proof/evidence, missing/incomplete obligation, stale source or binary hash, experimental instruction, conditional external assumption, forged certified marker |

Gate negative tests must ensure refusal, not merely emit warnings. Proof checking must fail if a required theorem is absent, mismatched to the artifact/model or replaced by an unapproved assumption.

## 10. Toolchain surface (candidate)

A single compiler driver should expose consistent commands; exact CLI spelling is provisional and may be ratified during M00/M01.

```text
<tool> check <project> --profile <profile>
<tool> build <project> --target <profile> --certification certified
<tool> fmt <path> [--check]
<tool> emit <project> --kind semantic-ir|machine-ir|assembly|allocation-report
<tool> validate <executable> <certificate-input>
<tool> explain <diagnostic-id>
```

Requirements:
- Machine-readable structured output and human-friendly diagnostic mode. Stable diagnostic IDs and source spans.
- Formatter is idempotent and follows one grammar, preserving AST and relevant comments.
- Inspectable selected instructions and per-binding location, inserted spills, checked operations and ABI moves. Do not promise instruction-count or timing equivalence for semantic operations; exact hardware operations have explicit constraints.
- Certified profile cannot be selected if proof evidence, model coverage or artifact validation is missing. Experimental outputs carry distinct manifest/artifact marking; no silent fallback.
- Deterministic lock, target selection, manifest resolution and cache keys including toolchain/model/proof/profile/source/interface/dependency hashes.
- Separate compilation verification uses interface signatures and proof contracts, never solely a version string.
- Artifact evidence includes actual executable hash, target/ABI/features, source and interface identities, formal semantics/model revision, proof result reference, validator result, TCB and external assumptions. A certificate is only meaningful in combination with a verified checker and an actual theorem.

The manifest format, command name, default optimizer levels and source extension need not block P0; use a reversible experimental harness and decide after qualification.

## 11. Release policy and definition of done

No task is DONE solely because code compiles or tests pass. A feature is certified only when:
1. Normative semantics and supported syntax are unambiguous and stable for the declared profile.
2. Matching end-to-end proof obligations are checked and compose with previous stages.
3. Host/implementation correspondence or checking soundness is established for actual artifact.
4. External assumptions, target restrictions, and any conditional guarantees are explicit.
5. Independent conformance and adversarial tests pass; actual proof/test outputs are reproducible.
6. Diagnostics show failures and resource/placement constraints without silent semantic substitution.
7. Documentation states exactly what is supported, unsupported, experimental, certified or conditionally certified.

When a gap is detected, fix the earliest authoritative definition or implementation discrepancy, rerun dependent proofs and tests, and record evidence. Do not generate repeated superficial audit loops: maintain a coverage ledger from IDDE requirement -> semantic rule -> proof obligation -> implementation -> test -> artifact. Avoid claiming completeness from percentage of tests or number of proved lemmas.

Quality metrics: verified supported feature set and proof coverage by obligation (with explicit denominators), negative acceptance/refusal results, codegen correctness, measured code size/runtime/compile time/resource use on declared workloads, and developer usability of error/lowering reports. Performance measurements must identify hardware, feature profile, build mode, input and whether checks are enabled; no promised zero overhead for checked behavior. Consider the user's AVX-without-AVX2 machine when qualifying initial practical target profiles, but do not implicitly restrict the language to that CPU.

## 12. References

These are qualification starting points, not dependency commitments:

- ACL2 x86isa formal/executable machine model: https://acl2.org/doc/index-seo.php?path=5529%2F64283%2F8340%2F1943&xkey=X86ISA____INTRODUCTION
- Sail model ecosystem (x86 fragment coverage): https://github.com/rems-project/sail
- Rocq theorem prover and extraction: https://rocq-prover.org/
- Lean 4 design and executable language: https://lean-lang.org/papers/lean4.pdf
- Verus Rust verification tool, current supported subset/limitations: https://github.com/verus-lang/verus and https://verus-lang.github.io/verus/guide/
- CompCert semantic-preservation theorem and scope: https://compcert.org/man/manual.pdf
- AMD64 Architecture Programmer's Manual: https://docs.amd.com/api/khub/documents/sfvvekC9mDflu6vd3R0NXA/content

## 13. First executable work package

M00 only:
- Provision and pin proof/tool candidates; record commands, versions, license and environment.
- Write the tiny normative u8 checked/wrapping transition rules and test vectors.
- Establish actual checked model proofs, one encoded instruction sequence, and a prototype artifact-validation statement.
- Run independent concrete comparison and failure cases.
- Produce a qualification decision record naming the selected proof authority, target model, Rust correspondence path, exact trusted computing base and remaining limitations.

Do not start broad compiler construction or claim formal correctness before this record exists and is supported by proof results.
