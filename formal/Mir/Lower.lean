/-
  M04 / PO-05: Deterministic lowering from validated `SirFn` to `MirFn`
  for the baseline x86-64 integer/branch/loop subset.  Unsupported SIR ops
  reject explicitly rather than silently mislowering.
-/
import Mir.Ir

namespace Mir

open Source Semantic Sir

def cmpOpToCond (op : BinOp) (signed : Bool) : Option CondCode :=
  match op with
  | .eq => some .cEq
  | .ne => some .cNe
  | .lt => some (if signed then .cLtS else .cLtU)
  | .le => some (if signed then .cLeS else .cLeU)
  | .gt => some (if signed then .cGtS else .cGtU)
  | .ge => some (if signed then .cGeS else .cGeU)
  | _ => none

def lowerSirInstr (f : SirFn) : SirInstr → Except String (List MirInstr)
  | .constInt d ty v o => .ok [.movImm d (RegWidth.ofScalar ty) v o]
  | .constBool d v o => .ok [.movImm d .w8 (if v then 1 else 0) o]
  | .copy d s o =>
    let w := RegWidth.ofScalar ((f.slotType? d).getD .i64)
    .ok [.mov d s w o]
  | .wrapBin d "add" l r ty o => .ok [.add d l r (RegWidth.ofScalar ty) false o]
  | .wrapBin d "sub" l r ty o => .ok [.sub d l r (RegWidth.ofScalar ty) false o]
  | .wrapBin d "mul" l r ty o => .ok [.imul d l r (RegWidth.ofScalar ty) (isSigned ty) false o]
  | .pureBin d op l r opTy o =>
    match cmpOpToCond op (isSigned opTy) with
    | some cc => .ok [.cmp l r (RegWidth.ofScalar opTy) o, .setcc d cc o]
    | none => .error s!"unsupported pureBin op '{op.toStr}' in M04 baseline"
  | other => .error s!"unsupported SIR instr in M04 baseline: {sirInstrToStr other}"

def lowerSirTerm (f : SirFn) : SirTerm → Except String (List MirInstr × MirTerm)
  | .goto t o => .ok ([], .jmp t o)
  | .branch c t e o => .ok ([.test c .w8 o], .jcc .cNe t e o)
  | .checkedBin d op l r opTy okNext trapBb o =>
    let w := RegWidth.ofScalar opTy
    let cc : CondCode := if isSigned opTy then .cOverflow else .cCarry
    match op with
    | .add => .ok ([.add d l r w true o], .jcc cc trapBb okNext o)
    | .sub => .ok ([.sub d l r w true o], .jcc cc trapBb okNext o)
    | .mul => .ok ([.imul d l r w (isSigned opTy) true o], .jcc cc trapBb okNext o)
    | _ => .error s!"unsupported checkedBin op '{op.toStr}' in M04 baseline"
  | .ret none o => .ok ([], .ret none (RegWidth.ofScalar f.retTy) o)
  | .ret (some v) o => .ok ([], .ret (some v) (RegWidth.ofScalar f.retTy) o)
  | .trap r o => .ok ([], .trap r o)
  | other => .error s!"unsupported SIR terminator in M04 baseline: {sirTermToStr other}"

def lowerSirBlock (f : SirFn) (b : SirBlock) : Except String MirBlock := do
  let mut instrs : List MirInstr := []
  for i in b.instrs do
    let mis ← lowerSirInstr f i
    instrs := instrs ++ mis
  let (tInstrs, term) ← lowerSirTerm f b.term
  pure ⟨b.id, instrs ++ tInstrs, term⟩

def lowerSirFnToMir (f : SirFn) : Except String MirFn := do
  let mut blocks : List MirBlock := []
  for b in f.blocks do
    let mb ← lowerSirBlock f b
    blocks := blocks ++ [mb]
  let params := f.params.map fun (v, ty) => (v, RegWidth.ofScalar ty, isSigned ty)
  pure { name := f.name, params := params, retWidth := RegWidth.ofScalar f.retTy,
         entry := f.entry, blocks := blocks }

def lowerSirModuleToMir (m : SirModule) : Except String MirModule := do
  let mut fns : List MirFn := []
  for f in m.fns do
    let mf ← lowerSirFnToMir f
    fns := fns ++ [mf]
  pure { fns := fns }

end Mir
