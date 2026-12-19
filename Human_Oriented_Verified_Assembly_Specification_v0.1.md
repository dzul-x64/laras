# Human-Oriented Verified Assembly — Language Specification

**Version:** 0.1.0-draft  
**Status:** IDDE architecture consolidated; normative candidate, not an implemented or verified language  
**Target:** x86-64; first platform Linux / ELF  
**Name:** descriptive working title only, not a ratified codename

## 0. Scope and authority

The aim is a human-readable, statically typed, low-level systems language whose default facilities simplify assembly programming without removing access to the physical machine. It is not a new x86 instruction set, an exact assembler syntax, or a promise that high-level constructs map to one instruction. Automatic allocation, arithmetic checks, ABI lowering, and other abstractions can emit several instructions; their costs and side effects must be inspectable.

The design priorities are, in order:

1. Integrity and explicit, defined semantics.
2. Human readability and a small canonical language surface.
3. Transparency of code generation and hardware control.
4. Performance and efficient development, constrained by the above.

Terms: MUST = mandatory proposed normative requirement; SHOULD = default recommendation; MAY = optional facility. The architecture requirements which follow reflect IDDE decisions. Concrete grammar, machine model, implementation mechanisms and formal proof artifacts not previously selected are draft design details, not new ratifications. This document must be revised against proof results.

### 0.1 Decision ledger

| Domain | Selected decisions |
|---|---|
| 01 | 1.1 B immutable default; 1.2 B contextual inference with i64/f64 fallback; 1.3 B only lossless implicit conversions; 1.4 B checked arithmetic; 1.5 C typed pointer and raw address distinguished; 1.6 B fixed array and struct; 1.7 B definite initialization |
| 02 | 2.1 C automatic plus explicit placement; 2.2 B reported spill and no-spill mode; 2.3 B normalized register identity and semantic roles; 2.4 A load/store; 2.5 B local lifetime managed, heap explicit; 2.6 B native target layout, explicit custom layout; 2.7 B automatic frame, explicit manual frame |
| 03 | 3.1 C compound update; 3.2 B common lossless type; 3.3 B boolean comparisons and explicit flags; 3.4 A checked and wrapping core; 3.5 A division truncates toward zero; 3.6 B checked shift count; 3.7 C explicit pointer offset; 3.8 B deterministic expressions |
| 04 | 4.1 A if/else if/else statements; 4.2 B while only; 4.3 A break/continue; 4.4 B validated intrafunction jump; 4.5 B boolean conditions; 4.6 A short-circuit keywords; 4.7 A indentation |
| 05 | 5.1 B explicit parameter type, inferred private return, explicit public signature; 5.2 A value passing; 5.3 A one logical return; 5.4 A conventional invocation; 5.5 B ABI + explicit custom ABI; 5.6 B automatic preservation + manual contracts; 5.7 B no overload; 5.8 A explicit external signature and ABI |
| 06 | 6.1–6.7 B: explicit target features, semantic and exact hardware operations, explicit vectors, OS wrappers in libraries, privilege boundary, atomic/volatile qualifiers, instruction effect tracking |
| 07 | 7.1–7.8 B: safe default/unsafe boundary, pointer validity, bounds checks, alias safety, explicit recoverable errors, no shadowing, minimal traps, actionable diagnostic and lowering reports |
| 08 | 8.3 C hybrid verified backend and 8.8 D incremental end-to-end formal verification explicitly selected. 8.1 A Rust, 8.2 B dual IR, 8.4 B Linux x86-64 first with modular backend, 8.5 A linear scan, 8.6 A no mandatory runtime, 8.7 B verified optimization, 8.9 B essential tooling are working baselines, not individually ratified after the formal-verification revision. |
| 09 | 9.1–9.8 B: formal grammar, small-step semantics, types and effects, object/byte memory relation, qualified ISA model, formal correspondence with implementation, certified/experimental separation, unsafe contracts |
| 10 | 10.1 B declaration via :=; 10.2–10.9 B: post-name annotation, as conversion, lossless checked conversion policy, const distinction, address_of, prefixed literals, fixed UTF-8 data, snake_case/PascalCase and # comments |
| 11 | 11.1–11.7 B, 11.8 A, 11.9 B: directory modules, qualified imports, private/export distinctions, explicit static data, normal/raw entry, locked manifest, separate compilation, bounded pure compile-time evaluation, verified/conditional dependency contracts |

