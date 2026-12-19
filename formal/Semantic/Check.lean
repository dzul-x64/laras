/-
  M02 / PO-02: Static semantic checker with unique BindingIds, no shadowing,
  contextual integer literal typing, lossless common types, definite
  initialization (including branches, loops, and jumps), immutability,
  loop-only break/continue, void restrictions, and public return checks.
-/
import Semantic.Types

namespace Semantic

open Source

abbrev BindingId := Nat

inductive SemErrorKind where
  | shadow
  | uninitRead
  | immutAssign
  | typeMismatch
  | litRange
  | badControl
  | badJump
  | pubRet
  | voidValue
  deriving Repr, DecidableEq, Inhabited

def SemErrorKind.toStr : SemErrorKind → String
  | .shadow => "SEM_SHADOW"
  | .uninitRead => "SEM_UNINIT_READ"
  | .immutAssign => "SEM_IMMUT_ASSIGN"
  | .typeMismatch => "SEM_TYPE_MISMATCH"
  | .litRange => "SEM_LIT_RANGE"
  | .badControl => "SEM_BAD_CONTROL"
  | .badJump => "SEM_BAD_JUMP"
  | .pubRet => "SEM_PUB_RET"
  | .voidValue => "SEM_VOID_VALUE"

structure SemError where
  kind : SemErrorKind
  msg : String
  deriving Repr, DecidableEq, Inhabited

inductive TypedExpr where
  | intLit (ty : ScalarType) (val : Int)
  | boolLit (val : Bool)
  | var (id : BindingId) (ty : ScalarType)
  | unOp (op : UnOp) (arg : TypedExpr) (ty : ScalarType)
  | binOp (op : BinOp) (lhs rhs : TypedExpr) (opTy resTy : ScalarType)
  | cast (arg : TypedExpr) (dstTy : ScalarType)
  | wrapCall (name : String) (lhs rhs : TypedExpr) (ty : ScalarType)
  | call (callee : String) (args : List TypedExpr) (retTy : ScalarType)
  deriving Repr, Inhabited

def TypedExpr.ty : TypedExpr → ScalarType
  | .intLit t _ => t
  | .boolLit _ => .bool
  | .var _ t => t
  | .unOp _ _ t => t
  | .binOp _ _ _ _ rt => rt
  | .cast _ t => t
  | .wrapCall _ _ _ t => t
  | .call _ _ t => t

inductive TypedStmt where
  | decl (id : BindingId) (isMut : Bool) (ty : ScalarType) (init : Option TypedExpr)
  | assign (id : BindingId) (op : AssignOp) (val : TypedExpr) (ty : ScalarType)
  | ifStmt (branches : List (TypedExpr × List TypedStmt)) (elseBody : Option (List TypedStmt))
  | whileStmt (cond : TypedExpr) (body : List TypedStmt)
  | breakStmt
  | continueStmt
  | returnStmt (val : Option TypedExpr)
  | label (name : String)
  | jump (target : String)
  | callStmt (callee : String) (args : List TypedExpr)
  deriving Repr, Inhabited

structure TypedFn where
  isPub : Bool
  name : String
  params : List (BindingId × ScalarType)
  retTy : ScalarType
  body : List TypedStmt
  deriving Repr, Inhabited

structure TypedConst where
  name : String
  ty : ScalarType
  val : TypedExpr
  deriving Repr, Inhabited

structure TypedModule where
  consts : List TypedConst
  fns : List TypedFn
  deriving Repr, Inhabited

/-- Function signature table entry. -/
structure FnSig where
  name : String
  params : List ScalarType
  retTy : Option ScalarType
  isPub : Bool
  deriving Repr, Inhabited

structure BindingInfo where
  name : String
  id : BindingId
  isMut : Bool
  ty : ScalarType
  deriving Repr, Inhabited

abbrev InitSet := List BindingId

def initContains (s : InitSet) (id : BindingId) : Bool := s.contains id
def initAdd (s : InitSet) (id : BindingId) : InitSet := if s.contains id then s else id :: s
def initIntersect (a b : InitSet) : InitSet := a.filter (fun id => b.contains id)

