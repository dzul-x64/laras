/-
  M04 / PO-05: Target ISA descriptors, feature gating, physical register
  views with alias overlap and REX high-byte legality, and architectural flags
  (`cf`, `of`, `zf`, `sf`).
-/
import Semantic.Types

namespace Mir

open Source Semantic

inductive IsaFeature where
  | base64
  | avx
  | avx2
  | bmi2
  deriving Repr, DecidableEq, Inhabited

def IsaFeature.toStr : IsaFeature → String
  | .base64 => "base64" | .avx => "avx" | .avx2 => "avx2" | .bmi2 => "bmi2"

abbrev FeatureProfile := List IsaFeature

def baseline64 : FeatureProfile := [.base64]

inductive RegWidth where
  | w8 | w16 | w32 | w64
  deriving Repr, DecidableEq, Inhabited

def RegWidth.bits : RegWidth → Nat
  | .w8 => 8 | .w16 => 16 | .w32 => 32 | .w64 => 64

def RegWidth.toStr : RegWidth → String
  | .w8 => "8" | .w16 => "16" | .w32 => "32" | .w64 => "64"

def RegWidth.ofScalar : ScalarType → RegWidth
  | .i8 | .u8 | .bool => .w8
  | .i16 | .u16 => .w16
  | .i32 | .u32 => .w32
  | _ => .w64

def RegWidth.modulus (w : RegWidth) : Nat := 2 ^ w.bits

inductive PhysReg where
  | rax | rbx | rcx | rdx | rsi | rdi | rbp | rsp
  | r8 | r9 | r10 | r11 | r12 | r13 | r14 | r15
  deriving Repr, DecidableEq, Inhabited

def PhysReg.supportsHigh8 : PhysReg → Bool
  | .rax | .rbx | .rcx | .rdx => true
  | _ => false

def PhysReg.needsRex : PhysReg → Bool
  | .r8 | .r9 | .r10 | .r11 | .r12 | .r13 | .r14 | .r15 => true
  | _ => false

inductive RegView where
  | low8 | high8 | low16 | low32 | full64
  deriving Repr, DecidableEq, Inhabited

def RegView.byteMask : RegView → Nat
  | .low8 => 0x01
  | .high8 => 0x02
  | .low16 => 0x03
  | .low32 => 0x0F
  | .full64 => 0xFF

def viewsOverlap (r1 : PhysReg) (v1 : RegView) (r2 : PhysReg) (v2 : RegView) : Bool :=
  r1 == r2 && (Nat.land v1.byteMask v2.byteMask != 0)

/-- A `high8` view (AH/BH/CH/DH) is illegal on extended/pointer regs and
whenever a REX prefix is present on the same instruction. -/
def isLegalView (r : PhysReg) (v : RegView) (hasRex : Bool) : Bool :=
  match v with
  | .high8 => r.supportsHigh8 && !hasRex
  | _ => true

/-- Architectural condition codes. -/
inductive CondCode where
  | cCarry | cOverflow
  | cEq | cNe
  | cLtS | cLeS | cGtS | cGeS
  | cLtU | cLeU | cGtU | cGeU
  deriving Repr, DecidableEq, Inhabited

def CondCode.toStr : CondCode → String
  | .cCarry => "c" | .cOverflow => "o"
  | .cEq => "e" | .cNe => "ne"
  | .cLtS => "l" | .cLeS => "le" | .cGtS => "g" | .cGeS => "ge"
  | .cLtU => "b" | .cLeU => "be" | .cGtU => "a" | .cGeU => "ae"

/-- Architectural status flags tracked independently. -/
structure Flags where
  cf : Bool
  of : Bool
  zf : Bool
  sf : Bool
  deriving Repr, DecidableEq, Inhabited

def Flags.empty : Flags := ⟨false, false, false, false⟩

def wrapU (w : RegWidth) (v : Int) : Int :=
  let m : Int := (w.modulus : Int)
  ((v % m) + m) % m

def wrapS (w : RegWidth) (v : Int) : Int :=
  let m : Int := (w.modulus : Int)
  let half : Int := (2 ^ (w.bits - 1) : Int)
  let u := wrapU w v
  if u ≥ half then u - m else u

def evalAddFlags (w : RegWidth) (a b : Int) : Int × Flags :=
  let ua := wrapU w a
  let ub := wrapU w b
  let m : Int := (w.modulus : Int)
  let half : Int := (2 ^ (w.bits - 1) : Int)
  let usum := ua + ub
  let resU := usum % m
  let sa := if ua ≥ half then ua - m else ua
  let sb := if ub ≥ half then ub - m else ub
  let resS := if resU ≥ half then resU - m else resU
  let cf := decide (usum ≥ m)
  let of := decide ((sa ≥ 0 && sb ≥ 0 && resS < 0) || (sa < 0 && sb < 0 && resS ≥ 0))
  let zf := decide (resU == 0)
  let sf := decide (resU ≥ half)
  (resU, ⟨cf, of, zf, sf⟩)

def evalSubFlags (w : RegWidth) (a b : Int) : Int × Flags :=
  let ua := wrapU w a
  let ub := wrapU w b
  let m : Int := (w.modulus : Int)
  let half : Int := (2 ^ (w.bits - 1) : Int)
  let resU := ((ua - ub) % m + m) % m
  let sa := if ua ≥ half then ua - m else ua
  let sb := if ub ≥ half then ub - m else ub
  let resS := if resU ≥ half then resU - m else resU
  let cf := decide (ua < ub)
  let of := decide ((sa ≥ 0 && sb < 0 && resS < 0) || (sa < 0 && sb ≥ 0 && resS ≥ 0))
  let zf := decide (resU == 0)
  let sf := decide (resU ≥ half)
  (resU, ⟨cf, of, zf, sf⟩)

def evalImulFlags (w : RegWidth) (a b : Int) (isSigned : Bool) : Int × Flags :=
  let m : Int := (w.modulus : Int)
  let half : Int := (2 ^ (w.bits - 1) : Int)
  if isSigned then
    let sa := wrapS w a
    let sb := wrapS w b
    let prod := sa * sb
    let resU := wrapU w prod
    let fits := decide (-half ≤ prod ∧ prod < half)
    (resU, ⟨!fits, !fits, decide (resU == 0), decide (resU ≥ half)⟩)
  else
    let ua := wrapU w a
    let ub := wrapU w b
    let prod := ua * ub
    let resU := prod % m
    let fits := decide (prod < m)
    (resU, ⟨!fits, !fits, decide (resU == 0), decide (resU ≥ half)⟩)

def evalCond (cc : CondCode) (fl : Flags) : Bool :=
  match cc with
  | .cCarry => fl.cf
  | .cOverflow => fl.of
  | .cEq => fl.zf
  | .cNe => !fl.zf
  | .cLtS => fl.sf != fl.of
  | .cLeS => fl.zf || (fl.sf != fl.of)
  | .cGtS => !fl.zf && (fl.sf == fl.of)
  | .cGeS => fl.sf == fl.of
  | .cLtU => fl.cf
  | .cLeU => fl.cf || fl.zf
  | .cGtU => !fl.cf && !fl.zf
  | .cGeU => !fl.cf

end Mir
