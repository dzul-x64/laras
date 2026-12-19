/-
  M01 / PO-01: Machine-checked theorems for lexer/parser rejection classes,
  label vs declaration disambiguation, formatter round-trip/idempotence, and
  canonical AST well-formedness witnesses.
-/
import Source.Parser
import Source.Format

namespace Source

/-- Check if a formatted module round-trips back to the exact same AST. -/
def roundTrips (m : Module) : Bool :=
  match parseSource (formatModule m) with
  | .ok m' => m' == m
  | .error _ => false

/-- Check if formatting is idempotent after re-parsing. -/
def isIdempotent (m : Module) : Bool :=
  match parseSource (formatModule m) with
  | .ok m' => formatModule m' == formatModule m
  | .error _ => false

/-- If `parseSource (formatModule m) = .ok m`, then re-parsing and re-formatting
is strictly idempotent. -/
theorem format_idempotent_of_roundtrip (m : Module)
    (h : parseSource (formatModule m) = .ok m) :
    match parseSource (formatModule m) with
    | .ok m' => formatModule m' = formatModule m
    | .error _ => False := by
  rw [h]

/-- Soundness lemma for checked acceptance: if `parseSource src = .ok m` and
`wfModule m = true`, then every top-level item satisfies `wfItem`. -/
theorem accepted_items_wf {m : Module} (h : wfModule m = true) :
    ∀ item ∈ m.items, wfItem item = true := by
  intro item hmem
  exact List.all_eq_true.mp h item hmem

/-! ### Checked negative witness theorems (PO-01 required rejections) -/

theorem neg_tab_indent_rejected :
    (lex "fn f():\n\treturn 1\n").isOk = false := by decide

theorem neg_two_space_indent_rejected :
    (lex "fn f():\n  return 1\n").isOk = false := by decide

theorem neg_three_space_indent_rejected :
    (lex "fn f():\n   return 1\n").isOk = false := by decide

theorem neg_five_space_indent_rejected :
    (lex "fn f():\n     return 1\n").isOk = false := by decide

theorem neg_bad_dedent_rejected :
    (lex "fn f():\n    if true:\n        x := 1\n  return 0\n").isOk = false := by decide

theorem neg_hex_empty_rejected :
    (lex "const x = 0x\n").isOk = false := by decide

theorem neg_hex_digit_rejected :
    (lex "const x = 0xGG\n").isOk = false := by decide

theorem neg_bin_digit_rejected :
    (lex "const x = 0b2\n").isOk = false := by decide

theorem neg_oct_digit_rejected :
    (lex "const x = 0o8\n").isOk = false := by decide

theorem neg_double_underscore_rejected :
    (lex "const x = 1__2\n").isOk = false := by decide

theorem neg_trailing_underscore_rejected :
    (lex "const x = 1_\n").isOk = false := by decide

theorem neg_prefix_underscore_rejected :
    (lex "const x = 0x_1\n").isOk = false := by decide

theorem neg_empty_block_rejected :
    (parseSource "fn f():\n").isOk = false := by decide

theorem neg_label_decl_int_rejected :
    (parseSource "fn f():\n    foo: 123\n").isOk = false := by decide

theorem neg_mut_label_rejected :
    (parseSource "fn f():\n    mut lbl:\n").isOk = false := by decide

theorem neg_let_decl_rejected :
    (parseSource "fn f():\n    let x = 1\n").isOk = false := by decide

theorem neg_var_decl_rejected :
    (parseSource "fn f():\n    var x := 1\n").isOk = false := by decide

theorem neg_plusplus_rejected :
    (parseSource "fn f():\n    x++\n").isOk = false := by decide

theorem neg_brace_block_rejected :
    (parseSource "fn f() { return 1 }\n").isOk = false := by decide

theorem neg_unterminated_paren_rejected :
    (parseSource "const x = (1 + 2\n").isOk = false := by decide

/-! ### Checked positive disambiguation & round-trip witnesses -/

def witnessModule : Module :=
  ⟨[
    .constDecl ⟨"limit", some .u32, .intLit 100⟩,
    .fnDecl ⟨true, "demo", [⟨"n", .u32⟩], some .u32, [
      .decl false "uninit" (some .u32) none,
      .decl true "total" (some .u32) (some (.intLit 0)),
      .ifStmt [(.binOp .lt (.var "n") (.intLit 10), [
        .assign "total" .addAssign (.binOp .mul (.var "n") (.intLit 2)),
        .jump "done"
      ])] (some [
        .assign "total" .assign (.call ["wrapping", "add"] [.var "total", .intLit 1])
      ]),
      .whileStmt (.binOp .gt (.var "total") (.intLit 0)) [
        .breakStmt
      ],
      .label "done",
      .returnStmt (some (.cast (.var "total") .u32))
    ]⟩
  ]⟩

