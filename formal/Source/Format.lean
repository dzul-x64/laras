/-
  M01 / PO-01: Canonical formatter emitting 4-space indentation and
  parenthesized sub-expressions where needed for unambiguous round-trip.
-/
import Source.Syntax

namespace Source

def indentStr (level : Nat) : String :=
  String.ofList (List.replicate (level * 4) ' ')

/-- Canonical expression formatter.  Binary and cast expressions are wrapped
in parentheses inside compound expressions to guarantee precedence-preserving
round-trip without ad-hoc precedence hacks. -/
def formatExprAtom : Expr → String
  | .intLit n => toString n
  | .boolLit true => "true"
  | .boolLit false => "false"
  | .var name => name
  | .call callee args =>
    s!"{joinStr "." callee}({joinStr ", " (args.map formatExpr)})"
  | e => s!"({formatExpr e})"

where
  formatExpr : Expr → String
    | .intLit n => toString n
    | .boolLit true => "true"
    | .boolLit false => "false"
    | .var name => name
    | .unOp .neg a => s!"-{formatExprAtom a}"
    | .unOp .bitNot a => s!"~{formatExprAtom a}"
    | .unOp .logNot a => s!"not {formatExprAtom a}"
    | .binOp op l r => s!"{formatExprAtom l} {op.toStr} {formatExprAtom r}"
    | .cast a ty => s!"{formatExprAtom a} as {ty.toStr}"
    | .call callee args =>
      s!"{joinStr "." callee}({joinStr ", " (args.map formatExpr)})"

def formatExpr (e : Expr) : String :=
  formatExprAtom.formatExpr e

mutual
def formatBlock (level : Nat) : List Stmt → String
  | [] => ""
  | s :: rest => formatStmt level s ++ formatBlock level rest

def formatStmt (level : Nat) : Stmt → String
  | .decl isMut name ty init =>
    let ind := indentStr level
    let m := if isMut then "mut " else ""
    let t := match ty with | none => "" | some ty' => s!": {ty'.toStr}"
    let iv := match init with | none => "" | some e => s!" := {formatExpr e}"
    s!"{ind}{m}{name}{t}{iv}\n"
  | .assign name op val =>
    s!"{indentStr level}{name} {op.toStr} {formatExpr val}\n"
  | .ifStmt branches elseBody =>
    let ind := indentStr level
    let bs := match branches with
      | [] => ""
      | (c, b) :: rest =>
        let head := s!"{ind}if {formatExpr c}:\n{formatBlock (level + 1) b}"
        let tail := formatElseIfs level rest
        head ++ tail
    let eb := match elseBody with
      | none => ""
      | some b => s!"{ind}else:\n{formatBlock (level + 1) b}"
    bs ++ eb
  | .whileStmt cond body =>
    s!"{indentStr level}while {formatExpr cond}:\n{formatBlock (level + 1) body}"
  | .breakStmt => s!"{indentStr level}break\n"
  | .continueStmt => s!"{indentStr level}continue\n"
  | .returnStmt none => s!"{indentStr level}return\n"
  | .returnStmt (some e) => s!"{indentStr level}return {formatExpr e}\n"
  | .label name => s!"{indentStr level}{name}:\n"
  | .jump target => s!"{indentStr level}jump {target}\n"
  | .callStmt callee args =>
    s!"{indentStr level}{joinStr "." callee}({joinStr ", " (args.map formatExpr)})\n"

def formatElseIfs (level : Nat) : List (Expr × List Stmt) → String
  | [] => ""
  | (c, b) :: rest =>
    s!"{indentStr level}else if {formatExpr c}:\n{formatBlock (level + 1) b}" ++
      formatElseIfs level rest
end

def formatItem : Item → String
  | .constDecl c =>
    let t := match c.ty with | none => "" | some ty => s!": {ty.toStr}"
    s!"const {c.name}{t} = {formatExpr c.val}\n"
  | .fnDecl f =>
    let p := if f.isPub then "pub " else ""
    let ps := joinStr ", " (f.params.map fun pr => s!"{pr.name}: {pr.ty.toStr}")
    let r := match f.retTy with | none => "" | some ty => s!" -> {ty.toStr}"
    s!"{p}fn {f.name}({ps}){r}:\n{formatBlock 1 f.body}"

def formatModule (m : Module) : String :=
  joinStr "\n" (m.items.map formatItem)

end Source
