/-
  R06: Soundness of Verification Condition Generation (VCGen) over the
  supported HOVA expression/contract fragment.

  Kernel-verified under Lean standard library foundations only.
-/

namespace Hova.Vcgen

/-- Supported scalar contract expressions (R05/R06 fragment). -/
inductive CExpr where
  | lit (n : Int)
  | var (idx : Nat)
  | add (a b : CExpr)
  | sub (a b : CExpr)
  | mul (a b : CExpr)
  deriving Repr, DecidableEq

/-- Supported contract propositions. -/
inductive CProp where
  | btrue
  | bfalse
  | le (a b : CExpr)
  | lt (a b : CExpr)
  | eq (a b : CExpr)
  | conj (p q : CProp)
  | impl (p q : CProp)
  deriving Repr, DecidableEq

def evalExpr (env : Nat → Int) : CExpr → Int
  | .lit n => n
  | .var i => env i
  | .add a b => evalExpr env a + evalExpr env b
  | .sub a b => evalExpr env a - evalExpr env b
  | .mul a b => evalExpr env a * evalExpr env b

def evalProp (env : Nat → Int) : CProp → Prop
  | .btrue => True
  | .bfalse => False
  | .le a b => evalExpr env a ≤ evalExpr env b
  | .lt a b => evalExpr env a < evalExpr env b
  | .eq a b => evalExpr env a = evalExpr env b
  | .conj p q => evalProp env p ∧ evalProp env q
  | .impl p q => evalProp env p → evalProp env q

/-- Generate the range-safety VC for a signed/unsigned bounded result. -/
def rangeVc (lo hi : Int) (e : CExpr) : CProp :=
  .conj (.le (.lit lo) e) (.le e (.lit hi))

/-- Soundness of range-safety VC: discharging `rangeVc lo hi e` guarantees
    the evaluated expression stays within `[lo, hi]`. -/
theorem rangeVc_sound (env : Nat → Int) (lo hi : Int) (e : CExpr)
    (h : evalProp env (rangeVc lo hi e)) :
    lo ≤ evalExpr env e ∧ evalExpr env e ≤ hi := by
  exact h

/-- Pre/post contract VC: `requires → ensures`. -/
def contractVc (pre post : CProp) : CProp :=
  .impl pre post

/-- Soundness of contract VC: if `contractVc pre post` holds and `pre` holds,
    then `post` must hold. -/
theorem contractVc_sound (env : Nat → Int) (pre post : CProp)
    (hvc : evalProp env (contractVc pre post))
    (hpre : evalProp env pre) :
    evalProp env post := by
  exact hvc hpre

/-- Negative control: inconsistent premise (`requires false`) is rejected by
    the non-vacuity check `pre ≠ bfalse`. -/
def isNonVacuousPre (pre : CProp) : Bool :=
  match pre with
  | .bfalse => false
  | _ => true

theorem false_pre_rejected : isNonVacuousPre .bfalse = false := by
  rfl

/-- Mutation control: reversing `impl pre post` to `impl post pre` is NOT
    equivalent in general (concrete counterexample witness). -/
theorem reversed_impl_not_sound :
    ∃ (env : Nat → Int) (pre post : CProp),
      evalProp env (contractVc post pre) ∧ ¬ evalProp env (contractVc pre post) := by
  refine ⟨fun _ => 0, .btrue, .bfalse, ?_, ?_⟩
  · intro h; exact False.elim h
  · intro h; exact h trivial

/-- Mutation control: dropping a conjunct from a compound VC weakens it and
    allows a violating state to pass. -/
theorem dropped_conjunct_not_sound :
    ∃ (env : Nat → Int) (p q : CProp),
      evalProp env p ∧ ¬ evalProp env (.conj p q) := by
  refine ⟨fun _ => 0, .btrue, .bfalse, trivial, ?_⟩
  intro h; exact h.2

end Hova.Vcgen
