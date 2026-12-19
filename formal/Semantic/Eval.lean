/-
  M02 / PO-02: Fuel-bounded deterministic typed source evaluator.
  Strict left-to-right evaluation order with short-circuit `and`/`or`
  skipping RHS traps, and support for intrafunction `jump label`.
-/
import Semantic.Check

namespace Semantic

open Source

abbrev Env := List (BindingId × Val)

def envGet (env : Env) (id : BindingId) : Option Val :=
  (env.find? (fun p => p.1 == id)).map (·.2)

def envSet (env : Env) (id : BindingId) (v : Val) : Env :=
  (id, v) :: env.filter (fun p => p.1 != id)

def widenVal (dst : ScalarType) (v : Val) : Val :=
  match v with
  | .intVal _ n => .intVal dst n
  | other => other

inductive Flow where
  | next
  | doBreak
  | doContinue
  | doReturn (v : Val)
  | doJump (target : String)
  deriving Repr, Inhabited

inductive EvalResult where
  | val (v : Val)
  | trap (r : TrapReason)
  | err (msg : String)
  deriving Repr, DecidableEq, Inhabited

def EvalResult.toOutStr : EvalResult → String
  | .val v => v.toOutStr
  | .trap r => s!"TRAP {r.toStr}"
  | .err m => s!"ERROR {m}"

def assignOpToBinOp? : AssignOp → Option BinOp
  | .addAssign => some .add | .subAssign => some .sub | .mulAssign => some .mul
  | .divAssign => some .div | .remAssign => some .rem
  | .bitAndAssign => some .bitAnd | .bitOrAssign => some .bitOr | .bitXorAssign => some .bitXor
  | .shlAssign => some .shl | .shrAssign => some .shr
  | .assign => none

def skipToLabel (target : String) : List TypedStmt → Option (List TypedStmt)
  | [] => none
  | .label n :: rest => if n == target then some rest else skipToLabel target rest
  | _ :: rest => skipToLabel target rest

def evalArgsAux (evalE : TypedExpr → Env → Except TrapReason Val)
    (env : Env) : List TypedExpr → Except TrapReason (List Val)
  | [] => .ok []
  | a :: rest =>
    match evalE a env with
    | .error t => .error t
    | .ok v =>
      match evalArgsAux evalE env rest with
      | .error t => .error t
      | .ok vs => .ok (v :: vs)

