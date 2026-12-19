/-
  M01 / PO-01: Formal deterministic parser for the frozen M01 subset.
-/
import Source.Lexer

namespace Source

inductive ParseErrorKind where
  | parseBlock
  | parseSyntax
  | parseAmbig
  deriving Repr, DecidableEq, Inhabited

structure ParseError where
  kind : ParseErrorKind
  msg : String
  deriving Repr, DecidableEq, Inhabited

inductive SyntaxError where
  | lex (e : LexError)
  | parse (e : ParseError)
  deriving Repr, DecidableEq, Inhabited

def parseAssignOp? : String → Option AssignOp
  | "=" => some .assign
  | "+=" => some .addAssign | "-=" => some .subAssign | "*=" => some .mulAssign
  | "/=" => some .divAssign | "%=" => some .remAssign
  | "&=" => some .bitAndAssign | "|=" => some .bitOrAssign | "^=" => some .bitXorAssign
  | "<<=" => some .shlAssign | ">>=" => some .shrAssign
  | _ => none

abbrev P (α : Type) := List Token → Except ParseError (α × List Token)

def expectSym (s : String) : P Unit
  | .sym s' :: rest =>
    if s == s' then .ok ((), rest)
    else .error ⟨.parseSyntax, s!"expected '{s}', got '{s'}'"⟩
  | _ => .error ⟨.parseSyntax, s!"expected '{s}'"⟩

def expectKw (s : String) : P Unit
  | .kw s' :: rest =>
    if s == s' then .ok ((), rest)
    else .error ⟨.parseSyntax, s!"expected keyword '{s}', got '{s'}'"⟩
  | _ => .error ⟨.parseSyntax, s!"expected keyword '{s}'"⟩

def expectNewline : P Unit
  | .newline :: rest => .ok ((), rest)
  | _ => .error ⟨.parseSyntax, "expected newline"⟩

def expectIdent : P String
  | .ident name :: rest => .ok (name, rest)
  | _ => .error ⟨.parseSyntax, "expected identifier"⟩

def expectScalarType : P ScalarType
  | .kw s :: rest =>
    match ScalarType.ofStr? s with
    | some ty => .ok (ty, rest)
    | none => .error ⟨.parseAmbig, s!"expected scalar type, got keyword '{s}'"⟩
  | _ => .error ⟨.parseAmbig, "expected scalar type"⟩

/-- Parse a dotted qualified name `a.b.c`. -/
def parseQualName : List Token → Except ParseError (List String × List Token)
  | .ident first :: rest =>
    let rec go (fuel : Nat) (acc : List String) : List Token → Except ParseError (List String × List Token)
      | .sym "." :: .ident seg :: r =>
        match fuel with
        | 0 => .error ⟨.parseSyntax, "qualified name too long"⟩
        | fuel + 1 => go fuel (seg :: acc) r
      | r => .ok (acc.reverse, r)
    go rest.length [first] rest
  | _ => .error ⟨.parseSyntax, "expected identifier"⟩

