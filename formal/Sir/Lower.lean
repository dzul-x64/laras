/-
  M03 / PO-03: Deterministic lowering from typed AST (`TypedModule`) to typed
  semantic CFG IR (`SirModule`) with explicit failure edges and short-circuit
  control-flow diamonds.
-/
import Sir.Ir

namespace Sir

open Source Semantic

structure LowerState where
  nextBb : BlockId
  nextSlot : SlotId
  nextOrig : OriginId
  slotTypes : List (SlotId × ScalarType)
  blocks : List SirBlock
  curBb : BlockId
  curInstrs : List SirInstr
  terminated : Bool
  labelBbs : List (String × BlockId)
  loopTargets : List (BlockId × BlockId) -- (continueBb, breakBb)

def LowerState.freshSlot (st : LowerState) (ty : ScalarType) : SlotId × LowerState :=
  let id := st.nextSlot
  (id, { st with nextSlot := id + 1, slotTypes := st.slotTypes ++ [(id, ty)] })

def LowerState.freshBb (st : LowerState) : BlockId × LowerState :=
  let id := st.nextBb
  (id, { st with nextBb := id + 1 })

def LowerState.freshOrig (st : LowerState) : OriginId × LowerState :=
  let id := st.nextOrig
  (id, { st with nextOrig := id + 1 })

def LowerState.emit (st : LowerState) (i : SirInstr) : LowerState :=
  if st.terminated then st
  else { st with curInstrs := st.curInstrs ++ [i] }

def LowerState.seal (st : LowerState) (term : SirTerm) : LowerState :=
  if st.terminated then st
  else
    let blk : SirBlock := ⟨st.curBb, st.curInstrs, term⟩
    { st with blocks := st.blocks ++ [blk], curInstrs := [], terminated := true }

def LowerState.switchTo (st : LowerState) (bb : BlockId) : LowerState :=
  { st with curBb := bb, curInstrs := [], terminated := false }

def LowerState.addTrapBlock (st : LowerState) (reason : TrapReason) (orig : OriginId) :
    BlockId × LowerState :=
  let (tb, st1) := st.freshBb
  let blk : SirBlock := ⟨tb, [], .trap reason orig⟩
  (tb, { st1 with blocks := st1.blocks ++ [blk] })

def isTrappingBin : BinOp → Bool
  | .add | .sub | .mul | .div | .rem | .shl | .shr => true
  | _ => false

def defaultTrapForOp : BinOp → TrapReason
  | .div | .rem => .divByZero
  | .shl | .shr => .shiftOutOfRange
  | _ => .overflow

mutual
def collectTypedBranchLabels : List (TypedExpr × List TypedStmt) → List String
  | [] => []
  | (_, b) :: rest => collectTypedLabels b ++ collectTypedBranchLabels rest

def collectTypedLabels : List TypedStmt → List String
  | [] => []
  | .label n :: rest => n :: collectTypedLabels rest
  | .ifStmt bs eb :: rest =>
    let eLabs := match eb with | none => [] | some b => collectTypedLabels b
    collectTypedBranchLabels bs ++ eLabs ++ collectTypedLabels rest
  | .whileStmt _ body :: rest => collectTypedLabels body ++ collectTypedLabels rest
  | _ :: rest => collectTypedLabels rest
end

def assignLabelBbs (st : LowerState) : List String → LowerState
  | [] => st
  | n :: rest =>
    let (bb, st1) := st.freshBb
    assignLabelBbs { st1 with labelBbs := st1.labelBbs ++ [(n, bb)] } rest

def lookupLabelBb (st : LowerState) (name : String) : Option BlockId :=
  (st.labelBbs.find? (fun p => p.1 == name)).map (·.2)

def emitWidenIfNeeded (st : LowerState) (src : SlotId) (srcTy dstTy : ScalarType) (orig : OriginId) :
    SlotId × LowerState :=
  if srcTy == dstTy then (src, st)
  else
    let (dst, st1) := st.freshSlot dstTy
    (dst, st1.emit (.copy dst src orig))