mutual
def evalExpr (m : TypedModule) : Nat → Env → TypedExpr → Except TrapReason Val
  | 0, _, _ => .error .fuelExhausted
  | _ + 1, _, .intLit ty v => .ok (.intVal ty v)
  | _ + 1, _, .boolLit b => .ok (.boolVal b)
  | _ + 1, env, .var id _ =>
    match envGet env id with
    | some v => .ok v
    | none => .error .overflow
  | f + 1, env, .unOp .neg arg ty =>
    match evalExpr m f env arg with
    | .error t => .error t
    | .ok (.intVal _ n) => checkRange ty (-n)
    | .ok _ => .error .overflow
  | f + 1, env, .unOp .bitNot arg ty =>
    match evalExpr m f env arg with
    | .error t => .error t
    | .ok (.intVal _ n) =>
      let w := wrapInt ty n
      let mask : Int := (modulus ty : Int) - 1
      let u := ((w % (modulus ty : Int)) + (modulus ty : Int)) % (modulus ty : Int)
      .ok (.intVal ty (wrapInt ty (mask - u)))
    | .ok _ => .error .overflow
  | f + 1, env, .unOp .logNot arg _ =>
    match evalExpr m f env arg with
    | .error t => .error t
    | .ok (.boolVal b) => .ok (.boolVal (!b))
    | .ok _ => .error .overflow
  | f + 1, env, .binOp .and lhs rhs _ _ =>
    match evalExpr m f env lhs with
    | .error t => .error t
    | .ok (.boolVal false) => .ok (.boolVal false)
    | .ok (.boolVal true) => evalExpr m f env rhs
    | .ok _ => .error .overflow
  | f + 1, env, .binOp .or lhs rhs _ _ =>
    match evalExpr m f env lhs with
    | .error t => .error t
    | .ok (.boolVal true) => .ok (.boolVal true)
    | .ok (.boolVal false) => evalExpr m f env rhs
    | .ok _ => .error .overflow
  | f + 1, env, .binOp .shl lhs rhs opTy _ =>
    match evalExpr m f env lhs with
    | .error t => .error t
    | .ok (.intVal _ a) =>
      match evalExpr m f env rhs with
      | .error t => .error t
      | .ok (.intVal _ k) => evalShift opTy true a k
      | .ok _ => .error .overflow
    | .ok _ => .error .overflow
  | f + 1, env, .binOp .shr lhs rhs opTy _ =>
    match evalExpr m f env lhs with
    | .error t => .error t
    | .ok (.intVal _ a) =>
      match evalExpr m f env rhs with
      | .error t => .error t
      | .ok (.intVal _ k) => evalShift opTy false a k
      | .ok _ => .error .overflow
    | .ok _ => .error .overflow
  | f + 1, env, .binOp op lhs rhs opTy _ =>
    match evalExpr m f env lhs with
    | .error t => .error t
    | .ok (.intVal _ a) =>
      match evalExpr m f env rhs with
      | .error t => .error t
      | .ok (.intVal _ b) => evalCheckedBin opTy op a b
      | .ok _ => .error .overflow
    | .ok _ => .error .overflow
  | f + 1, env, .cast arg dst =>
    match evalExpr m f env arg with
    | .error t => .error t
    | .ok v => evalCast dst v
  | f + 1, env, .wrapCall name lhs rhs ty =>
    match evalExpr m f env lhs with
    | .error t => .error t
    | .ok (.intVal _ a) =>
      match evalExpr m f env rhs with
      | .error t => .error t
      | .ok (.intVal _ b) => evalWrappingBin ty name a b
      | .ok _ => .error .overflow
    | .ok _ => .error .overflow
  | f + 1, env, .call callee args _ =>
    match evalExprList m f env args with
    | .error t => .error t
    | .ok vals =>
      match m.fns.find? (fun fn => fn.name == callee) with
      | none => .error .overflow
      | some fn =>
        let env0 := (fn.params.zip vals).map (fun ((id, ty), v) => (id, widenVal ty v))
        match execFnBody m f env0 fn.body fn.body with
        | .error t => .error t
        | .ok (.doReturn v, _) => .ok v
        | .ok _ => .ok .voidVal

def evalExprList (m : TypedModule) : Nat → Env → List TypedExpr → Except TrapReason (List Val)
  | 0, _, _ => .error .fuelExhausted
  | _ + 1, _, [] => .ok []
  | f + 1, env, a :: rest =>
    match evalExpr m f env a with
    | .error t => .error t
    | .ok v =>
      match evalExprList m f env rest with
      | .error t => .error t
      | .ok vs => .ok (v :: vs)

def execStmt (m : TypedModule) : Nat → Env → TypedStmt → Except TrapReason (Flow × Env)
  | 0, _, _ => .error .fuelExhausted
  | _ + 1, env, .decl _ _ _ none => .ok (.next, env)
  | f + 1, env, .decl id _ ty (some init) =>
    match evalExpr m f env init with
    | .error t => .error t
    | .ok v => .ok (.next, envSet env id (widenVal ty v))
  | f + 1, env, .assign id .assign val ty =>
    match evalExpr m f env val with
    | .error t => .error t
    | .ok v => .ok (.next, envSet env id (widenVal ty v))
  | f + 1, env, .assign id op val ty =>
    match envGet env id with
    | none => .error .overflow
    | some (.intVal _ a) =>
      match evalExpr m f env val with
      | .error t => .error t
      | .ok (.intVal _ b) =>
        let r : Except TrapReason Val :=
          match op with
          | .shlAssign => evalShift ty true a b
          | .shrAssign => evalShift ty false a b
          | _ =>
            match assignOpToBinOp? op with
            | some bop => evalCheckedBin ty bop a b
            | none => .error .overflow
        match r with
        | .error t => .error t
        | .ok nv => .ok (.next, envSet env id (widenVal ty nv))
      | .ok _ => .error .overflow
    | some _ => .error .overflow
  | f + 1, env, .ifStmt branches elseBody =>
    execBranches m f env branches elseBody
  | f + 1, env, .whileStmt cond body =>
    execWhile m f env cond body
  | _ + 1, env, .breakStmt => .ok (.doBreak, env)
  | _ + 1, env, .continueStmt => .ok (.doContinue, env)
  | _ + 1, env, .returnStmt none => .ok (.doReturn .voidVal, env)
  | f + 1, env, .returnStmt (some e) =>
    match evalExpr m f env e with
    | .error t => .error t
    | .ok v => .ok (.doReturn v, env)
  | _ + 1, env, .label _ => .ok (.next, env)
  | _ + 1, env, .jump target => .ok (.doJump target, env)
  | f + 1, env, .callStmt callee args =>
    match evalExprList m f env args with
    | .error t => .error t
    | .ok vals =>
      match m.fns.find? (fun fn => fn.name == callee) with
      | none => .ok (.next, env)
      | some fn =>
        let env0 := (fn.params.zip vals).map (fun ((id, ty), v) => (id, widenVal ty v))
        match execFnBody m f env0 fn.body fn.body with
        | .error t => .error t
        | .ok _ => .ok (.next, env)