-- Single-fuel recursive-descent expression parser matching Spec 1.2 precedence.
mutual
def parsePrimary : Nat → P Expr
  | 0, _ => .error ⟨.parseSyntax, "expression nesting limit"⟩
  | _ + 1, .intLit n :: rest => .ok (.intLit n, rest)
  | _ + 1, .kw "true" :: rest => .ok (.boolLit true, rest)
  | _ + 1, .kw "false" :: rest => .ok (.boolLit false, rest)
  | f + 1, .sym "(" :: rest =>
    match parseDisj f rest with
    | .error e => .error e
    | .ok (e, .sym ")" :: r') => .ok (e, r')
    | .ok _ => .error ⟨.parseSyntax, "unterminated '('"⟩
  | f + 1, .ident first :: rest =>
    match parseQualName (.ident first :: rest) with
    | .error e => .error e
    | .ok (segs, .sym "(" :: r') =>
      match parseArgList f r' with
      | .error e => .error e
      | .ok (args, r'') => .ok (.call segs args, r'')
    | .ok ([name], r') => .ok (.var name, r')
    | .ok (_, _) => .error ⟨.parseSyntax, "qualified name requires call arguments"⟩
  | _ + 1, _ => .error ⟨.parseSyntax, "expected expression"⟩

def parseArgList : Nat → P (List Expr)
  | 0, _ => .error ⟨.parseSyntax, "argument nesting limit"⟩
  | _ + 1, .sym ")" :: rest => .ok ([], rest)
  | f + 1, rest =>
    match parseDisj f rest with
    | .error e => .error e
    | .ok (first, r) => parseArgListTail f [first] r

def parseArgListTail : Nat → List Expr → P (List Expr)
  | 0, _, _ => .error ⟨.parseSyntax, "argument list limit"⟩
  | f + 1, acc, .sym "," :: r1 =>
    match parseDisj f r1 with
    | .error e => .error e
    | .ok (arg, r2) => parseArgListTail f (arg :: acc) r2
  | _ + 1, acc, .sym ")" :: r1 => .ok (acc.reverse, r1)
  | _ + 1, _, _ => .error ⟨.parseSyntax, "expected ',' or ')' in call arguments"⟩

def parseUnary : Nat → P Expr
  | 0, _ => .error ⟨.parseSyntax, "unary nesting limit"⟩
  | f + 1, .sym "-" :: rest =>
    match parseUnary f rest with
    | .error e => .error e
    | .ok (e, r) => .ok (.unOp .neg e, r)
  | f + 1, .sym "~" :: rest =>
    match parseUnary f rest with
    | .error e => .error e
    | .ok (e, r) => .ok (.unOp .bitNot e, r)
  | f + 1, rest => parsePrimary f rest

def parseCast : Nat → P Expr
  | 0, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, ts =>
    match parseUnary f ts with
    | .error e => .error e
    | .ok (e, .kw "as" :: r) =>
      match expectScalarType r with
      | .error er => .error er
      | .ok (ty, r') => .ok (.cast e ty, r')
    | .ok (e, r) => .ok (e, r)

def parseProduct : Nat → P Expr
  | 0, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, ts =>
    match parseCast f ts with
    | .error e => .error e
    | .ok (lhs, r) => parseProductTail f lhs r

def parseProductTail : Nat → Expr → P Expr
  | 0, _, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, lhs, .sym "*" :: r =>
    match parseCast f r with
    | .error e => .error e
    | .ok (rhs, r') => parseProductTail f (.binOp .mul lhs rhs) r'
  | f + 1, lhs, .sym "/" :: r =>
    match parseCast f r with
    | .error e => .error e
    | .ok (rhs, r') => parseProductTail f (.binOp .div lhs rhs) r'
  | f + 1, lhs, .sym "%" :: r =>
    match parseCast f r with
    | .error e => .error e
    | .ok (rhs, r') => parseProductTail f (.binOp .rem lhs rhs) r'
  | _ + 1, lhs, r => .ok (lhs, r)

def parseAdd : Nat → P Expr
  | 0, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, ts =>
    match parseProduct f ts with
    | .error e => .error e
    | .ok (lhs, r) => parseAddTail f lhs r

def parseAddTail : Nat → Expr → P Expr
  | 0, _, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, lhs, .sym "+" :: r =>
    match parseProduct f r with
    | .error e => .error e
    | .ok (rhs, r') => parseAddTail f (.binOp .add lhs rhs) r'
  | f + 1, lhs, .sym "-" :: r =>
    match parseProduct f r with
    | .error e => .error e
    | .ok (rhs, r') => parseAddTail f (.binOp .sub lhs rhs) r'
  | _ + 1, lhs, r => .ok (lhs, r)

def parseShift : Nat → P Expr
  | 0, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, ts =>
    match parseAdd f ts with
    | .error e => .error e
    | .ok (lhs, r) => parseShiftTail f lhs r

def parseShiftTail : Nat → Expr → P Expr
  | 0, _, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, lhs, .sym "<<" :: r =>
    match parseAdd f r with
    | .error e => .error e
    | .ok (rhs, r') => parseShiftTail f (.binOp .shl lhs rhs) r'
  | f + 1, lhs, .sym ">>" :: r =>
    match parseAdd f r with
    | .error e => .error e
    | .ok (rhs, r') => parseShiftTail f (.binOp .shr lhs rhs) r'
  | _ + 1, lhs, r => .ok (lhs, r)

def parseBitAnd : Nat → P Expr
  | 0, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, ts =>
    match parseShift f ts with
    | .error e => .error e
    | .ok (lhs, r) => parseBitAndTail f lhs r

def parseBitAndTail : Nat → Expr → P Expr
  | 0, _, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, lhs, .sym "&" :: r =>
    match parseShift f r with
    | .error e => .error e
    | .ok (rhs, r') => parseBitAndTail f (.binOp .bitAnd lhs rhs) r'
  | _ + 1, lhs, r => .ok (lhs, r)

def parseBitXor : Nat → P Expr
  | 0, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, ts =>
    match parseBitAnd f ts with
    | .error e => .error e
    | .ok (lhs, r) => parseBitXorTail f lhs r

def parseBitXorTail : Nat → Expr → P Expr
  | 0, _, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, lhs, .sym "^" :: r =>
    match parseBitAnd f r with
    | .error e => .error e
    | .ok (rhs, r') => parseBitXorTail f (.binOp .bitXor lhs rhs) r'
  | _ + 1, lhs, r => .ok (lhs, r)

def parseBitOr : Nat → P Expr
  | 0, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, ts =>
    match parseBitXor f ts with
    | .error e => .error e
    | .ok (lhs, r) => parseBitOrTail f lhs r

def parseBitOrTail : Nat → Expr → P Expr
  | 0, _, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, lhs, .sym "|" :: r =>
    match parseBitXor f r with
    | .error e => .error e
    | .ok (rhs, r') => parseBitOrTail f (.binOp .bitOr lhs rhs) r'
  | _ + 1, lhs, r => .ok (lhs, r)

def parseCmp : Nat → P Expr
  | 0, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, ts =>
    match parseBitOr f ts with
    | .error e => .error e
    | .ok (lhs, r) =>
      match r with
      | .sym "==" :: r' => parseCmpRhs f .eq lhs r'
      | .sym "!=" :: r' => parseCmpRhs f .ne lhs r'
      | .sym "<" :: r' => parseCmpRhs f .lt lhs r'
      | .sym "<=" :: r' => parseCmpRhs f .le lhs r'
      | .sym ">" :: r' => parseCmpRhs f .gt lhs r'
      | .sym ">=" :: r' => parseCmpRhs f .ge lhs r'
      | _ => .ok (lhs, r)

def parseCmpRhs : Nat → BinOp → Expr → P Expr
  | 0, _, _, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, op, lhs, ts =>
    match parseBitOr f ts with
    | .error e => .error e
    | .ok (rhs, r) => .ok (.binOp op lhs rhs, r)

def parseNot : Nat → P Expr
  | 0, _ => .error ⟨.parseSyntax, "not nesting limit"⟩
  | f + 1, .kw "not" :: rest =>
    match parseNot f rest with
    | .error e => .error e
    | .ok (e, r) => .ok (.unOp .logNot e, r)
  | f + 1, rest => parseCmp f rest

def parseConj : Nat → P Expr
  | 0, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, ts =>
    match parseNot f ts with
    | .error e => .error e
    | .ok (lhs, r) => parseConjTail f lhs r

def parseConjTail : Nat → Expr → P Expr
  | 0, _, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, lhs, .kw "and" :: r =>
    match parseNot f r with
    | .error e => .error e
    | .ok (rhs, r') => parseConjTail f (.binOp .and lhs rhs) r'
  | _ + 1, lhs, r => .ok (lhs, r)

def parseDisj : Nat → P Expr
  | 0, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, ts =>
    match parseConj f ts with
    | .error e => .error e
    | .ok (lhs, r) => parseDisjTail f lhs r

def parseDisjTail : Nat → Expr → P Expr
  | 0, _, _ => .error ⟨.parseSyntax, "expr fuel exhausted"⟩
  | f + 1, lhs, .kw "or" :: r =>
    match parseConj f r with
    | .error e => .error e
    | .ok (rhs, r') => parseDisjTail f (.binOp .or lhs rhs) r'
  | _ + 1, lhs, r => .ok (lhs, r)
end

def parseExpr (ts : List Token) : Except ParseError (Expr × List Token) :=
  parseDisj (ts.length * 16 + 64) ts

/-! ### Statements, blocks, and top-level items -/

mutual
def parseBlock (fuel : Nat) : P (List Stmt)
  | .sym ":" :: .newline :: .indent :: rest =>
    match fuel with
    | 0 => .error ⟨.parseBlock, "block nesting limit"⟩
    | f + 1 => parseBlockBody f [] rest
  | .sym "{" :: _ => .error ⟨.parseSyntax, "brace blocks are forbidden; use ':' and indentation"⟩
  | _ => .error ⟨.parseBlock, "expected ':' followed by indented block"⟩

def parseBlockBody (fuel : Nat) (acc : List Stmt) : P (List Stmt)
  | .dedent :: rest =>
    if acc.isEmpty then .error ⟨.parseBlock, "block must not be empty"⟩
    else .ok (acc.reverse, rest)
  | rest =>
    match fuel with
    | 0 => .error ⟨.parseBlock, "block statement limit"⟩
    | f + 1 =>
      match parseStmt f rest with
      | .error e => .error e
      | .ok (s, r') => parseBlockBody f (s :: acc) r'

def parseStmt (fuel : Nat) : P Stmt
  | .kw "mut" :: .ident name :: .sym ":" :: .newline :: _ =>
    .error ⟨.parseAmbig, s!"'mut' cannot precede label '{name}:'"⟩
  | .kw "mut" :: .ident name :: .sym ":" :: r =>
    match expectScalarType r with
    | .error e => .error e
    | .ok (ty, .sym ":=" :: r') =>
      match parseExpr r' with
      | .error e => .error e
      | .ok (e, .newline :: r'') => .ok (.decl true name (some ty) (some e), r'')
      | .ok _ => .error ⟨.parseSyntax, "expected newline after declaration"⟩
    | .ok (_, _) => .error ⟨.parseAmbig, "mutable declaration requires ':=' initializer"⟩
  | .kw "mut" :: .ident name :: .sym ":=" :: r =>
    match parseExpr r with
    | .error e => .error e
    | .ok (e, .newline :: r') => .ok (.decl true name none (some e), r')
    | .ok _ => .error ⟨.parseSyntax, "expected newline after declaration"⟩
  | .kw "break" :: .newline :: r => .ok (.breakStmt, r)
  | .kw "continue" :: .newline :: r => .ok (.continueStmt, r)
  | .kw "return" :: .newline :: r => .ok (.returnStmt none, r)
  | .kw "return" :: r =>
    match parseExpr r with
    | .error e => .error e
    | .ok (e, .newline :: r') => .ok (.returnStmt (some e), r')
    | .ok _ => .error ⟨.parseSyntax, "expected newline after return"⟩
  | .kw "jump" :: .ident target :: .newline :: r => .ok (.jump target, r)
  | .kw "while" :: r =>
    match fuel with
    | 0 => .error ⟨.parseBlock, "statement nesting limit"⟩
    | f + 1 =>
      match parseExpr r with
      | .error e => .error e
      | .ok (cond, r') =>
        match parseBlock f r' with
        | .error e => .error e
        | .ok (body, r'') => .ok (.whileStmt cond body, r'')
  | .kw "if" :: r =>
    match fuel with
    | 0 => .error ⟨.parseBlock, "statement nesting limit"⟩
    | f + 1 =>
      match parseExpr r with
      | .error e => .error e
      | .ok (cond, r') =>
        match parseBlock f r' with
        | .error e => .error e
        | .ok (body, r'') => parseIfTail f [(cond, body)] r''
  | .ident name :: .sym ":" :: .newline :: r =>
    .ok (.label name, r)
  | .ident name :: .sym ":" :: r =>
    match expectScalarType r with
    | .error e => .error e
    | .ok (ty, .newline :: r') => .ok (.decl false name (some ty) none, r')
    | .ok (ty, .sym ":=" :: r') =>
      match parseExpr r' with
      | .error e => .error e
      | .ok (e, .newline :: r'') => .ok (.decl false name (some ty) (some e), r'')
      | .ok _ => .error ⟨.parseSyntax, "expected newline after declaration"⟩
    | .ok (_, _) => .error ⟨.parseAmbig, "expected newline or ':=' after type annotation"⟩
  | .ident name :: .sym ":=" :: r =>
    match parseExpr r with
    | .error e => .error e
    | .ok (e, .newline :: r') => .ok (.decl false name none (some e), r')
    | .ok _ => .error ⟨.parseSyntax, "expected newline after declaration"⟩
  | .ident name :: .sym opS :: r =>
    match parseAssignOp? opS with
    | some op =>
      match parseExpr r with
      | .error e => .error e
      | .ok (e, .newline :: r') => .ok (.assign name op e, r')
      | .ok _ => .error ⟨.parseSyntax, "expected newline after assignment"⟩
    | none =>
      if opS == "(" || opS == "." then
        match parseQualName (.ident name :: .sym opS :: r) with
        | .error e => .error e
        | .ok (segs, .sym "(" :: r') =>
          match parseArgList (r'.length * 16 + 64) r' with
          | .error e => .error e
          | .ok (args, .newline :: r'') => .ok (.callStmt segs args, r'')
          | .ok _ => .error ⟨.parseSyntax, "expected newline after call statement"⟩
        | .ok _ => .error ⟨.parseSyntax, "expected call arguments"⟩
      else
        .error ⟨.parseSyntax, s!"unexpected operator '{opS}' after identifier '{name}'"⟩
  | .ident "let" :: _ => .error ⟨.parseSyntax, "'let' declarations are forbidden; use ':='"⟩
  | .ident "var" :: _ => .error ⟨.parseSyntax, "'var' declarations are forbidden; use 'mut ... :='"⟩
  | _ => .error ⟨.parseSyntax, "expected statement"⟩

def parseIfTail (fuel : Nat) (branches : List (Expr × List Stmt)) : P Stmt
  | .kw "else" :: .kw "if" :: r =>
    match fuel with
    | 0 => .error ⟨.parseBlock, "else-if nesting limit"⟩
    | f + 1 =>
      match parseExpr r with
      | .error e => .error e
      | .ok (cond, r') =>
        match parseBlock f r' with
        | .error e => .error e
        | .ok (body, r'') => parseIfTail f ((cond, body) :: branches) r''
  | .kw "else" :: r =>
    match fuel with
    | 0 => .error ⟨.parseBlock, "else nesting limit"⟩
    | f + 1 =>
      match parseBlock f r with
      | .error e => .error e
      | .ok (eb, r') => .ok (.ifStmt branches.reverse (some eb), r')
  | r => .ok (.ifStmt branches.reverse none, r)
end

def parseParams : P (List Param)
  | .sym ")" :: rest => .ok ([], rest)
  | rest =>
    match expectIdent rest with
    | .error e => .error e
    | .ok (name, .sym ":" :: r1) =>
      match expectScalarType r1 with
      | .error e => .error e
      | .ok (ty, r2) =>
        let rec go (fuel : Nat) (acc : List Param) : P (List Param)
          | .sym "," :: r =>
            match fuel with
            | 0 => .error ⟨.parseSyntax, "parameter list limit"⟩
            | f + 1 =>
              match expectIdent r with
              | .error e => .error e
              | .ok (n, .sym ":" :: r') =>
                match expectScalarType r' with
                | .error e => .error e
                | .ok (t, r'') => go f (⟨n, t⟩ :: acc) r''
              | .ok _ => .error ⟨.parseSyntax, "expected ':' after parameter name"⟩
          | .sym ")" :: r => .ok (acc.reverse, r)
          | _ => .error ⟨.parseSyntax, "expected ',' or ')' in parameter list"⟩
        go r2.length [⟨name, ty⟩] r2
    | .ok _ => .error ⟨.parseSyntax, "expected ':' after parameter name"⟩

def parseConst : P Item
  | .kw "const" :: rest =>
    match expectIdent rest with
    | .error e => .error e
    | .ok (name, .sym ":" :: r1) =>
      match expectScalarType r1 with
      | .error e => .error e
      | .ok (ty, .sym "=" :: r2) =>
        match parseExpr r2 with
        | .error e => .error e
        | .ok (e, .newline :: r3) => .ok (.constDecl ⟨name, some ty, e⟩, r3)
        | .ok _ => .error ⟨.parseSyntax, "expected newline after const"⟩
      | .ok _ => .error ⟨.parseSyntax, "expected '=' after const type"⟩
    | .ok (name, .sym "=" :: r1) =>
      match parseExpr r1 with
      | .error e => .error e
      | .ok (e, .newline :: r2) => .ok (.constDecl ⟨name, none, e⟩, r2)
      | .ok _ => .error ⟨.parseSyntax, "expected newline after const"⟩
    | .ok _ => .error ⟨.parseSyntax, "expected ':' or '=' after const name"⟩
  | _ => .error ⟨.parseSyntax, "expected 'const'"⟩

def parseFn (isPub : Bool) : P Item
  | .kw "fn" :: rest =>
    match expectIdent rest with
    | .error e => .error e
    | .ok (name, .sym "(" :: r1) =>
      match parseParams r1 with
      | .error e => .error e
      | .ok (params, .sym "->" :: r2) =>
        match expectScalarType r2 with
        | .error e => .error e
        | .ok (retTy, r3) =>
          match parseBlock (r3.length + 4) r3 with
          | .error e => .error e
          | .ok (body, r4) => .ok (.fnDecl ⟨isPub, name, params, some retTy, body⟩, r4)
      | .ok (params, r2) =>
        match parseBlock (r2.length + 4) r2 with
        | .error e => .error e
        | .ok (body, r3) => .ok (.fnDecl ⟨isPub, name, params, none, body⟩, r3)
    | .ok _ => .error ⟨.parseSyntax, "expected '(' after function name"⟩
  | _ => .error ⟨.parseSyntax, "expected 'fn'"⟩

def parseItem : P Item
  | .kw "const" :: rest => parseConst (.kw "const" :: rest)
  | .kw "pub" :: .kw "fn" :: rest => parseFn true (.kw "fn" :: rest)
  | .kw "fn" :: rest => parseFn false (.kw "fn" :: rest)
  | _ => .error ⟨.parseSyntax, "expected top-level 'const' or 'fn'"⟩

def parseModuleTokens (ts : List Token) : Except ParseError Module :=
  let rec go (fuel : Nat) (acc : List Item) : List Token → Except ParseError Module
    | [.eof] => .ok ⟨acc.reverse⟩
    | [] => .ok ⟨acc.reverse⟩
    | toks =>
      match fuel with
      | 0 => .error ⟨.parseSyntax, "module item limit"⟩
      | f + 1 =>
        match parseItem toks with
        | .error e => .error e
        | .ok (item, rest) => go f (item :: acc) rest
  go (ts.length + 1) [] ts

def parseSource (src : String) : Except SyntaxError Module :=
  match lex src with
  | .error e => .error (.lex e)
  | .ok toks =>
    match parseModuleTokens toks with
    | .error e => .error (.parse e)
    | .ok m => .ok m

end Source
