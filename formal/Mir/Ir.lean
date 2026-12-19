/-
  M04 / PO-05: Virtual-register Machine IR with explicit widths, flags,
  feature predicates, and deterministic textual printing.
-/
import Mir.Isa
import Sir.Ir

namespace Mir

open Source Semantic Sir

abbrev VReg := Nat

inductive MirInstr where
  | movImm (dst : VReg) (w : RegWidth) (val : Int) (orig : OriginId)
  | mov (dst src : VReg) (w : RegWidth) (orig : OriginId)
  | add (dst lhs rhs : VReg) (w : RegWidth) (mustConsumeFlags : Bool) (orig : OriginId)
  | sub (dst lhs rhs : VReg) (w : RegWidth) (mustConsumeFlags : Bool) (orig : OriginId)
  | imul (dst lhs rhs : VReg) (w : RegWidth) (isSigned : Bool) (mustConsumeFlags : Bool) (orig : OriginId)
  | cmp (lhs rhs : VReg) (w : RegWidth) (orig : OriginId)
  | test (src : VReg) (w : RegWidth) (orig : OriginId)
  | setcc (dst : VReg) (cc : CondCode) (orig : OriginId)
  | avx2Vadd (dst lhs rhs : VReg) (orig : OriginId)
  deriving Repr, Inhabited

def MirInstr.reqFeature : MirInstr → IsaFeature
  | .avx2Vadd .. => .avx2
  | _ => .base64

def MirInstr.writesFlags : MirInstr → Bool
  | .add .. | .sub .. | .imul .. | .cmp .. | .test .. => true
  | _ => false

def MirInstr.readsFlags : MirInstr → Bool
  | .setcc .. => true
  | _ => false

def MirInstr.mustConsume : MirInstr → Bool
  | .add _ _ _ _ m _ => m
  | .sub _ _ _ _ m _ => m
  | .imul _ _ _ _ _ m _ => m
  | .cmp .. | .test .. => true
  | _ => false

inductive MirTerm where
  | jmp (target : BlockId) (orig : OriginId)
  | jcc (cc : CondCode) (thenBb elseBb : BlockId) (orig : OriginId)
  | ret (src : Option VReg) (w : RegWidth) (orig : OriginId)
  | trap (reason : TrapReason) (orig : OriginId)
  deriving Repr, Inhabited

def MirTerm.succs : MirTerm → List BlockId
  | .jmp t _ => [t]
  | .jcc _ t e _ => [t, e]
  | .ret .. | .trap .. => []

def MirTerm.readsFlags : MirTerm → Bool
  | .jcc .. => true
  | _ => false

structure MirBlock where
  id : BlockId
  instrs : List MirInstr
  term : MirTerm
  deriving Repr, Inhabited

structure MirFn where
  name : String
  params : List (VReg × RegWidth × Bool) -- (vreg, width, isSigned)
  retWidth : RegWidth
  entry : BlockId
  blocks : List MirBlock
  deriving Repr, Inhabited

structure MirModule where
  fns : List MirFn
  deriving Repr, Inhabited

def MirFn.findBlock? (f : MirFn) (id : BlockId) : Option MirBlock :=
  f.blocks.find? (fun b => b.id == id)

def mirInstrToStr : MirInstr → String
  | .movImm d w v o => s!"  mov.{w.toStr} v{d}, {v} @{o}"
  | .mov d s w o => s!"  mov.{w.toStr} v{d}, v{s} @{o}"
  | .add d l r w m o => s!"  add.{w.toStr} v{d}, v{l}, v{r}{if m then " [fl]" else ""} @{o}"
  | .sub d l r w m o => s!"  sub.{w.toStr} v{d}, v{l}, v{r}{if m then " [fl]" else ""} @{o}"
  | .imul d l r w sg m o => s!"  imul.{w.toStr}.{if sg then "s" else "u"} v{d}, v{l}, v{r}{if m then " [fl]" else ""} @{o}"
  | .cmp l r w o => s!"  cmp.{w.toStr} v{l}, v{r} @{o}"
  | .test s w o => s!"  test.{w.toStr} v{s}, v{s} @{o}"
  | .setcc d cc o => s!"  set{cc.toStr} v{d} @{o}"
  | .avx2Vadd d l r o => s!"  vpaddd v{d}, v{l}, v{r} [avx2] @{o}"

def mirTermToStr : MirTerm → String
  | .jmp t o => s!"  jmp bb{t} @{o}"
  | .jcc cc t e o => s!"  j{cc.toStr} bb{t}, bb{e} @{o}"
  | .ret none _ o => s!"  ret @{o}"
  | .ret (some s) w o => s!"  ret.{w.toStr} v{s} @{o}"
  | .trap r o => s!"  trap {r.toStr} @{o}"

def mirFnToStr (f : MirFn) : String :=
  let ps := joinStr ", " (f.params.map fun (v, w, _) => s!"v{v}:{w.toStr}")
  let hdr := s!"mir_fn {f.name}({ps}) -> {f.retWidth.toStr} entry=bb{f.entry}:"
  let bs := f.blocks.map fun b =>
    let body := joinStr "\n" (b.instrs.map mirInstrToStr)
    let term := mirTermToStr b.term
    if body.isEmpty then s!"bb{b.id}:\n{term}" else s!"bb{b.id}:\n{body}\n{term}"
  hdr ++ "\n" ++ joinStr "\n" bs

def mirModuleToStr (m : MirModule) : String :=
  joinStr "\n\n" (m.fns.map mirFnToStr)

end Mir