def execBranches (m : TypedModule) : Nat → Env →
    List (TypedExpr × List TypedStmt) → Option (List TypedStmt) → Except TrapReason (Flow × Env)
  | 0, _, _, _ => .error .fuelExhausted
  | _ + 1, env, [], none => .ok (.next, env)
  | f + 1, env, [], some eb => execStmts m f env eb
  | f + 1, env, (c, b) :: rest, eb =>
    match evalExpr m f env c with
    | .error t => .error t
    | .ok (.boolVal true) => execStmts m f env b
    | .ok (.boolVal false) => execBranches m f env rest eb
    | .ok _ => .error .overflow

def execWhile (m : TypedModule) : Nat → Env →
    TypedExpr → List TypedStmt → Except TrapReason (Flow × Env)
  | 0, _, _, _ => .error .fuelExhausted
  | f + 1, env, cond, body =>
    match evalExpr m f env cond with
    | .error t => .error t
    | .ok (.boolVal false) => .ok (.next, env)
    | .ok (.boolVal true) =>
      match execStmts m f env body with
      | .error t => .error t
      | .ok (.next, env') => execWhile m f env' cond body
      | .ok (.doContinue, env') => execWhile m f env' cond body
      | .ok (.doBreak, env') => .ok (.next, env')
      | .ok (fl, env') => .ok (fl, env')
    | .ok _ => .error .overflow

def execStmts (m : TypedModule) : Nat → Env →
    List TypedStmt → Except TrapReason (Flow × Env)
  | 0, _, _ => .error .fuelExhausted
  | _ + 1, env, [] => .ok (.next, env)
  | f + 1, env, s :: rest =>
    match execStmt m f env s with
    | .error t => .error t
    | .ok (.next, env') => execStmts m f env' rest
    | .ok (fl, env') => .ok (fl, env')

def execFnBody (m : TypedModule) : Nat → Env →
    List TypedStmt → List TypedStmt → Except TrapReason (Flow × Env)
  | 0, _, _, _ => .error .fuelExhausted
  | _ + 1, env, _, [] => .ok (.next, env)
  | f + 1, env, fullBody, s :: rest =>
    match execStmt m f env s with
    | .error t => .error t
    | .ok (.next, env') => execFnBody m f env' fullBody rest
    | .ok (.doJump target, env') =>
      match skipToLabel target fullBody with
      | some targetStmts => execFnBody m f env' fullBody targetStmts
      | none => .error .overflow
    | .ok (fl, env') => .ok (fl, env')
end

/-- Evaluate a named function in a checked `TypedModule`. -/
def evalFn (m : TypedModule) (fnName : String) (args : List Val) (fuel : Nat := 1000) : EvalResult :=
  match m.fns.find? (fun fn => fn.name == fnName) with
  | none => .err s!"unknown function '{fnName}'"
  | some fn =>
    if fn.params.length != args.length then
      .err s!"arity mismatch calling '{fnName}'"
    else
      let env0 := (fn.params.zip args).map (fun ((id, ty), v) => (id, widenVal ty v))
      match execFnBody m fuel env0 fn.body fn.body with
      | .error t => .trap t
      | .ok (.doReturn v, _) => .val v
      | .ok _ => .val .voidVal

end Semantic