No official name, source extension, manifest format, proof assistant, exact assembler-independent instruction syntax, ABI revision, or complete formal machine model has been ratified. The draft below supplies bounded proposals and identifies unresolved gates.

## 1. Language surface

Illustration of the intended style (typed constant syntax and function syntax are candidate spellings):

```text
const limit: u32 = 100

fn sum_to(n: u32):
    mut total: u32 := 0
    mut i: u32 := 0

    while i < n:
        i += 1
        total += i

    return total

pub fn calculate(n: u32) -> u32:
    return sum_to(n)
```

There is one canonical declaration marker, `:=`, and one assignment operator, `=`, plus compound update operators as distinct update forms. No `++`, `--`, ternary, alternate brace block, wildcard import, or overloaded function name. Equivalent algorithms or expressions cannot in general be eliminated by grammar; canonicality means one supported spelling for an intended primitive, not prohibition of every extensionally equivalent program.

### 1.1 Lexing and names (draft)

- UTF-8 source; identifiers initially ASCII letters, digits and underscore, not beginning with a digit. Values/functions/module names use snake_case; user-defined type names use PascalCase. Built-in names are reserved.
- Newline terminates a statement outside parentheses/brackets; indentation produces INDENT/DEDENT tokens. Four spaces per level, no tabs, no mixing indentation. Blank/comment-only lines do not alter scope. Formatter enforces canonical whitespace. This spacing is a proposed mechanical default.
- A single-line comment begins with `#` outside literals. No alternate comment syntax in v0.
- Decimal by default, including leading zeroes (never implicit octal); explicit `0x`, `0b`, `0o`. Digits must fit the radix. Underscore separators and literal escape spellings require one canonical lexer rule; draft: separators only between valid digits, standard escapes for backslash, quotation, newline, carriage return, tab, and zero byte. Reject unknown escapes.
- Boolean literals are `true` and `false`. String literals produce immutable statically stored UTF-8 bytes of known byte length; no implied null terminator or managed string allocation. Null-terminated buffers are constructed explicitly. Bytes are not necessarily characters.
- Module identifiers are qualified directory paths; no implicit standard-library prelude beyond reserved primitive types/operators.

### 1.2 Core grammar candidate

The following EBNF describes the **core source surface** including integer expressions, declarations, blocks, functions, imports, structures, fixed arrays and jumps. It is not a verified grammar, and extensions described elsewhere require explicit grammar revisions before certification. Lexical angle brackets are syntax only inside type grammar.