mutual
def lowerExpr (st : LowerState) : TypedExpr → SlotId × LowerState
  | .intLit ty v =>
    let (d, st1) := st.freshSlot ty
    let (o, st2) := st1.freshOrig
    (d, st2.emit (.constInt d ty v o))
  | .boolLit v =>
    let (d, st1) := st.freshSlot .bool
    let (o, st2) := st1.freshOrig
    (d, st2.emit (.constBool d v o))
  | .var id _ => (id, st)
  | .unOp .neg arg ty =>
    let (s, st1) := lowerExpr st arg
    let (d, st2) := st1.freshSlot ty
    let (o, st3) := st2.freshOrig
    let (tb, st4) := st3.addTrapBlock .overflow o
    let (okBb, st5) := st4.freshBb
    let st6 := st5.seal (.checkedNeg d s ty okBb tb o)
    (d, st6.switchTo okBb)
  | .unOp .bitNot arg ty =>
    let (s, st1) := lowerExpr st arg
    let (d, st2) := st1.freshSlot ty
    let (o, st3) := st2.freshOrig
    (d, st3.emit (.bitNot d s ty o))
  | .unOp .logNot arg _ =>
    let (s, st1) := lowerExpr st arg
    let (d, st2) := st1.freshSlot .bool
    let (o, st3) := st2.freshOrig
    (d, st3.emit (.logNot d s o))
  | .binOp .and lhs rhs _ _ =>
    let (res, st0) := st.freshSlot .bool
    let (lSlot, st1) := lowerExpr st0 lhs
    let (o, st2) := st1.freshOrig
    let (rhsBb, st3) := st2.freshBb
    let (falseBb, st4) := st3.freshBb
    let (joinBb, st5) := st4.freshBb
    let st6 := st5.seal (.branch lSlot rhsBb falseBb o)
    let st7 := st6.switchTo falseBb
    let st8 := (st7.emit (.constBool res false o)).seal (.goto joinBb o)
    let st9 := st8.switchTo rhsBb
    let (rSlot, st10) := lowerExpr st9 rhs
    let st11 := (st10.emit (.copy res rSlot o)).seal (.goto joinBb o)
    (res, st11.switchTo joinBb)
  | .binOp .or lhs rhs _ _ =>
    let (res, st0) := st.freshSlot .bool
    let (lSlot, st1) := lowerExpr st0 lhs
    let (o, st2) := st1.freshOrig
    let (rhsBb, st3) := st2.freshBb
    let (trueBb, st4) := st3.freshBb
    let (joinBb, st5) := st4.freshBb
    let st6 := st5.seal (.branch lSlot trueBb rhsBb o)
    let st7 := st6.switchTo trueBb
    let st8 := (st7.emit (.constBool res true o)).seal (.goto joinBb o)
    let st9 := st8.switchTo rhsBb
    let (rSlot, st10) := lowerExpr st9 rhs
    let st11 := (st10.emit (.copy res rSlot o)).seal (.goto joinBb o)
    (res, st11.switchTo joinBb)
  | .binOp op lhs rhs opTy resTy =>
    -- Strict left-to-right operand evaluation.
    let (lRaw, st1) := lowerExpr st lhs
    let (o, st2) := st1.freshOrig
    let (lSlot, st3) := emitWidenIfNeeded st2 lRaw lhs.ty opTy o
    let (rRaw, st4) := lowerExpr st3 rhs
    let (rSlot, st5) :=
      if isShiftOp op then (rRaw, st4)
      else emitWidenIfNeeded st4 rRaw rhs.ty opTy o
    let (d, st6) := st5.freshSlot resTy
    if isTrappingBin op then
      let (tb, st7) := st6.addTrapBlock (defaultTrapForOp op) o
      let (okBb, st8) := st7.freshBb
      let st9 := st8.seal (.checkedBin d op lSlot rSlot opTy okBb tb o)
      (d, st9.switchTo okBb)
    else
      (d, st6.emit (.pureBin d op lSlot rSlot opTy o))
  | .cast arg dstTy =>
    let (s, st1) := lowerExpr st arg
    let (d, st2) := st1.freshSlot dstTy
    let (o, st3) := st2.freshOrig
    let (tb, st4) := st3.addTrapBlock .convOverflow o
    let (okBb, st5) := st4.freshBb
    let st6 := st5.seal (.checkedCast d s dstTy okBb tb o)
    (d, st6.switchTo okBb)
  | .wrapCall opName lhs rhs ty =>
    let (lRaw, st1) := lowerExpr st lhs
    let (o, st2) := st1.freshOrig
    let (lSlot, st3) := emitWidenIfNeeded st2 lRaw lhs.ty ty o
    let (rRaw, st4) := lowerExpr st3 rhs
    let (rSlot, st5) := emitWidenIfNeeded st4 rRaw rhs.ty ty o
    let (d, st6) := st5.freshSlot ty
    (d, st6.emit (.wrapBin d opName lSlot rSlot ty o))
  | .call callee args retTy =>
    let (argSlots, st1) := lowerExprList st args
    let (o, st2) := st1.freshOrig
    if retTy == .void then
      let (d, st3) := st2.freshSlot .void
      (d, st3.emit (.call none callee argSlots o))
    else
      let (d, st3) := st2.freshSlot retTy
      (d, st3.emit (.call (some d) callee argSlots o))

