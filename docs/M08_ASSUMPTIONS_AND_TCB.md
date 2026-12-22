# M08 / PO-10: Assumptions, Target Binding, and Trusted Computing Base (TCB)

**Status:** Delimited experimental slice only (`checked_add_u8` + integer/branch/loop replay slice).  
**This document does NOT claim whole-language or whole-OS certification.**

## 1. Bound Target & Configuration
- **Target triple:** `x86_64-unknown-linux-gnu`
- **ISA feature profile:** `baseline64` (AVX/AVX2/BMI2/AVX-512 rejected by MIR validator)
- **ABI:** System V AMD64 (`rdi, rsi, rdx, rcx, r8, r9` args, `rax` return, 16-byte stack frame alignment)
- **Trap encoding:** `ud2` (`0x0F 0x0B`), strictly distinct from architectural breakpoint `int3` (`0xCC`)

## 2. Pinned Toolchain & Proof Roots
- **Lean kernel & prover:** Lean `4.37.1` (`ELAN_HOME=/home/da578/.cache/m00/elan-home`)
- **Rust compiler:** `rustc` / `cargo` `1.100.1` (pinned via `compiler/rust-toolchain.toml`; `#![no_std]` + `alloc`, zero external Cargo dependencies; host default outside `compiler/` may differ)
- **Assembler / disassembler:** NASM `2.16.03`, GNU `objdump` `2.44`, GNU `objcopy` `2.44`
- **External linker:** GNU `ld` `2.44` (`-m elf_x86_64 -nostdlib`)
- **Proof root:** `formal/Compose/EndToEnd.lean` (`Compose.po10_checked_add_u8_end_to_end`, `Compose.po10_normal_and_trap_witnesses`)
- **Standard axioms only:** `[propext, Classical.choice, Quot.sound]` (zero `sorry`, `admit`, `axiom`, `partial`, `unsafe`, `native_decide`)

## 3. Trusted Computing Base (TCB)
1. Lean `4.37.1` type checker / kernel and host OS execution environment.
2. Rust `1.100.1` compiler (`rustc`) compiling the zero-dependency `compiler/` workspace.
3. GNU `ld` `2.44` linking behavior (mitigated by post-link validation of `PT_LOAD`, W^X, `e_entry`, and exact `.text` bytes in `laras-link`).
4. Linux kernel ELF loader semantics and hardware x86-64 ISA conformance to the modeled subset (`add`, `jc`/`jb`, `mov`, `ret`, `ud2`, `int3`).
5. Physical resources: sufficient stack/RAM, no hardware fault/cosmic-ray bit flips, no concurrent binary modification after SHA-256 verification.

## 4. What Is Outside Certification at M08
- Arbitrary heap/raw pointers, unsafe hardware ops, OS syscalls, concurrency/atomics, floating point, SIMD, and non-`x86_64` targets (addressed in M09–M13+ as scoped stages or explicit deferrals).
- General `lowerModule` equivalence across arbitrary multi-function programs (M08 binds the delimited `checked_add_u8` slice theorems alongside differential multi-stage replay on integer, branch, and loop fixtures).

## M17 Update — Residual Linker & Loader Trust (F04 Closed)

- The external linker (`GNU ld 2.44`) is treated as **untrusted** within the validated static `ET_EXEC` / `EM_X86_64` profile:
  - `validate_elf64_exec` and `Link.validateArtifact` enforce: `ET_EXEC`, `EM_X86_64`, no `PT_DYNAMIC`/`PT_INTERP` dynamic loading, strict `W^X` across all `PT_LOAD` segments, unique (non-ambiguous) executable `PT_LOAD` segment covering `e_entry`, checked `off + expected_text.len() <= p_offset + p_filesz` (F04 closure), and byte-for-byte equality with the emitted `.text`.
- **Remaining TCB**:
  - Linux kernel ELF loader faithfully maps `PT_LOAD` segments according to `p_offset`, `p_vaddr`, `p_filesz`, `p_memsz`, and `p_flags`.
  - x86-64 CPU executes emitted instructions per Intel/AMD architectural specification.
  - Lean 4.37.1 kernel / runtime and Rust 1.100.1 compiler toolchain.
  - Source parser ingestion (until full parser-to-AST refinement proof exists).


## A1–A7 Corrective Addendum (2026-12-20)
- **A6 Loader Policy**: Static `baseline64` ELF64 validator enforces no `PT_DYNAMIC`/`PT_INTERP`/`PT_TLS`, checked 64-bit math, `p_filesz <= p_memsz`, power-of-two `p_align`, strict W^X, no overlapping `PT_LOAD` page intervals / W+X page aliasing, unique executable `PT_LOAD` covering `[e_entry, e_entry+text.len())`, no extra exec segments, and byte-for-byte code match.
- **A1 TCB Disclosure**: Circular `obsRefines` premise removed (`HistoricalM18Counterexample`). Non-circular proof covers the delimited `checked_add_u8` vertical slice (`65,536` pairs). Parser-to-AST refinement, GNU `ld`, Linux kernel ELF loader, x86-64 CPU, and arbitrary-program native x86-64 instruction simulation outside the modeled slice remain in residual TCB / unproved scope.

- **A1 Jalur A Update (2026-12-20)**: `execLoadedElf` decodes and executes bytes directly via `Encode.decodeOne` from the slice validated by `Link.entryFileOffsetAndEnd`, covering `AdmittedProg` (universal 65,536-pair `checkedAddU8`, `branchSkipOverflow`, `boundedLoopSum`). Residual TCB remains: parser-to-AST refinement, GNU `ld`, Linux kernel ELF loader, physical x86-64 CPU, and arbitrary programs outside `AdmittedProg`.