structure CheckState where
  nextId : BindingId
  scopes : List (List BindingInfo)
  init : InitSet
  reachable : Bool
  inLoop : Bool
  retTy : Option ScalarType
  inferredRet : Option ScalarType
  labelsIn : List (String × InitSet)
  seenLabels : List String
  fnSigs : List FnSig
  consts : List TypedConst

def lookupBinding (scopes : List (List BindingInfo)) (name : String) : Option BindingInfo :=
  match scopes with
  | [] => none
  | sc :: rest =>
    match sc.find? (fun b => b.name == name) with
    | some b => some b
    | none => lookupBinding rest name

def lookupConst (consts : List TypedConst) (name : String) : Option TypedConst :=
  consts.find? (fun c => c.name == name)

def lookupFnSig (sigs : List FnSig) (name : String) : Option FnSig :=
  sigs.find? (fun s => s.name == name)

def recordJumpInit (st : CheckState) (target : String) : CheckState :=
  match st.labelsIn.find? (fun p => p.1 == target) with
  | none => { st with labelsIn := (target, st.init) :: st.labelsIn }
  | some _ =>
    { st with labelsIn := st.labelsIn.map (fun (n, s) =>
        if n == target then (n, initIntersect s st.init) else (n, s)) }

def mergeLabelInit (st : CheckState) (name : String) : CheckState :=
  match st.labelsIn.find? (fun p => p.1 == name) with
  | none => st
  | some (_, incoming) =>
    if st.reachable then { st with init := initIntersect st.init incoming }
    else { st with init := incoming, reachable := true }

mutual
def collectBranchLabels : List (Expr × List Stmt) → List String
  | [] => []
  | (_, body) :: rest => collectLabels body ++ collectBranchLabels rest

def collectLabels : List Stmt → List String
  | [] => []
  | .label n :: rest => n :: collectLabels rest
  | .ifStmt bs eb :: rest =>
    let eLabels := match eb with | none => [] | some b => collectLabels b
    collectBranchLabels bs ++ eLabels ++ collectLabels rest
  | .whileStmt _ body :: rest => collectLabels body ++ collectLabels rest
  | _ :: rest => collectLabels rest
end

def isCmpOp : BinOp → Bool
  | .eq | .ne | .lt | .le | .gt | .ge => true
  | _ => false

def isBoolOp : BinOp → Bool
  | .and | .or => true
  | _ => false

def isShiftOp : BinOp → Bool
  | .shl | .shr => true
  | _ => false