```ebnf
module         = { NEWLINE | import | const_decl | static_decl | struct_decl
                 | function | extern_decl } EOF ;
import         = "import" module_path NEWLINE ;
module_path    = identifier { "." identifier } ;
const_decl     = "const" identifier [ ":" type ] "=" expression NEWLINE ;
static_decl    = "static" [ "mut" ] identifier ":" type "=" expression NEWLINE ;
struct_decl    = [ "pub" ] "struct" type_name ":" NEWLINE INDENT
                 field { field } DEDENT ;
field          = identifier ":" type NEWLINE ;
function       = { attribute } [ "pub" ] [ "export" string ]
                 "fn" identifier "(" [ parameters ] ")" [ "->" type ] block ;
extern_decl    = "extern" string "fn" identifier "(" [ parameters ] ")"
                 "->" type NEWLINE ;
parameters     = parameter { "," parameter } ;
parameter      = identifier ":" type ;
attribute      = "@" identifier [ "(" [ arguments ] ")" ] NEWLINE ;
block          = ":" NEWLINE INDENT statement { statement } DEDENT ;
statement      = declaration | assignment | if_stmt | while_stmt
                 | break_stmt | continue_stmt | return_stmt
                 | label | jump | unsafe_stmt | call_stmt ;
declaration    = [ "mut" ] identifier
                 ( [ ":" type ] ":=" expression | ":" type ) NEWLINE ;
assignment     = identifier assign_operator expression NEWLINE ;
assign_operator = "=" | "+=" | "-=" | "*=" | "/=" | "%="
                  | "&=" | "|=" | "^=" | "<<=" | ">>=" ;
if_stmt        = "if" expression block { "else" "if" expression block }
                 [ "else" block ] ;
while_stmt     = "while" expression block ;
break_stmt     = "break" NEWLINE ;
continue_stmt  = "continue" NEWLINE ;
return_stmt    = "return" [ expression ] NEWLINE ;
label          = identifier ":" NEWLINE ;
jump           = "jump" identifier NEWLINE ;
unsafe_stmt    = "unsafe" block ;
call_stmt      = call NEWLINE ;
expression     = disjunction ;
disjunction    = conjunction { "or" conjunction } ;
conjunction    = logical_not { "and" logical_not } ;
logical_not    = "not" logical_not | comparison ;
comparison     = bit_or [ ("==" | "!=" | "<" | "<=" | ">" | ">=") bit_or ] ;
bit_or         = bit_xor { "|" bit_xor } ;
bit_xor        = bit_and { "^" bit_and } ;
bit_and        = shift { "&" shift } ;
shift          = addition { ("<<" | ">>") addition } ;
addition       = product { ("+" | "-") product } ;
product        = cast { ("*" | "/" | "%") cast } ;
cast           = unary [ "as" type ] ;
unary          = ("-" | "~") unary | postfix ;
postfix        = primary { "(" [ arguments ] ")" | "." identifier
                           | "[" expression "]" } ;
primary        = integer | float | bool | string | identifier
                 | "(" expression ")" | array_literal | struct_literal ;
call           = qualified_name "(" [ arguments ] ")" ;
qualified_name = identifier { "." identifier } ;
arguments      = expression { "," expression } ;
array_literal  = "[" [ arguments ] "]" ;
struct_literal = type_name "(" field_init { "," field_init } ")" ;
field_init     = identifier "=" expression ;
type           = scalar_type | "ptr" "<" [ "mut" ] type ">"
                 | "[" type ";" const_expression "]" | type_name ;
const_expression = expression ;  (* subject to pure, bounded compile-time evaluation *)
scalar_type    = "i8" | "i16" | "i32" | "i64" | "u8" | "u16"
                 | "u32" | "u64" | "f32" | "f64" | "bool" | "addr" | "void" ;
```

This candidate needs an unambiguous parser/lexer contract. In particular a bare `name:` followed by NEWLINE is a label; `name: type` on the same line declares an uninitialized binding; a capitalized type name followed by named initializers forms a struct literal. The parser must resolve contextual identifiers and enforce call statements without arbitrary discarded expressions. Type names, attributes and contextual productions must be formally disambiguated before the grammar is normative. The whitespace-sensitive grammar requires a documented lexical indentation algorithm and proof of its relationship to parsed blocks.

Canonical compound update applies to a simple mutable binding, e.g. `x += e` instead of `x = x + e`. A checker can reject the latter specific redundant form after syntactic normalization. General reassignment such as `x = f(x)` remains needed; algebraic-equivalence checking is not required. Assignments are statements, not expressions.

## 2. Types, identity and inference

### 2.1 Primitive domains

| Type family | Semantic meaning | Draft first certified profile |
|---|---|---|
| u8/u16/u32/u64 | Fixed-width unsigned integer | Required |
| i8/i16/i32/i64 | Fixed-width signed two's-complement integer | Required |
| bool | Logical true/false, not integer truthiness | Required |
| void | No return value | Required |
| f32/f64 | Explicit binary floating-point width | Planned; certification requires NaNs, rounding, flags, conversions and target state model |
| addr | Raw machine address-sized value, distinct from integer and pointer | Planned in memory profile |
| ptr<T>, ptr<mut T> | Typed reference/address with access rights; proposal: immutable/mutable pointee qualification | Planned in memory profile |
| [T; N] | Fixed-length aggregate, N a bounded compile-time natural | Planned in memory profile |
| struct | Named fields, target layout with explicit overrides | Planned in aggregate profile |
| vector<T,N> | Fixed lane width/count and explicit SIMD semantics | Planned hardware profile; grammar pending |

The void type is legal only for a function returning no value, not for a storable binding, parameter, aggregate field, or pointee. A literal is initially a constrained exact value, not necessarily a fixed register-width object. Infer from annotations, contexts, and operator/parameter constraints. If there is insufficient context, an integer literal defaults to i64 and a floating literal to f64. Reject out-of-range or non-representable literals according to the relevant conversion policy; do not silently choose a wider runtime type or smallest-fitting width. Do not change a binding's type after introduction. Parameter types are mandatory, and private return inference MUST produce a unique compatible type without recursive ambiguity; otherwise require an explicit return type.

