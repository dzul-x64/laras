/-
  M01 / PO-01: Frozen core AST, keyword table, well-formedness predicate,
  and deterministic canonical AST fingerprint serializer.
-/
namespace Source

/-- Supported scalar types in the frozen M01 core subset. -/
inductive ScalarType where
  | i8 | i16 | i32 | i64
  | u8 | u16 | u32 | u64
  | bool | void
  deriving Repr, DecidableEq, Inhabited

def ScalarType.toStr : ScalarType → String
  | .i8 => "i8" | .i16 => "i16" | .i32 => "i32" | .i64 => "i64"
  | .u8 => "u8" | .u16 => "u16" | .u32 => "u32" | .u64 => "u64"
  | .bool => "bool" | .void => "void"

def ScalarType.ofStr? : String → Option ScalarType
  | "i8" => some .i8 | "i16" => some .i16 | "i32" => some .i32 | "i64" => some .i64
  | "u8" => some .u8 | "u16" => some .u16 | "u32" => some .u32 | "u64" => some .u64
  | "bool" => some .bool | "void" => some .void
  | _ => none

/-- Unary operators. -/
inductive UnOp where
  | neg
  | bitNot
  | logNot
  deriving Repr, DecidableEq, Inhabited

def UnOp.toStr : UnOp → String
  | .neg => "-"
  | .bitNot => "~"
  | .logNot => "not"

/-- Binary operators ordered in Spec 1.2 precedence. -/
inductive BinOp where
  | or | and
  | eq | ne | lt | le | gt | ge
  | bitOr | bitXor | bitAnd
  | shl | shr
  | add | sub
  | mul | div | rem
  deriving Repr, DecidableEq, Inhabited

def BinOp.toStr : BinOp → String
  | .or => "or" | .and => "and"
  | .eq => "==" | .ne => "!=" | .lt => "<" | .le => "<=" | .gt => ">" | .ge => ">="
  | .bitOr => "|" | .bitXor => "^" | .bitAnd => "&"
  | .shl => "<<" | .shr => ">>"
  | .add => "+" | .sub => "-"
  | .mul => "*" | .div => "/" | .rem => "%"

/-- Assignment and compound assignment operators. -/
inductive AssignOp where
  | assign
  | addAssign | subAssign | mulAssign | divAssign | remAssign
  | bitAndAssign | bitOrAssign | bitXorAssign | shlAssign | shrAssign
  deriving Repr, DecidableEq, Inhabited

def AssignOp.toStr : AssignOp → String
  | .assign => "="
  | .addAssign => "+=" | .subAssign => "-=" | .mulAssign => "*="
  | .divAssign => "/=" | .remAssign => "%="
  | .bitAndAssign => "&=" | .bitOrAssign => "|=" | .bitXorAssign => "^="
  | .shlAssign => "<<=" | .shrAssign => ">>="

/-- Expressions in the frozen M01 subset. -/
inductive Expr where
  | intLit (val : Nat)
  | boolLit (val : Bool)
  | var (name : String)
  | unOp (op : UnOp) (arg : Expr)
  | binOp (op : BinOp) (lhs rhs : Expr)
  | cast (arg : Expr) (ty : ScalarType)
  | call (callee : List String) (args : List Expr)
  deriving Repr, Inhabited

/-- Function parameter. -/
structure Param where
  name : String
  ty : ScalarType
  deriving Repr, DecidableEq, Inhabited

/-- Statements in the frozen M01 subset. -/
inductive Stmt where
  | decl (isMut : Bool) (name : String) (ty : Option ScalarType) (init : Option Expr)
  | assign (name : String) (op : AssignOp) (val : Expr)
  | ifStmt (branches : List (Expr × List Stmt)) (elseBody : Option (List Stmt))
  | whileStmt (cond : Expr) (body : List Stmt)
  | breakStmt
  | continueStmt
  | returnStmt (val : Option Expr)
  | label (name : String)
  | jump (target : String)
  | callStmt (callee : List String) (args : List Expr)
  deriving Repr, Inhabited

/-- Function declaration. -/
structure FnDecl where
  isPub : Bool
  name : String
  params : List Param
  retTy : Option ScalarType
  body : List Stmt
  deriving Repr, Inhabited

/-- Top-level constant declaration. -/
structure ConstDecl where
  name : String
  ty : Option ScalarType
  val : Expr
  deriving Repr, Inhabited

/-- Top-level module item. -/
inductive Item where
  | constDecl (c : ConstDecl)
  | fnDecl (f : FnDecl)
  deriving Repr, Inhabited

/-- Module AST. -/
structure Module where
  items : List Item
  deriving Repr, Inhabited

/-- Reserved keywords (including scalar type names). -/
def isKeyword (s : String) : Bool :=
  s ∈ [
    "const", "pub", "fn", "mut", "if", "else", "while",
    "break", "continue", "return", "jump",
    "and", "or", "not", "as", "true", "false",
    "i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "bool", "void"
  ]

def isAsciiLetter (c : Char) : Bool :=
  ('a' ≤ c && c ≤ 'z') || ('A' ≤ c && c ≤ 'Z')

def isAsciiDigit (c : Char) : Bool :=
  '0' ≤ c && c ≤ '9'

def isIdentStart (c : Char) : Bool :=
  isAsciiLetter c || c == '_'

def isIdentCont (c : Char) : Bool :=
  isAsciiLetter c || isAsciiDigit c || c == '_'

/-- Valid non-keyword ASCII identifier. -/
def isValidIdent (s : String) : Bool :=
  match s.toList with
  | [] => false
  | c :: rest => isIdentStart c && rest.all isIdentCont && !(isKeyword s)

/-- Check that a qualified callee path has at least one valid segment. -/
def wfCallee : List String → Bool
  | [] => false
  | segs => segs.all isValidIdent