def lowerExprList (st : LowerState) : List TypedExpr → List SlotId × LowerState
  | [] => ([], st)
  | a :: rest =>
    let (s, st1) := lowerExpr st a
    let (ss, st2) := lowerExprList st1 rest
    (s :: ss, st2)
end

mutual
def lowerStmt (st : LowerState) (s : TypedStmt) : LowerState :=
  match s with
  | .decl _ _ _ none => st
  | .decl id _ _ty (some init) =>
    if st.terminated then st
    else
      let (s, st1) := lowerExpr st init
      let (o, st2) := st1.freshOrig
      st2.emit (.copy id s o)
  | .assign id .assign val _ =>
    if st.terminated then st
    else
      let (s, st1) := lowerExpr st val
      let (o, st2) := st1.freshOrig
      st2.emit (.copy id s o)
  | .assign id op val ty =>
    if st.terminated then st
    else
      let (rSlot, st1) := lowerExpr st val
      let (o, st2) := st1.freshOrig
      let bop : BinOp := match op with
        | .addAssign => .add | .subAssign => .sub | .mulAssign => .mul
        | .divAssign => .div | .remAssign => .rem
        | .bitAndAssign => .bitAnd | .bitOrAssign => .bitOr | .bitXorAssign => .bitXor
        | .shlAssign => .shl | .shrAssign => .shr
        | .assign => .add
      if isTrappingBin bop then
        let (tmp, st3) := st2.freshSlot ty
        let (tb, st4) := st3.addTrapBlock (defaultTrapForOp bop) o
        let (okBb, st5) := st4.freshBb
        let st6 := st5.seal (.checkedBin tmp bop id rSlot ty okBb tb o)
        (st6.switchTo okBb).emit (.copy id tmp o)
      else
        let (tmp, st3) := st2.freshSlot ty
        (st3.emit (.pureBin tmp bop id rSlot ty o)).emit (.copy id tmp o)
  | .ifStmt branches elseBody =>
    if st.terminated then st
    else
      let (joinBb, st0) := st.freshBb
      let st1 := lowerIfBranches st0 joinBb branches elseBody
      st1.switchTo joinBb
  | .whileStmt cond body =>
    if st.terminated then st
    else
      let (condBb, st0) := st.freshBb
      let (bodyBb, st1) := st0.freshBb
      let (exitBb, st2) := st1.freshBb
      let (o, st3) := st2.freshOrig
      let st4 := (st3.seal (.goto condBb o)).switchTo condBb
      let (cSlot, st5) := lowerExpr st4 cond
      let st6 := st5.seal (.branch cSlot bodyBb exitBb o)
      let st7 := { st6.switchTo bodyBb with loopTargets := (condBb, exitBb) :: st6.loopTargets }
      let st8 := lowerStmts st7 body
      let st9 := if st8.terminated then st8 else st8.seal (.goto condBb o)
      { st9.switchTo exitBb with loopTargets := st6.loopTargets }
  | .breakStmt =>
    if st.terminated then st
    else
      let (o, st1) := st.freshOrig
      match st1.loopTargets with
      | (_, exitBb) :: _ => st1.seal (.goto exitBb o)
      | [] => st1
  | .continueStmt =>
    if st.terminated then st
    else
      let (o, st1) := st.freshOrig
      match st1.loopTargets with
      | (condBb, _) :: _ => st1.seal (.goto condBb o)
      | [] => st1
  | .returnStmt none =>
    if st.terminated then st
    else
      let (o, st1) := st.freshOrig
      st1.seal (.ret none o)
  | .returnStmt (some e) =>
    if st.terminated then st
    else
      let (s, st1) := lowerExpr st e
      let (o, st2) := st1.freshOrig
      st2.seal (.ret (some s) o)
  | .label name =>
    match lookupLabelBb st name with
    | none => st
    | some bb =>
      let (o, st1) := st.freshOrig
      let st2 := if st1.terminated then st1 else st1.seal (.goto bb o)
      st2.switchTo bb
  | .jump target =>
    if st.terminated then st
    else
      match lookupLabelBb st target with
      | none => st
      | some bb =>
        let (o, st1) := st.freshOrig
        st1.seal (.goto bb o)
  | .callStmt callee args =>
    if st.terminated then st
    else
      let (argSlots, st1) := lowerExprList st args
      let (o, st2) := st1.freshOrig
      st2.emit (.call none callee argSlots o)
