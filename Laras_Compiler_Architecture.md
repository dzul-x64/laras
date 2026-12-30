# Laras Compiler Architecture

- **Active reference revision**: `fa1e090610e631564090daa0152e3eb6d4385ae4` (`main`; note below retains historical `97075b16` migration inventory)
- **Active native compiler pipeline**: `compiler/laras_native/native_cc.laras` → `laras_to_tac.laras` → `tac_x64.laras` → `native_image.laras` (`host_x64.laras`), staged via `bootstrap/native/stage-compiler.sh`
- **Shared semantic modules**: `compiler/e2/selfhost/{tokens,diag,consts,lexer}.laras`, `compiler/typed_ir/{rules,diagnostics,source_graph,tac}.laras`, `compiler/std/pace.laras`
- **Active CLI / LSP**: `compiler/laras_cli/laras.laras` + `laras_host.c`, `compiler/laras_lsp/main.laras` + `editor.laras`
- **Historical bootstrap / C translator**: `compiler/e2/selfhost/main.laras` (`G2`/`G3` fixed point used in offline recovery `bootstrap/native/recover-linux.sh`)
- **Active native proof checker**: `compiler/proof_checker/main.laras` (Track V, Lean-free)

---

## 1. Dependency Graph (Strict One-Way Flow)

```mermaid
flowchart TD
    CLI["CLI (laras)"] --> Clients["Shared Client API"]
    REPL["REPL"] --> Clients
    LSP["LSP (laras-lsp)"] --> Clients
    DOC["Doc Tool (laras doc)"] --> Clients

    Clients --> Cmd["command.laras (I/O & formatting)"]
    Clients --> Sem["semantics.laras (types, assign, constants)"]
    Cmd --> Lex["lexer.laras (UTF-8 tokens & spans)"]
    Lex --> Parse["parser.laras (SyntaxStore arena)"]
    Parse --> Res["resolver.laras (modules, visibility, cycles)"]
    Res --> Sem
    Sem --> Ctr["contracts.laras (requires/ensures obligations)"]
    Sem --> Low["lowering.laras (checked IR & traps)"]
    Ctr --> Checker["proof_checker (Lean-free trusted base)"]
    Low --> Back["backend.laras (TargetLayout & C11 emit)"]
    Back --> Pub["publication.laras (alias guard, staging, atomic rename)"]
    Pub --> Host["OS Boundary (laras_host.c / biz_host.h)"]
```

Semantic code **never** prints directly to stdout/stderr and **never** calls OS I/O directly. Only `command.laras` / `publication.laras` / `laras_host.c` touch the filesystem or terminal.

---

## 2. Typed Interfaces & Invariants