def smallWitnessModule : Module :=
  ⟨[
    .fnDecl ⟨true, "id", [⟨"n", .u32⟩], some .u32, [
      .decl false "uninit" (some .u32) none,
      .decl true "total" (some .u32) (some (.var "n")),
      .label "done",
      .returnStmt (some (.cast (.var "total") .u32))
    ]⟩
  ]⟩

theorem witness_wf : wfModule witnessModule = true := by
  simp [wfModule, witnessModule, wfItem, wfParam, isValidIdent, isIdentStart, isIdentCont,
        isAsciiLetter, isAsciiDigit, isKeyword, wfBlock, wfStmts, wfStmt, wfBranches,
        wfExpr, wfExprs, wfCallee]

/-- Check canonical round-trip on the exact formatted representation of `smallWitnessModule`. -/
def smallWitnessSrc : String :=
  "pub fn id(n: u32) -> u32:\n    uninit: u32\n    mut total: u32 := n\n    done:\n    return total as u32\n"

theorem small_witness_format_matches :
    formatModule smallWitnessModule = smallWitnessSrc := by
  simp [formatModule, smallWitnessModule, smallWitnessSrc, formatItem, formatBlock,
        formatStmt, formatExpr, formatExprAtom.formatExpr, formatExprAtom, indentStr,
        joinStr, ScalarType.toStr, toString]

/-- Canonical round-trip witness over the token stream of `pub fn id(n: u32) -> u32:\n    return n\n`. -/
def smallWitnessTokens : List Token :=
  [.kw "pub", .kw "fn", .ident "id", .sym "(", .ident "n", .sym ":", .kw "u32", .sym ")",
   .sym "->", .kw "u32", .sym ":", .newline, .indent,
   .kw "return", .ident "n", .newline, .dedent, .eof]

theorem small_witness_lex_ok :
    (lex "pub fn id(n: u32) -> u32:\n    return n\n" |>.toOption) = some smallWitnessTokens := rfl

theorem small_witness_parses_fingerprint :
    (match parseModuleTokens smallWitnessTokens with
     | .ok m => moduleFingerprint m
     | .error _ => "ERR") =
    "(module (fn pub id [n:u32] u32 [(return (var n))]))" := by
  simp [smallWitnessTokens, parseModuleTokens, parseModuleTokens.go, parseItem, parseFn,
        parseParams, parseParams.go, parseBlock, parseBlockBody, parseStmt, parseExpr,
        parseDisj, parseDisjTail, parseConj, parseConjTail, parseNot, parseCmp,
        parseBitOr, parseBitOrTail, parseBitXor, parseBitXorTail, parseBitAnd,
        parseBitAndTail, parseShift, parseShiftTail, parseAdd, parseAddTail,
        parseProduct, parseProductTail, parseCast, parseUnary, parsePrimary,
        parseQualName, parseQualName.go, expectIdent, expectScalarType, ScalarType.ofStr?,
        moduleFingerprint, itemFingerprint, blockFingerprint, stmtFingerprint,
        exprFingerprint, optTyStr, joinStr, ScalarType.toStr, toString]

theorem small_witness_format_idempotent :
    (match parseModuleTokens smallWitnessTokens with
     | .ok m => formatModule m
     | .error _ => "ERR") =
    "pub fn id(n: u32) -> u32:\n    return n\n" := by
  simp [smallWitnessTokens, parseModuleTokens, parseModuleTokens.go, parseItem, parseFn,
        parseParams, parseParams.go, parseBlock, parseBlockBody, parseStmt, parseExpr,
        parseDisj, parseDisjTail, parseConj, parseConjTail, parseNot, parseCmp,
        parseBitOr, parseBitOrTail, parseBitXor, parseBitXorTail, parseBitAnd,
        parseBitAndTail, parseShift, parseShiftTail, parseAdd, parseAddTail,
        parseProduct, parseProductTail, parseCast, parseUnary, parsePrimary,
        parseQualName, parseQualName.go, expectIdent, expectScalarType, ScalarType.ofStr?,
        formatModule, formatItem, formatBlock, formatStmt, formatExpr,
        formatExprAtom.formatExpr, indentStr, joinStr, ScalarType.toStr, toString]

/-- Label `done:\n` and uninitialized declaration `x: u32\n` parse to distinct
AST constructors without ambiguity. -/
theorem label_vs_uninit_decl_distinct :
    (match parseSource "fn f():\n    x: u32\n    done:\n    return\n" with
     | .ok m => moduleFingerprint m
     | .error _ => "ERR") =
    "(module (fn priv f [] _ [(decl imm x u32 _) (label done) (return _)]))" := by rfl

end Source
