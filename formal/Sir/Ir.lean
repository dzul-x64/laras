/-
  M03 / PO-03: Typed Semantic CFG IR with explicit failure edges,
  source origin IDs, and deterministic textual formatting.
-/
import Semantic.Eval

namespace Sir

open Source Semantic

abbrev BlockId := Nat
abbrev SlotId := Nat
abbrev OriginId := Nat

/-- Non-trapping sequential instructions inside a basic block. -/
inductive SirInstr where
  | constInt (dst : SlotId) (ty : ScalarType) (val : Int) (orig : OriginId)
  | constBool (dst : SlotId) (val : Bool) (orig : OriginId)
  | copy (dst src : SlotId) (orig : OriginId)
  | bitNot (dst src : SlotId) (ty : ScalarType) (orig : OriginId)
  | logNot (dst src : SlotId) (orig : OriginId)
  | wrapBin (dst : SlotId) (opName : String) (lhs rhs : SlotId) (ty : ScalarType) (orig : OriginId)
  | pureBin (dst : SlotId) (op : BinOp) (lhs rhs : SlotId) (opTy : ScalarType) (orig : OriginId)
  | call (dst : Option SlotId) (callee : String) (args : List SlotId) (orig : OriginId)
  deriving Repr, Inhabited

/-- Block terminators. Every potentially trapping operation carries explicit
`okNext` and `trapBb` control-flow edges. -/
inductive SirTerm where
  | goto (target : BlockId) (orig : OriginId)
  | branch (cond : SlotId) (thenBb elseBb : BlockId) (orig : OriginId)
  | checkedBin (dst : SlotId) (op : BinOp) (lhs rhs : SlotId) (opTy : ScalarType)
      (okNext trapBb : BlockId) (orig : OriginId)
  | checkedNeg (dst src : SlotId) (ty : ScalarType)
      (okNext trapBb : BlockId) (orig : OriginId)
  | checkedCast (dst src : SlotId) (dstTy : ScalarType)
      (okNext trapBb : BlockId) (orig : OriginId)
  | ret (val : Option SlotId) (orig : OriginId)
  | trap (reason : TrapReason) (orig : OriginId)
  deriving Repr, Inhabited

def SirTerm.succs : SirTerm → List BlockId
  | .goto t _ => [t]
  | .branch _ t e _ => [t, e]
  | .checkedBin _ _ _ _ _ ok tr _ => [ok, tr]
  | .checkedNeg _ _ _ ok tr _ => [ok, tr]
  | .checkedCast _ _ _ ok tr _ => [ok, tr]
  | .ret _ _ => []
  | .trap _ _ => []

structure SirBlock where
  id : BlockId
  instrs : List SirInstr
  term : SirTerm
  deriving Repr, Inhabited

structure SirFn where
  name : String
  params : List (SlotId × ScalarType)
  retTy : ScalarType
  slotTypes : List (SlotId × ScalarType)
  entry : BlockId
  blocks : List SirBlock
  deriving Repr, Inhabited

structure SirModule where
  fns : List SirFn
  deriving Repr, Inhabited

def SirFn.findBlock? (f : SirFn) (id : BlockId) : Option SirBlock :=
  f.blocks.find? (fun b => b.id == id)

def SirFn.slotType? (f : SirFn) (id : SlotId) : Option ScalarType :=
  (f.slotTypes.find? (fun p => p.1 == id)).map (·.2)

def sirInstrToStr : SirInstr → String
  | .constInt d ty v o => s!"  %{d} = const.{ty.toStr} {v} @{o}"
  | .constBool d v o => s!"  %{d} = const.bool {v} @{o}"
  | .copy d s o => s!"  %{d} = copy %{s} @{o}"
  | .bitNot d s ty o => s!"  %{d} = bitnot.{ty.toStr} %{s} @{o}"
  | .logNot d s o => s!"  %{d} = lognot %{s} @{o}"
  | .wrapBin d n l r ty o => s!"  %{d} = wrap.{n}.{ty.toStr} %{l}, %{r} @{o}"
  | .pureBin d op l r ty o => s!"  %{d} = {op.toStr}.{ty.toStr} %{l}, %{r} @{o}"
  | .call none c args o =>
    let as := joinStr ", " (args.map fun a => s!"%{a}")
    s!"  call {c}({as}) @{o}"
  | .call (some d) c args o =>
    let as := joinStr ", " (args.map fun a => s!"%{a}")
    s!"  %{d} = call {c}({as}) @{o}"

def sirTermToStr : SirTerm → String
  | .goto t o => s!"  goto bb{t} @{o}"
  | .branch c t e o => s!"  branch %{c}, bb{t}, bb{e} @{o}"
  | .checkedBin d op l r ty ok tr o =>
    s!"  %{d} = checked.{op.toStr}.{ty.toStr} %{l}, %{r} -> ok bb{ok}, trap bb{tr} @{o}"
  | .checkedNeg d s ty ok tr o =>
    s!"  %{d} = checked.neg.{ty.toStr} %{s} -> ok bb{ok}, trap bb{tr} @{o}"
  | .checkedCast d s ty ok tr o =>
    s!"  %{d} = checked.cast.{ty.toStr} %{s} -> ok bb{ok}, trap bb{tr} @{o}"
  | .ret none o => s!"  ret @{o}"
  | .ret (some v) o => s!"  ret %{v} @{o}"
  | .trap r o => s!"  trap {r.toStr} @{o}"

def sirFnToStr (f : SirFn) : String :=
  let ps := joinStr ", " (f.params.map fun (s, t) => s!"%{s}: {t.toStr}")
  let header := s!"fn {f.name}({ps}) -> {f.retTy.toStr} entry=bb{f.entry}:"
  let blocks := f.blocks.map fun b =>
    let body := joinStr "\n" (b.instrs.map sirInstrToStr)
    let term := sirTermToStr b.term
    if body.isEmpty then s!"bb{b.id}:\n{term}" else s!"bb{b.id}:\n{body}\n{term}"
  header ++ "\n" ++ joinStr "\n" blocks

def sirModuleToStr (m : SirModule) : String :=
  joinStr "\n\n" (m.fns.map sirFnToStr)

end Sir