-- Well-formedness predicate for expressions (structural recursion).
mutual
def wfExpr : Expr → Bool
  | .intLit _ => true
  | .boolLit _ => true
  | .var name => isValidIdent name
  | .unOp _ arg => wfExpr arg
  | .binOp _ lhs rhs => wfExpr lhs && wfExpr rhs
  | .cast arg _ => wfExpr arg
  | .call callee args => wfCallee callee && wfExprs args

def wfExprs : List Expr → Bool
  | [] => true
  | e :: rest => wfExpr e && wfExprs rest
end

-- Well-formedness predicate for statements (including non-empty blocks).
mutual
def wfBlock : List Stmt → Bool
  | [] => false
  | stmts => wfStmts stmts

def wfStmts : List Stmt → Bool
  | [] => true
  | s :: rest => wfStmt s && wfStmts rest

def wfBranches : List (Expr × List Stmt) → Bool
  | [] => true
  | (c, b) :: rest => wfExpr c && wfBlock b && wfBranches rest

def wfStmt : Stmt → Bool
  | .decl isMut name ty init =>
    isValidIdent name &&
    (match ty, init with
     | some _, some e => wfExpr e
     | none, some e => wfExpr e
     | some _, none => !isMut
     | none, none => false)
  | .assign name _ val => isValidIdent name && wfExpr val
  | .ifStmt branches elseBody =>
    !branches.isEmpty && wfBranches branches &&
    (match elseBody with | none => true | some b => wfBlock b)
  | .whileStmt cond body => wfExpr cond && wfBlock body
  | .breakStmt => true
  | .continueStmt => true
  | .returnStmt none => true
  | .returnStmt (some e) => wfExpr e
  | .label name => isValidIdent name
  | .jump target => isValidIdent target
  | .callStmt callee args => wfCallee callee && wfExprs args
end

def wfParam (p : Param) : Bool :=
  isValidIdent p.name

def wfItem : Item → Bool
  | .constDecl c => isValidIdent c.name && wfExpr c.val
  | .fnDecl f => isValidIdent f.name && f.params.all wfParam && wfBlock f.body

def wfModule (m : Module) : Bool :=
  m.items.all wfItem

/-! ### Canonical AST fingerprint (shared 1-to-1 with Rust frontend) -/

def joinStr (sep : String) : List String → String
  | [] => ""
  | [x] => x
  | x :: rest => x ++ sep ++ joinStr sep rest

def exprFingerprint : Expr → String
  | .intLit n => s!"(int {n})"
  | .boolLit true => "(bool true)"
  | .boolLit false => "(bool false)"
  | .var name => s!"(var {name})"
  | .unOp op a => s!"(un {op.toStr} {exprFingerprint a})"
  | .binOp op l r => s!"(bin {op.toStr} {exprFingerprint l} {exprFingerprint r})"
  | .cast a ty => s!"(cast {exprFingerprint a} {ty.toStr})"
  | .call callee args =>
    let cs := joinStr "." callee
    if args.isEmpty then s!"(call {cs})"
    else s!"(call {cs} {joinStr " " (args.map exprFingerprint)})"

def optTyStr : Option ScalarType → String
  | none => "_"
  | some t => t.toStr

mutual
def branchesFingerprint : List (Expr × List Stmt) → String
  | [] => ""
  | [(c, b)] => s!"(branch {exprFingerprint c} [{blockFingerprint b}])"
  | (c, b) :: rest =>
    s!"(branch {exprFingerprint c} [{blockFingerprint b}]) " ++ branchesFingerprint rest

def stmtFingerprint : Stmt → String
  | .decl isMut name ty init =>
    let m := if isMut then "mut" else "imm"
    let iv := match init with | none => "_" | some e => exprFingerprint e
    s!"(decl {m} {name} {optTyStr ty} {iv})"
  | .assign name op val =>
    s!"(assign {op.toStr} {name} {exprFingerprint val})"
  | .ifStmt branches elseBody =>
    let eb := match elseBody with
      | none => "_"
      | some b => s!"[{blockFingerprint b}]"
    s!"(if [{branchesFingerprint branches}] {eb})"
  | .whileStmt cond body =>
    s!"(while {exprFingerprint cond} [{blockFingerprint body}])"
  | .breakStmt => "(break)"
  | .continueStmt => "(continue)"
  | .returnStmt none => "(return _)"
  | .returnStmt (some e) => s!"(return {exprFingerprint e})"
  | .label name => s!"(label {name})"
  | .jump target => s!"(jump {target})"
  | .callStmt callee args =>
    let cs := joinStr "." callee
    if args.isEmpty then s!"(callstmt {cs})"
    else s!"(callstmt {cs} {joinStr " " (args.map exprFingerprint)})"

def blockFingerprint : List Stmt → String
  | [] => ""
  | [s] => stmtFingerprint s
  | s :: rest => stmtFingerprint s ++ " " ++ blockFingerprint rest
end

def itemFingerprint : Item → String
  | .constDecl c =>
    s!"(const {c.name} {optTyStr c.ty} {exprFingerprint c.val})"
  | .fnDecl f =>
    let p := if f.isPub then "pub" else "priv"
    let ps := joinStr " " (f.params.map fun pr => s!"{pr.name}:{pr.ty.toStr}")
    s!"(fn {p} {f.name} [{ps}] {optTyStr f.retTy} [{blockFingerprint f.body}])"

def moduleFingerprint (m : Module) : String :=
  s!"(module {joinStr " " (m.items.map itemFingerprint)})"

/-- Structural boolean equality on modules via canonical fingerprint. -/
instance : BEq Module where
  beq a b := moduleFingerprint a == moduleFingerprint b

end Source