termination_by sizeOf s

def lowerStmts (st : LowerState) (ss : List TypedStmt) : LowerState :=
  match ss with
  | [] => st
  | s :: rest => lowerStmts (lowerStmt st s) rest
termination_by sizeOf ss

def lowerIfBranches (st : LowerState) (joinBb : BlockId)
    (bs : List (TypedExpr × List TypedStmt)) (eb : Option (List TypedStmt)) : LowerState :=
  match bs, eb with
  | [], none =>
    let (o, st1) := st.freshOrig
    if st1.terminated then st1 else st1.seal (.goto joinBb o)
  | [], some eb' =>
    let st1 := lowerStmts st eb'
    let (o, st2) := st1.freshOrig
    if st2.terminated then st2 else st2.seal (.goto joinBb o)
  | (c, b) :: rest, eb' =>
    let (cSlot, st1) := lowerExpr st c
    let (o, st2) := st1.freshOrig
    let (thenBb, st3) := st2.freshBb
    let (elseBb, st4) := st3.freshBb
    let st5 := st4.seal (.branch cSlot thenBb elseBb o)
    let st6 := lowerStmts (st5.switchTo thenBb) b
    let st7 := if st6.terminated then st6 else st6.seal (.goto joinBb o)
    lowerIfBranches (st7.switchTo elseBb) joinBb rest eb'
termination_by sizeOf bs + sizeOf eb
end

mutual
def maxSlotInBranches : List (TypedExpr × List TypedStmt) → SlotId
  | [] => 0
  | (_, b) :: rest => max (maxSlotInStmts b) (maxSlotInBranches rest)

def maxSlotInStmts : List TypedStmt → SlotId
  | [] => 0
  | .decl id _ _ _ :: rest => max (id + 1) (maxSlotInStmts rest)
  | .ifStmt bs eb :: rest =>
    let em := match eb with | none => 0 | some b => maxSlotInStmts b
    max (max (maxSlotInBranches bs) em) (maxSlotInStmts rest)
  | .whileStmt _ body :: rest => max (maxSlotInStmts body) (maxSlotInStmts rest)
  | _ :: rest => maxSlotInStmts rest
end

mutual
def collectBranchDeclSlotTypes : List (TypedExpr × List TypedStmt) → List (SlotId × ScalarType)
  | [] => []
  | (_, b) :: rest => collectDeclSlotTypes b ++ collectBranchDeclSlotTypes rest

def collectDeclSlotTypes : List TypedStmt → List (SlotId × ScalarType)
  | [] => []
  | .decl id _ ty _ :: rest => (id, ty) :: collectDeclSlotTypes rest
  | .ifStmt bs eb :: rest =>
    let et := match eb with | none => [] | some b => collectDeclSlotTypes b
    collectBranchDeclSlotTypes bs ++ et ++ collectDeclSlotTypes rest
  | .whileStmt _ body :: rest => collectDeclSlotTypes body ++ collectDeclSlotTypes rest
  | _ :: rest => collectDeclSlotTypes rest
end

def lowerFn (f : TypedFn) : SirFn :=
  let paramMax := f.params.foldl (fun acc (id, _) => max acc (id + 1)) 0
  let bodyMax := maxSlotInStmts f.body
  let startSlot := max paramMax bodyMax
  let initSlots := f.params ++ collectDeclSlotTypes f.body
  let st0 : LowerState := {
    nextBb := 1
    nextSlot := startSlot
    nextOrig := 1
    slotTypes := initSlots
    blocks := []
    curBb := 0
    curInstrs := []
    terminated := false
    labelBbs := []
    loopTargets := []
  }
  let labels := collectTypedLabels f.body
  let st1 := assignLabelBbs st0 labels
  let st2 := lowerStmts st1 f.body
  let st3 :=
    if st2.terminated then st2
    else
      let (o, stTmp) := st2.freshOrig
      stTmp.seal (.ret none o)
  { name := f.name, params := f.params, retTy := f.retTy,
    slotTypes := st3.slotTypes, entry := 0, blocks := st3.blocks }

def lowerModule (m : TypedModule) : SirModule :=
  { fns := m.fns.map lowerFn }

end Sir