-- Check an expression with an optional contextual expected type.
mutual
def checkExpr (st : CheckState) (expected : Option ScalarType) : Expr → Except SemError TypedExpr
  | .intLit n =>
    let targetTy := match expected with
      | some t => if isIntType t then t else .i64
      | none => .i64
    let v : Int := (n : Int)
    if inRange targetTy v then
      .ok (.intLit targetTy v)
    else
      .error ⟨.litRange, s!"literal {n} out of range for {targetTy.toStr}"⟩
  | .boolLit b => .ok (.boolLit b)
  | .var name =>
    match lookupBinding st.scopes name with
    | some bi =>
      if st.reachable && !(initContains st.init bi.id) then
        .error ⟨.uninitRead, s!"read of potentially uninitialized binding '{name}'"⟩
      else
        .ok (.var bi.id bi.ty)
    | none =>
      match lookupConst st.consts name with
      | some c => .ok c.val
      | none => .error ⟨.typeMismatch, s!"unknown binding '{name}'"⟩
  | .unOp .neg (.intLit n) =>
    let targetTy := match expected with
      | some t => if isIntType t then t else .i64
      | none => .i64
    let v : Int := - (n : Int)
    if inRange targetTy v then
      .ok (.intLit targetTy v)
    else
      .error ⟨.litRange, s!"literal -{n} out of range for {targetTy.toStr}"⟩
  | .unOp .neg arg =>
    match checkExpr st expected arg with
    | .error e => .error e
    | .ok te =>
      if isIntType te.ty then .ok (.unOp .neg te te.ty)
      else .error ⟨.typeMismatch, "unary '-' requires integer operand"⟩
  | .unOp .bitNot arg =>
    match checkExpr st expected arg with
    | .error e => .error e
    | .ok te =>
      if isIntType te.ty then .ok (.unOp .bitNot te te.ty)
      else .error ⟨.typeMismatch, "unary '~' requires integer operand"⟩
  | .unOp .logNot arg =>
    match checkExpr st (some .bool) arg with
    | .error e => .error e
    | .ok te =>
      if te.ty == .bool then .ok (.unOp .logNot te .bool)
      else .error ⟨.typeMismatch, "unary 'not' requires bool operand"⟩
  | .binOp op lhs rhs =>
    if isBoolOp op then
      match checkExpr st (some .bool) lhs, checkExpr st (some .bool) rhs with
      | .ok tl, .ok tr =>
        if tl.ty == .bool && tr.ty == .bool then .ok (.binOp op tl tr .bool .bool)
        else .error ⟨.typeMismatch, s!"'{op.toStr}' requires bool operands"⟩
      | .error e, _ => .error e
      | _, .error e => .error e
    else if isShiftOp op then
      match checkExpr st expected lhs with
      | .error e => .error e
      | .ok tl =>
        if !(isIntType tl.ty) then
          .error ⟨.typeMismatch, "shift LHS must be integer"⟩
        else
          match checkExpr st (some .i64) rhs with
          | .error e => .error e
          | .ok tr =>
            if isIntType tr.ty then .ok (.binOp op tl tr tl.ty tl.ty)
            else .error ⟨.typeMismatch, "shift count must be integer"⟩
    else
      -- Contextual literal propagation between binary operands:
      -- first check whichever operand is not a bare literal if the other is.
      let resPair : Except SemError (TypedExpr × TypedExpr) :=
        match lhs, rhs with
        | .intLit _, .intLit _ =>
          match checkExpr st expected lhs, checkExpr st expected rhs with
          | .ok tl, .ok tr => .ok (tl, tr)
          | .error e, _ => .error e
          | _, .error e => .error e
        | .intLit _, _ =>
          match checkExpr st expected rhs with
          | .error e => .error e
          | .ok tr =>
            match checkExpr st (some tr.ty) lhs with
            | .error e => .error e
            | .ok tl => .ok (tl, tr)
        | _, .intLit _ =>
          match checkExpr st expected lhs with
          | .error e => .error e
          | .ok tl =>
            match checkExpr st (some tl.ty) rhs with
            | .error e => .error e
            | .ok tr => .ok (tl, tr)
        | _, _ =>
          match checkExpr st expected lhs, checkExpr st expected rhs with
          | .ok tl, .ok tr => .ok (tl, tr)
          | .error e, _ => .error e
          | _, .error e => .error e
      match resPair with
      | .error e => .error e
      | .ok (tl, tr) =>
        match commonType tl.ty tr.ty with
        | none =>
          .error ⟨.typeMismatch, s!"no common lossless type for {tl.ty.toStr} and {tr.ty.toStr}"⟩
        | some ct =>
          let resTy := if isCmpOp op then .bool else ct
          .ok (.binOp op tl tr ct resTy)
  | .cast arg dst =>
    match checkExpr st none arg with
    | .error e => .error e
    | .ok te =>
      if isIntType dst && isIntType te.ty then .ok (.cast te dst)
      else if dst == .bool && te.ty == .bool then .ok (.cast te .bool)
      else .error ⟨.typeMismatch, s!"cannot cast {te.ty.toStr} to {dst.toStr}"⟩
  | .call ["wrapping", opName] [a, b] =>
    if opName ∈ ["add", "sub", "mul"] then
      match checkExpr st expected a with
      | .error e => .error e
      | .ok ta =>
        match checkExpr st (some ta.ty) b with
        | .error e => .error e
        | .ok tb =>
          match commonType ta.ty tb.ty with
          | none => .error ⟨.typeMismatch, s!"wrapping.{opName}: incompatible types"⟩
          | some ct => .ok (.wrapCall opName ta tb ct)
    else
      .error ⟨.typeMismatch, s!"unknown wrapping op '{opName}'"⟩
  | .call [name] args =>
    match lookupFnSig st.fnSigs name with
    | none => .error ⟨.typeMismatch, s!"unknown function '{name}'"⟩
    | some sig =>
      if sig.params.length != args.length then
        .error ⟨.typeMismatch, s!"arity mismatch calling '{name}'"⟩
      else
        match checkArgs st sig.params args with
        | .error e => .error e
        | .ok targs =>
          let rt := sig.retTy.getD .void
          .ok (.call name targs rt)
  | .call segs _ =>
    .error ⟨.typeMismatch, s!"unsupported callee '{joinStr "." segs}'"⟩

