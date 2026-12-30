# M20 IDDE Traceability Matrix (All 11 Domains)

Status labels reflect **actually demonstrated** scope at M20. No silent unsupported behaviour is claimed as supported.

| # | IDDE Domain | Syntax | Semantic Check | Interp Eval | SIR Lower | MIR Lower | Native ELF64 (`laras build`) | Lean Proof | Scope / Explicit Exclusions |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Lexical & Syntax (4-space indent, grammar) | Supported | — | — | — | — | Via driver | `Source.*` | Formatter drops comments; finite Lean parser fuel. |
| 2 | Types & Declarations (`u8`–`u64`, `i8`–`i64`, `bool`, `:=`, `mut`) | Supported | Supported | Supported | Supported | Supported | Supported (int/bool) | `Semantic.widen_preserves_range`, `commonType_sound` | No heap generics/enums/structs yet. |
| 3 | Checked & Wrapping Arithmetic (`+`, `-`, `*`, `wrapping.add`) | Supported | Supported | Supported | Supported | Supported (`+`, `-`, `*`) | Supported (`u8`, `i64`, `u64`, traps via `ud2`) | `checkedAdd_u8_contract`, `Sir.*`, `Mir.*` | `div`/`rem`/shifts supported in Source/SIR eval; rejected explicitly at MIR baseline lowering. |
| 4 | Conversions (`as`, lossless widen) | Supported | Supported | Supported | Supported | Lossless widen only | Supported for lossless widen | `widen_preserves_range` | Narrowing `CheckedCast` rejected explicitly at `mir_lower`. |
| 5 | Booleans & Short-Circuit (`and`, `or`, `not`) | Supported | Supported | Supported | Supported | Supported | Supported via branch/cmp | `short_circuit_*` | Full trap-skipping verified in M02/M03. |
| 6 | Control Flow (`if`/`else`, `while`, `break`, `continue`, labels/`jump`) | Supported | Supported | Supported | Supported | Supported | Supported (`sum_range`, `loop_break_continue`, `branch_arms`) | `Mir.*`, `Regalloc.*` back-edge sync | Jump-over-init rejected in M02. |
| 7 | Functions, Modules & ABI (SysV AMD64) | Supported | Supported | Supported | Supported | Single-fn / multi-fn module | 0–6 register args (`7+` rejected `UnsupportedExtraParam`) | `Abi.*`, `Regalloc.extra_param_rejected` | `SirInstr::Call` not yet lowered in MIR baseline; multi-file separate linking standalone in `laras-abi`. |
| 8 | Memory, Provenance & Aliasing | Policy model | Static model | — | — | — | Not wired to raw pointers | `Memory.*` | Finite `List MemObj` static model; raw pointer codegen unsupported. |
| 9 | Effects, Unchecked Blocks & Privilege (Ring 3 vs Ring 0) | Policy model | Static model | — | — | — | Ring 3 user-space static ELF only | `Unsafe.*` | Ring 0 runtime execution outside host verification. |
| 10 | Optimisation & Diagnostics | — | — | — | — | `fold_const`, `prop_copy` | Opt-in `--opt fold\|copy\|all` | `Opt.foldConst_sound`, `Opt.propCopy_sound` | DCE/SCCP/spill-opt deferred (`docs/M19_BENCHMARKS.md`). |
| 11 | Hardware Extensions, Targets & Concurrency | Policy model | Policy gate | — | — | `baseline64` only | `x86_64-unknown-linux-gnu` static ELF | `Ext.*` | `fpF64CanonicalNan`, `simdSse2Lane128`, `atomicAcqRel` are contract/predicate scope only (F08). `relaxedWeakMemory`, `riscv64Target`, `aarch64Target`, `avx512` remain **DEFERRED**. |


## A1–A7 Corrective Addendum (2026-12-20)
- **A3**: All 4 integer widths (`8/16/32/64`) signed and unsigned `add`/`sub`/`mul` verified natively (`104/104` across `none|fold|copy|all`) plus `393,216` exhaustive `u8`/`i8` MIR checks and Lean `Mir.WidthSigned`.
- **A6**: Narrow static `baseline64` ELF64 mapping policy enforced in Rust/Lean parity (`12/12` synthetic controls + `9/9` Lean axioms).
- **A1**: Non-circular semantic preservation proved for the modeled `checked_add_u8` slice (`65,536` pairs); arbitrary-program loaded-bytes simulation remains `UNPROVEN` (full profile on **HOLD**).
- **Deferred**: `relaxedWeakMemory`, `riscv64Target`, `aarch64Target`, `avx512` remain strictly **DENIED** (`10/10` M20 denials + `2/2` Root B denials, `rc=3`, zero artifacts).