### 2.2 Binding and initialization

- `x := e` introduces an immutable initialized name; `mut x := e` introduces a mutable initialized name.
- `x: u32 := e` annotates an initializer; `x: u32` declares without value, a candidate spelling distinct from a label. It may receive exactly one initializing assignment if immutable; mutable bindings may be assigned repeatedly.
- Every readable path MUST have initialized the binding; the control-flow dataflow analysis must reject a use reachable along an uninitialized path.
- An immutable binding cannot be updated after initialization. A pointer held by an immutable binding does not automatically imply immutable pointee data; access rights belong to its type and provenance.
- A scope must not shadow any active parent binding. Separate, non-overlapping scopes may reuse names without aliasing their identity.
- `const` is a compile-time value, not synonymous with a runtime immutable binding. Constants must evaluate deterministically using bounded pure evaluation. They need not always be represented by an immediate; storage may be necessary.

### 2.3 Conversions

For typed integer values, implicit conversion is permitted only if every value of the source type is representable exactly in the destination type. For binary operators find a unique smallest common permitted type among supported scalar widths and signedness domains. If no unique common lossless type exists (e.g. i64 and u64), diagnose and require an explicit conversion. Result type is fixed before execution; it does not grow after an overflow.

Examples: u8→u32 is lossless; u32→i64 is lossless; i8→u8 and u32→u8 are not lossless across their source domains. Contextual fitting literals are not treated as already-typed lossy conversions.

`value as T` is the candidate spelling for checked exact numeric conversion: fail at compile time for known invalid conversion, otherwise trap on unrepresentable value. Distinguish deliberate truncation, specified rounding, and bit reinterpretation as explicitly named operations; no implicit change of interpretation between integer, address, pointer, or floating-point bit patterns. Exact details for NaNs, FP rounding, pointer conversion and bit reinterpretation require corresponding formal models before certification.

## 3. Operations and execution order

Checked arithmetic is default. The following are semantic requirements, independent of how many x86 instructions implement them.

| Operation | Defined behavior |
|---|---|
| +, -, * | Mathematical integer result; trap if outside result type range |
| wrapping.add/sub/mul | Explicit modular arithmetic modulo 2^width, interpreting resulting bits according to type |
| /, % | Integer quotient truncates toward zero; zero divisor traps; out-of-range quotient traps; remainder follows quotient law A = Q*B+R. Draft: signed minimum / -1 traps for both division and remainder to match the checked division contract. |
| &, \|, ^, ~ | Fixed-width bit-level operations; type is not widened by the result |
| <<, >> | Require count 0 <= count < width; otherwise trap. Draft: fixed-width logical left shift discards shifted-out bits; right shift is logical for unsigned, sign-extending for signed. Checked numeric multiplication is a distinct operation. |
| comparisons | Boolean result; signedness follows common operand type; no implicit integer-to-bool conversion |
| and, or, not | Boolean operands only. and/or evaluate right operand only if needed. |
| compound assignment | Read old value, evaluate right operand, compute checked result, convert safely to binding type, assign only on success. |

Checked and wrapping are different semantic operations, not redundant spellings. Saturating scalar arithmetic may be implemented as a verified library; target-specific saturating instructions may be exposed as exact hardware operations.

Precedence follows grammar. Operands and call arguments are evaluated left-to-right, with the short-circuit exception; each trap stops subsequent evaluation. The compiler may reorder computations only if it proves observable behavior is preserved. Intermediate operations can trap; expression optimization must preserve trap behavior and order relative to I/O, volatile accesses, atomic events, and external calls.

## 4. Control flow

- `if/else if/else` statements only; no expression conditional, switch, match or ternary in the core.
- `while condition`, including `while true`, is the sole structured loop. `break` exits innermost loop; `continue` resumes its condition evaluation.
- A label is a control-flow target, not a value or function. Direct `jump label` MUST remain within the same function and preserve initialized-binding, scope, storage-lifetime, and access-safety invariants. No jump into a block with unmet invariants.
- Conditions must be bool, not truthiness. Return must match declared/inferred type; void functions may use bare return.
- Unreachable code and dead paths are diagnosed consistently. A valid compiler may reject an unsupported or unprovable program; it must not silently reinterpret it.