| Boundary | Input | Output | Invariant |
|---|---|---|---|
| `lexer.tokenize` | `&SourceBuffer`, `&mut List<Token>` | `Result<(), Diagnostic>` | Exact UTF-8 byte spans; no per-token heap alloc; invalid escape points at `\` |
| `parser.parse` | `&SourceBuffer`, `slice<Token>` | `SyntaxStore` | Every error advances >= 1 token (guaranteed termination) |
| `resolver.resolve_module` | `&mut Resolver`, `FileId`, `deps` | `Result<(), Diagnostic>` | `Visiting` marker reset on every exit via `defer` |
| `semantics.assign` | `Type`, `TypedExpr`, `ConvMode` | `Result<TypedExpr, Diagnostic>` | Single gate for bindings, args, returns, fields, containers |
| `contracts.check_certificate` | `&Obligation`, `&Certificate` | `Result<ProofStatus, Diagnostic>` | Rejects ID, IR-digest, or target mismatch |
| `lowering.lower_guarded_div` | `&mut IrFunction`, `cond`, `lhs`, `rhs` | `BlockId` | Short-circuit RHS never executes div when `cond` is false |
| `backend.emit_checked_add` | `&mut String`, `&TargetLayout`, IDs | C11 checked op | Overflow traps identically (`rc=136`) on Win x64 and Linux x64 |
| `publication.publish_artifact` | `&Path`, `protected_inputs`, `bytes` | `Result<PublishOutcome, Diagnostic>` | Rejects hardlink/symlink/spelling alias; atomic rename; zero write on unchanged |

---

## 3. Lifetime, Allocation, and Failure Paths

- **Source ownership**: Caller owns the source byte buffer; `SourceBuffer` and `Token` spans borrow it without copying.
- **Arenas**: `SyntaxStore` owns AST nodes linearly; freed together after lowering.
- **Fixed limits**: Explicit `max_source_bytes` checked **before** parsing (`E2_ERR 97 0:0`). No silent truncation.
- **OOM policy**: Explicit `exit(137)` on failed allocation in `G2` dynamic collections.
- **Publication safety**: Write to private sibling staging file, compare existing bytes before overwriting, reject aliases, clean up staging on failure.

---

## 4. Migration Design: `97075b1` Gaps -> Target Architecture

1. **Writer integrity (`AUD.F01` / `S00.F01`)**: At `97075b1`, `e2.exe emit-c` must reject hardlink/symlink/spelling aliases of its input before opening the output path (see [publication.laras](reference/compiler/publication.laras)).
2. **Bootstrap reader limit**: Sealed `G0` (`boot-u64/e2.exe`) emits `static char l_fs_buf[131072]`, truncating `compiler/e2/selfhost/main.laras` (`132246` bytes). Future bootstrap repair must raise or dynamically allocate the source buffer with explicit EOF/size checks so clean builds never depend on a historic intermediate binary.
3. **Named narrowing propagation**: Wire immutable binding constant tracking (`ValueFact::ConstInt`) into `semantics.assign` so [named_narrowing.laras](reference/examples/named_narrowing.laras) is rejected at `mut limit: u8 := count` with `E2_ERR 40`.
4. **Shared client API for LSP/REPL/CLI**: Gradually replace `laras_cli` / `laras_lsp` spawning `e2` subprocesses with direct linked calls to the shared semantic frontend.

---

## 5. Lean Formal Verification Inventory & Migration Table (Track V)

Private verified archive of baseline `formal/` (68 files, 64 `.lean`, `0` `sorry`/`admit`):
- **Archive**: `%LOCALAPPDATA%\laras-work\private-archive\formal-97075b1.zip`
- **SHA-256**: `04a04ed072f369faf8ca1832e320e414074037f34610b3d7cecfdbae72dd7b43`
- **Verification**: Extracted and compared 68/68 files byte-for-byte with 0 mismatches.
- **Lean toolchain status**: No `lean`, `lake`, or `elan` installed on this workstation; zero active build paths depend on `formal/`.

| Old Module (`formal/`) | `.lean` Files | Scope / Propositions | Affected Product Path | Status (Opsi A) | Replacement Checker |
|---|---|---|---|---|---|
| `Source.*` + `SourceCheck.lean` | 6 | Indentation, lexer, parser, format | `E2` `tokens.laras` + `proof_checker` | **REPLACED (native)** | `compiler/proof_checker/main.laras` (tab indentation `rc=15`) + `verify_e2.py` |
| `Semantic.*` + `SemCheck.lean` | 5 | Type checking, eval, named narrowing | `G3` `main.laras` + `proof_checker` | **REPLACED (native)** | `G3` (`E2_ERR 40 5:5`) + `proof_checker` (`rc=10`) |
| `Sir.*` + `SirCheck.lean` | 6 | SIR IR, lowering, validation, eval | HOVA-only Rust `driver.rs` SIR | **RETIRED (HOVA-only)** | Superseded by self-hosted `G3` C11 backend |
| `Mir.*` + `MirCheck.lean` | 8 | MIR IR, ISA, width/signedness | HOVA-only Rust `driver.rs` MIR | **RETIRED (HOVA-only)** | Superseded by `G3` C11 checked ops & `F04` bounds |
| `Regalloc.*` + `RegallocCheck.lean` | 3 | Register allocation soundness | HOVA-only x64 regalloc | **RETIRED (HOVA-only)** | Superseded by `G3` C11 emission |
| `Encode.*` | 2 | x86-64 machine instruction encoding | HOVA-only x64 encoder | **RETIRED (HOVA-only)** | Superseded by `G3` C11 emission |
| `Link.*` | 3 | ELF64 parser/exec, `baseline64` congruence | HOVA-only ELF64 linker | **RETIRED (HOVA-only)** | `G3` hardlink/alias guard (`E2_ERR 96 0:0`) + digest check |
| `Compose.*` + `ComposeCheck.lean` | 4 | End-to-end `CERT_VERSION 3` correspondence | HOVA-only `driver.rs` certs | **RETIRED (HOVA-only)** | `proof_checker` FNV-1a 64-bit digest binding (`rc=14`) |
| `Abi.*` | 2 | SysV x64 ABI layout | HOVA-only SysV ABI | **RETIRED (HOVA-only)** | Host C11 ABI boundary (`laras_host.c`) |
| `Memory.*` | 2 | Memory model & trap properties | `G3` `l_nz` + `proof_checker` | **REPLACED (native)** | `proof_checker` div/mod-by-zero (`rc=16`) + `G3` trap (`rc=136`) |
| `Unsafe.*` | 2 | Unsafe profile authorization | `proof_checker` | **REPLACED (native)** | `proof_checker` policy gate |
| `Opt.*` + `OptCheck.lean` | 4 | Constant fold & MIR opt validator | HOVA-only `opt_check` | **RETIRED (HOVA-only)** | `G3` constant folding (`eval_u8_const_opt`) |
| `Ext.*` | 2 | Extension/deferred feature matrix policy | `proof_checker` | **REPLACED (native)** | `proof_checker` deferred feature denial (`avx512`, `relaxedWeakMemory`, `riscv64Target`, `rc=17`) |
| `Vcgen.*` | 1 | `Vcgen/Soundness.lean` (`requires`/`ensures`) | Live `p16`/`n09`/`n10`/`n14` | **REPLACED (native)** | `compiler/proof_checker/main.laras` (`p16 rc=0`, `n09 rc=11`, `n10 rc=12`, `n14 rc=13`, `UNKNOWN rc=20`) |
| Top-level `.lean` roots | 14 | Re-export module roots (`Abi.lean`..`Vcgen.lean`) | Lake manifest `hova_formal` | **REMOVED** | N/A |

### Removal Decision (`LEAN.md` V3 — Owner-approved Opsi A)
- **V-INDEPENDENT**: **PASS (Opsi A native validator scope)** — Native Lean-free checker (`compiler/proof_checker/main.laras`, `72704 bytes` Win x64, zero Lean/Lake/elan/`.olean`/Python/Rust) covers all live `G3` obligations (`Source`, `Semantic`, `Vcgen`, `Memory`, `Unsafe`, `Ext`, digest binding, honest `UNKNOWN`). HOVA-only Rust/`driver.rs` ELF64 modules are retired and preserved in the verified private archive. (Note: finite/validator checks are **not** claimed to be universal Lean kernel theorems.)
- **V-REMOVED**: **DONE** — All `64` `.lean` files and `formal/` manifests removed (`tracked .lean = 0`, `tracked .olean = 0`). Verified private archive retained at `%LOCALAPPDATA%\laras-work\private-archive\formal-97075b1.zip` (SHA-256 `04a04ed072f369faf8ca1832e320e414074037f34610b3d7cecfdbae72dd7b43`).