def checkArgs (st : CheckState) : List ScalarType → List Expr → Except SemError (List TypedExpr)
  | [], [] => .ok []
  | ty :: ts, a :: rest =>
    match checkExpr st (some ty) a with
    | .error e => .error e
    | .ok ta =>
      if canWiden ta.ty ty then
        match checkArgs st ts rest with
        | .error e => .error e
        | .ok trest => .ok (ta :: trest)
      else
        .error ⟨.typeMismatch, s!"argument type {ta.ty.toStr} cannot widen to {ty.toStr}"⟩
  | _, _ => .error ⟨.typeMismatch, "argument count mismatch"⟩
end

-- Check a block in a fresh child scope, enforcing no shadowing of active parents.
mutual
def checkBlock (st : CheckState) (stmts : List Stmt) : Except SemError (List TypedStmt × CheckState) :=
  let st' := { st with scopes := [] :: st.scopes }
  match checkStmts st' stmts with
  | .error e => .error e
  | .ok (tstmts, stOut) =>
    let popped := { stOut with scopes := stOut.scopes.tailD [] }
    .ok (tstmts, popped)

def checkStmts (st : CheckState) : List Stmt → Except SemError (List TypedStmt × CheckState)
  | [] => .ok ([], st)
  | s :: rest =>
    match checkStmt st s with
    | .error e => .error e
    | .ok (ts, st1) =>
      match checkStmts st1 rest with
      | .error e => .error e
      | .ok (trest, st2) => .ok (ts :: trest, st2)

def checkBranches (st : CheckState) (baseInit : InitSet) :
    List (Expr × List Stmt) → Except SemError (List (TypedExpr × List TypedStmt) × InitSet × Bool × CheckState)
  | [] => .ok ([], baseInit, false, st)
  | [(c, b)] =>
    match checkExpr { st with init := baseInit, reachable := true } (some .bool) c with
    | .error e => .error e
    | .ok tc =>
      if tc.ty != .bool then .error ⟨.typeMismatch, "if condition must be bool"⟩
      else
        match checkBlock { st with init := baseInit, reachable := true } b with
        | .error e => .error e
        | .ok (tb, stB) =>
          .ok ([(tc, tb)], stB.init, stB.reachable, stB)
  | (c, b) :: rest =>
    match checkExpr { st with init := baseInit, reachable := true } (some .bool) c with
    | .error e => .error e
    | .ok tc =>
      if tc.ty != .bool then .error ⟨.typeMismatch, "if condition must be bool"⟩
      else
        match checkBlock { st with init := baseInit, reachable := true } b with
        | .error e => .error e
        | .ok (tb, stB) =>
          match checkBranches stB baseInit rest with
          | .error e => .error e
          | .ok (trest, rInit, rReach, stR) =>
            let mergedInit :=
              if stB.reachable && rReach then initIntersect stB.init rInit
              else if stB.reachable then stB.init
              else rInit
            .ok ((tc, tb) :: trest, mergedInit, stB.reachable || rReach, stR)