## 5. Storage and hardware transparency

### 5.1 Logical storage vs physical location

A binding identifies a typed value or mutable storage object. The compiler can allocate a value to a register, spill slot, or other eligible storage; a named value need not have a stable physical address. Static data resides in a declared static region; heap allocation is explicit via an allocator library. No garbage collector or mandatory allocation runtime.

A register descriptor MUST model full register identity, views, width, register class, aliases and special effects. In x86-64, RAX/EAX/AX/AL overlap; a 32-bit write clears the high 32 bits, whereas 8/16-bit writes do not normally do so. High-byte views have encoding constraints. Dedicated architectural state is exposed with semantic role names where appropriate; RSP is a GPR with a reserved stack role, and RBP is a frame pointer only when used for that purpose.

Candidate physical API (not final spelling): `cpu.reg.rax.low32`, `cpu.stack_pointer`, `cpu.flags.zero`. User variables never require these names unless the programmer requests physical placement or exact operations.

Explicit register/storage constraints apply only to legal targets. A fixed-register binding cannot be silently spilled in violation of its constraint. Automatic spills are allowed but reported in a lowering report; a no-spill region rejects compilation if a legal allocation without allocator-inserted spill loads/stores cannot be found. No-spill does not forbid explicitly requested memory operations or ABI-required memory arguments; report those separately. No claim of optimal allocation follows from successful compilation.

### 5.2 Memory

The logical model has allocated objects with identity, region, extent, alignment, lifetime, contents, and access rights. A typed pointer is distinct from a raw addr; its type denotes a data interpretation, not proof that the target exists. Safe access requires proven or checked validity, object bounds, alignment (or explicitly supported unaligned access), lifetime, access rights, and absence of conflicting access. A bare address or unproven pointer access is restricted to an explicit unsafe contract.

Canonical direct accesses: `load(p)`, `store(p, value)`. `address_of(place)` produces a typed pointer and requires addressable storage; it may induce a reported storage placement, or reject a pinned register-only binding. `offset(p, count)` is the candidate explicit element-offset operation; raw-address byte arithmetic is separate. Do not dereference one-past or out-of-range pointers. Exact formation/provenance rules and whether one-past formation is accepted must be formalized before the memory profile is certified.

Fixed arrays have element count known at compile time. Safe indexing checks bounds unless proven safe; struct fields use named projections. Aggregate value projections may require physical memory operations reported by codegen; direct pointer accesses always use load/store. Dynamic vectors/strings/allocators are optional libraries, not hidden language runtime facilities.

Default struct layout follows the selected target ABI/layout contract, with natural alignment and deterministic padding; packed/custom layout must be explicit. Padding, initialization, endian dependence, and byte reinterpretation must have a formal representation relation before certification. Target x86-64 is little-endian; logical values remain distinct from byte representations.

### 5.3 Effects, volatility and atomics

The effect model describes memory reads/writes, traps, register/flag clobbers, calls, privilege-sensitive operations and observable events. Known instruction effects are inferred from the qualified ISA model. Opaque raw operations must provide an explicit, validated contract; unknown effects are not assumed harmless.

A volatile load/store is an observable device/memory access and may not be elided as a redundant ordinary access. Volatile does not guarantee atomicity. Shared mutable data requires proof of nonconflict or synchronization; explicit atomic operations have a named memory order. The source concurrency semantics and their lowering to the selected x86 memory model require a separate formal profile; no concurrency-safety claim is made until that profile is proved.

## 6. Functions, modules and ABI

Functions pass values by default; explicit pointers provide access to caller storage. A function returns one logical value (including a struct) or void. ABI lowering may use multiple registers or memory; report physical behavior. No overloading. External functions explicitly specify symbol, type signature and ABI; a correct declaration is a dependency contract, not automatic proof of the external implementation.

Public functions need explicit parameter and return types. Private return inference must be unambiguous. Default ABI is the declared platform ABI; first profile is Linux x86-64 System V once its precise convention/version is qualified. Custom conventions and raw functions need explicit register use, input/output, clobber, stack alignment/frame, and return/transfer contracts. The compiler preserves caller/callee invariants as required by the ABI; no hidden assumptions that all registers survive a call. A raw function does not gain permission to violate its declared ABI.