def checkStmt (st : CheckState) : Stmt → Except SemError (TypedStmt × CheckState)
  | .decl isMut name tyOpt initOpt =>
    -- Disallow shadowing any active binding in current or parent scopes.
    match lookupBinding st.scopes name with
    | some _ => .error ⟨.shadow, s!"binding '{name}' shadows active parent binding"⟩
    | none =>
      match tyOpt with
      | some .void => .error ⟨.voidValue, s!"binding '{name}' cannot have type void"⟩
      | _ =>
        let id := st.nextId
        match initOpt with
        | none =>
          match tyOpt with
          | none => .error ⟨.typeMismatch, s!"uninitialized binding '{name}' requires type"⟩
          | some ty =>
            let bi : BindingInfo := ⟨name, id, isMut, ty⟩
            let scopes' := match st.scopes with
              | sc :: rest => (bi :: sc) :: rest
              | [] => [[bi]]
            .ok (.decl id isMut ty none, { st with nextId := id + 1, scopes := scopes' })
        | some e =>
          match checkExpr st tyOpt e with
          | .error er => .error er
          | .ok te =>
            if te.ty == .void then .error ⟨.voidValue, s!"binding '{name}' cannot be initialized with void"⟩
            else
              let finalTy := match tyOpt with
                | some t => if canWiden te.ty t then some t else none
                | none => some te.ty
              match finalTy with
              | none => .error ⟨.typeMismatch, s!"cannot assign {te.ty.toStr} to {name}"⟩
              | some fty =>
                let bi : BindingInfo := ⟨name, id, isMut, fty⟩
                let scopes' := match st.scopes with
                  | sc :: rest => (bi :: sc) :: rest
                  | [] => [[bi]]
                let init' := initAdd st.init id
                .ok (.decl id isMut fty (some te),
                     { st with nextId := id + 1, scopes := scopes', init := init' })
  | .assign name op val =>
    match lookupBinding st.scopes name with
    | none => .error ⟨.typeMismatch, s!"unknown binding '{name}'"⟩
    | some bi =>
      let alreadyInit := initContains st.init bi.id
      if op == .assign then
        if !bi.isMut && alreadyInit then
          .error ⟨.immutAssign, s!"cannot reassign immutable binding '{name}'"⟩
        else
          match checkExpr st (some bi.ty) val with
          | .error e => .error e
          | .ok tv =>
            if canWiden tv.ty bi.ty then
              .ok (.assign bi.id op tv bi.ty, { st with init := initAdd st.init bi.id })
            else
              .error ⟨.typeMismatch, s!"cannot assign {tv.ty.toStr} to '{name}' of type {bi.ty.toStr}"⟩
      else
        if !bi.isMut then
          .error ⟨.immutAssign, s!"compound assign on immutable binding '{name}'"⟩
        else if st.reachable && !alreadyInit then
          .error ⟨.uninitRead, s!"compound assign reads uninitialized '{name}'"⟩
        else
          match checkExpr st (some bi.ty) val with
          | .error e => .error e
          | .ok tv =>
            if isIntType bi.ty && isIntType tv.ty && canWiden tv.ty bi.ty then
              .ok (.assign bi.id op tv bi.ty, st)
            else
              .error ⟨.typeMismatch, s!"invalid compound assignment to '{name}'"⟩
  | .ifStmt branches elseBody =>
    let baseInit := st.init
    match checkBranches st baseInit branches with
    | .error e => .error e
    | .ok (tbranches, bInit, bReach, st1) =>
      match elseBody with
      | none =>
        -- Without `else`, the fallthrough path keeps `baseInit`.
        let merged := if bReach then initIntersect bInit baseInit else baseInit
        .ok (.ifStmt tbranches none, { st1 with init := merged, reachable := true })
      | some eb =>
        match checkBlock { st1 with init := baseInit, reachable := true } eb with
        | .error e => .error e
        | .ok (teb, stE) =>
          let merged :=
            if bReach && stE.reachable then initIntersect bInit stE.init
            else if bReach then bInit
            else if stE.reachable then stE.init
            else baseInit
          .ok (.ifStmt tbranches (some teb),
               { stE with init := merged, reachable := bReach || stE.reachable })
  | .whileStmt cond body =>
    match checkExpr st (some .bool) cond with
    | .error e => .error e
    | .ok tc =>
      if tc.ty != .bool then .error ⟨.typeMismatch, "while condition must be bool"⟩
      else
        -- A loop body may execute 0 times, so after the loop we preserve `st.init`.
        let preInit := st.init
        match checkBlock { st with inLoop := true } body with
        | .error e => .error e
        | .ok (tb, stB) =>
          .ok (.whileStmt tc tb, { stB with init := preInit, inLoop := st.inLoop, reachable := true })
  | .breakStmt =>
    if !st.inLoop then .error ⟨.badControl, "'break' outside of loop"⟩
    else .ok (.breakStmt, { st with reachable := false })
  | .continueStmt =>
    if !st.inLoop then .error ⟨.badControl, "'continue' outside of loop"⟩
    else .ok (.continueStmt, { st with reachable := false })
  | .returnStmt none =>
    match st.retTy with
    | some .void | none =>
      .ok (.returnStmt none, { st with reachable := false, inferredRet := some .void })
    | some t => .error ⟨.typeMismatch, s!"missing return value for type {t.toStr}"⟩
  | .returnStmt (some e) =>
    match checkExpr st st.retTy e with
    | .error er => .error er
    | .ok te =>
      match st.retTy with
      | some rt =>
        if canWiden te.ty rt then
          .ok (.returnStmt (some te), { st with reachable := false })
        else
          .error ⟨.typeMismatch, s!"return type {te.ty.toStr} cannot widen to {rt.toStr}"⟩
      | none =>
        let newInf := match st.inferredRet with
          | none => some te.ty
          | some prev => commonType prev te.ty
        match newInf with
        | none => .error ⟨.typeMismatch, "inconsistent inferred return types"⟩
        | some rt =>
          .ok (.returnStmt (some te), { st with reachable := false, inferredRet := some rt })
  | .label name =>
    let st' := mergeLabelInit st name
    .ok (.label name, st')
  | .jump target =>
    if !(st.seenLabels.contains target) then
      .error ⟨.badJump, s!"unknown jump target '{target}'"⟩
    else
      let st' := recordJumpInit st target
      .ok (.jump target, { st' with reachable := false })
  | .callStmt callee args =>
    match checkExpr st none (.call callee args) with
    | .error e => .error e
    | .ok (.wrapCall n a b _ty) => .ok (.callStmt s!"wrapping.{n}" [a, b], st)
    | .ok (.call name targs _) => .ok (.callStmt name targs, st)
    | .ok _ => .error ⟨.typeMismatch, "invalid call statement"⟩
end

/-- Check a single function declaration. -/
def checkFn (sigs : List FnSig) (consts : List TypedConst) (f : FnDecl) :
    Except SemError TypedFn := do
  if f.isPub && f.retTy.isNone then
    throw ⟨.pubRet, s!"public function '{f.name}' requires explicit return type"⟩
  let mut nextId : BindingId := 0
  let mut paramScope : List BindingInfo := []
  let mut initSet : InitSet := []
  let mut tparams : List (BindingId × ScalarType) := []
  for p in f.params do
    if p.ty == .void then
      throw ⟨.voidValue, s!"parameter '{p.name}' cannot have type void"⟩
    if paramScope.any (fun b => b.name == p.name) then
      throw ⟨.shadow, s!"duplicate parameter '{p.name}'"⟩
    paramScope := ⟨p.name, nextId, false, p.ty⟩ :: paramScope
    initSet := nextId :: initSet
    tparams := tparams ++ [(nextId, p.ty)]
    nextId := nextId + 1
  let labels := collectLabels f.body
  let st0 : CheckState := {
    nextId := nextId
    scopes := [paramScope]
    init := initSet
    reachable := true
    inLoop := false
    retTy := f.retTy
    inferredRet := f.retTy
    labelsIn := []
    seenLabels := labels
    fnSigs := sigs
    consts := consts
  }
  let (tbody, stEnd) ← checkStmts st0 f.body
  let finalRet := f.retTy.getD (stEnd.inferredRet.getD .void)
  pure { isPub := f.isPub, name := f.name, params := tparams, retTy := finalRet, body := tbody }

/-- Type-check a complete M01 AST module into a resolved `TypedModule`. -/
def checkModule (m : Module) : Except SemError TypedModule := do
  let mut consts : List TypedConst := []
  let mut fnDecls : List FnDecl := []
  for item in m.items do
    match item with
    | .constDecl c =>
      let st0 : CheckState := {
        nextId := 0, scopes := [], init := [], reachable := true, inLoop := false,
        retTy := none, inferredRet := none, labelsIn := [], seenLabels := [],
        fnSigs := [], consts := consts
      }
      let tv ← checkExpr st0 c.ty c.val
      let fty := c.ty.getD tv.ty
      consts := consts ++ [⟨c.name, fty, tv⟩]
    | .fnDecl f =>
      fnDecls := fnDecls ++ [f]
  let sigs := fnDecls.map fun f =>
    ⟨f.name, f.params.map (·.ty), f.retTy, f.isPub⟩
  let mut tfns : List TypedFn := []
  let mut curSigs := sigs
  for f in fnDecls do
    let tf ← checkFn curSigs consts f
    tfns := tfns ++ [tf]
    -- Record inferred return type for subsequent callers.
    curSigs := curSigs.map fun s =>
      if s.name == tf.name then { s with retTy := some tf.retTy } else s
  pure { consts := consts, fns := tfns }

end Semantic