A directory forms one canonical module identity relative to the declared module root. Source files may split definitions but must not create independent import identities. Import a module and use qualified names, e.g. `import math`; `math.add(2,3)`. No wildcard/implicit injection of names. Collision handling must use an unambiguous qualified path or diagnose; alias syntax is not part of v0.

Private is default; `pub` grants module-level access; ABI export is explicit and distinct. Static variables are explicit; mutable static data obeys shared mutation rules. Nontrivial runtime global initialization is not implicit. An executable has one declared entry contract: normal `main` with a specified selected startup mechanism or explicit raw entry for direct control. Libraries have no executable entry.

A manifest defines compiler version/profile, target architecture, OS, ABI, ISA extensions, module roots, dependencies, artifact kind and certification policy. The syntax/format is not selected. A lockfile pins resolved identities, versions, hashes and toolchain inputs, with deterministic resolution and explicit overrides. No network fetch or arbitrary build-script execution by default. Compile-time expressions are pure and bounded; unbounded computations and effects fail rather than run indefinitely.

## 7. Hardware interface

The semantic interface expresses intent; the exact interface requests a specific encoding/instruction form and register/effect contract. They have different guarantees: semantic code permits verified lowering; exact requests cannot be replaced with a different instruction unless the programmer explicitly permits an equivalent form. Exact handling remains target- and feature-gated.

The default compilation target must be explicit and reproducible, not guessed from the host. Start with a qualified baseline x86-64 instruction subset and require each optional ISA feature to be declared. Unsupported opcodes, modes, register views and extensions reject compilation. Explicit vector types have a target and lane semantics; no invisible scalar fallback for an explicitly requested hardware instruction.

System-call instruction support belongs to the machine interface; OS service numbers, parameter conventions and error contracts belong to OS-specific libraries. Privileged operations require explicit target/unsafe contracts; the compiler cannot grant execution privileges. Any supported instruction beyond the qualified model is experimental and cannot appear in a certified artifact.

## 8. Safety and diagnostics

A safe program must only execute defined operations within its formal preconditions. Definite initialization, type compatibility, mutability, branch legality, bounds, pointer provenance/lifetime, and alias/effect contracts are checked at compilation where possible. Necessary approved runtime checks (such as checked overflow or array bounds) must be explicit in the semantic IR and inspectable in the lowering. Failure produces a defined trap; debug information can enrich diagnostics without making a mandatory runtime. The first target profile must define how a source trap reason is related to the actual trap instruction/address and, where required, metadata, rather than assuming the hardware exposes language-level trap reasons automatically.

Unsafe is a constrained region with explicit obligations, not a blanket waiver of syntax, instruction legality, effects, or ABI rules. A proof for unsafe code is conditional on its preconditions; violation invalidates the claim. Certification status must distinguish verified safe programs, proved unsafe contracts, and unverified dependencies/assumptions. The language must not promise that arbitrary pointers or external code are safe.

Recoverable failures use typed results with mandatory explicit handling, propagation, or declared discard; no hidden exception machinery. A result/option representation and handling syntax must be specified before those library interfaces are certified. Do not conflate a recoverable error returned by an OS/library with a language trap.

Diagnostics must have stable IDs, source spans, consequences and actionable corrections. Compilation reports expose type inference/conversions, inserted checks, storage mapping, spills, stack frame, ABI lowering, selected instructions and ISA features when requested. Reports give defensible structural costs (instruction count, memory operations where known), not invented timing/cycle guarantees.

## 9. Formal semantic contract

### 9.1 Small-step source semantics

Model a state as (control, environment, memory, effects/trace, target-independent runtime state). Define a transition relation:

```text
S --event--> S'
```

A transition may be internal, produce an observable event, terminate, or trap with a defined reason. Define explicit evaluation contexts for operand order and short-circuiting; binding and lifetime transitions for declarations/scopes; memory and effect transitions for accesses and calls.

Example proposed rule for checked unsigned addition of width w:

```text
if 0 <= a,b < 2^w and a+b < 2^w:
    checked_add_w(a,b) -> a+b
otherwise:
    checked_add_w(a,b) -> trap(overflow)
```

For wrapping addition, result = (a+b) mod 2^w. A verifier must prove that the selected machine sequence implements the rule, including relevant flags, branch direction, operand widths and preservation of live data.

This pseudo-rule describes a proof obligation, not a machine-checked theorem.

### 9.2 Representation relation and theorem

Let P be an accepted source program, E its linked executable, A a declared set of target/ABI/external-contract assumptions, and rho a proved relation between source states and target machine states. The intended end-to-end theorem is:

```text
Certified(P, E, target, A) and A holds
  implies observable behaviors of Execute(E, target)
          refine the specified behaviors of Execute(P).
```

For deterministic, terminating cases under agreed inputs, this should imply same result, defined trap reason, and ordered observable effects, modulo formally permitted abstraction of internal steps. For loops, concurrency, external nondeterminism, resource exhaustion, and unsafe contracts, the precise theorem must explicitly state the applicable termination/progress/refinement assumptions; it cannot claim an arbitrary compiler never fails or a CPU never malfunctions.

Stage obligations, composed into the theorem:

| Boundary | Required property |
|---|---|
| Source → AST | Parser accepts exactly specified supported syntax, with correct AST meaning; complete lexer/indentation contract |
| AST → typed representation | Valid derivations, resolved identities, sound initialization/mutability/types/effects |
| Semantic IR lowering | Simulation of source transitions, including evaluation order and traps |
| Optimization | Per-pass behavior preservation; exact-operation contracts retained |
| Machine IR selection | Matched ISA semantics with valid target features and ABI |
| Register allocation/frame | Live values retained, overlapping views and implicit clobbers respected, legal spills and frame alignment |
| Encoder/object writer | Decoded bytes and object metadata represent selected instructions and placements |
| Link/artifact validation | Final binary bytes, relocation results, entry/layout/symbol contracts and reachable certified code correspond to intended artifact |
| Execution assumptions | ISA model fidelity, actual target, loader/OS/foreign contracts, resource assumptions stated |

The proof must concern the actual emitted artifact, not only an earlier IR. A proof of a specification does not establish that the specification reflects the intended language or hardware. Independent tests and review are necessary to validate specification assumptions. A checked proof is not a proof of real hardware, operating system or an unverified external library.

### 9.3 Certification boundary

Maintain separate profiles:

- **Experimental:** may contain unfinished or unverified lowering, for research only; outputs clearly marked.
- **Certified:** permits only features proved or formally validated for the declared target, with machine-checked evidence and explicit TCB/assumption manifest. A failed proof, unsupported instruction, missing evidence, or unverifiable dependency cannot silently downgrade certification.
- **Conditionally certified:** explicitly state external assumptions if certification theorem depends on a contract not independently proved. Do not advertise unconditional end-to-end guarantees.

The certified profile begins with a narrow, executable integer/control-flow vertical slice and grows only when the relevant obligations pass. This is incremental end-to-end verification, not postponement of proof until the entire compiler is written.

## 10. Remaining gates (not additional IDDE domains)

1. Ratify compiler working baselines after proof-tool qualification; proof obligations govern language selection.
2. Finalize lexical details, grammar ambiguities and core concrete syntax using formal grammar and test witnesses.
3. Select a single proof authority and qualify the x86 model, with a formally established bridge when using a different proof ecosystem.
4. Define exact trap, runtime entry, artifact validator, ABI and external assumptions for the first certified target.
5. Formalize memory/provenance/aliasing before certifying memory operations; formalize FP, SIMD, atomic and privileged features independently.
6. Select manifest format, project/source naming, and artifact format for proof evidence. Don't impose an unratified brand.

This specification is a candidate to be ratified and implemented. No theorem, language implementation, or certified binary is delivered by this document.

## Reference materials for qualification

Primary/reference sources consulted during IDDE (accessed in this conversation; use current authoritative versions in implementation, verify exact instruction/ABI coverage):

- AMD64 Architecture Programmer's Manual, application programming: https://docs.amd.com/api/khub/documents/sfvvekC9mDflu6vd3R0NXA/content
- ACL2 x86isa model: https://acl2.org/doc/index-seo.php?path=5529%2F64283%2F8340%2F1943&xkey=X86ISA____INTRODUCTION
- Sail model ecosystem and coverage: https://github.com/rems-project/sail
- CompCert, semantic-preservation theorem and proof scope: https://compcert.org/man/manual.pdf
- V syntax and philosophy (inspiration, not copied as an entire language): https://docs.vlang.io/introduction.html ; https://docs.vlang.io/statements-%26-expressions.html
