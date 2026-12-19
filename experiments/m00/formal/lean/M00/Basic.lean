/-
  M00 bounded proof experiment: the frozen observable contract.

  Two typed `u8` inputs and two operations.  `checkedOutcome` returns the exact
  mathematical sum when it fits, otherwise an overflow trap.  `wrappingOutcome`
  returns the sum modulo 256.  Nothing here depends on the x86 model; this is
  the source-level contract that every later gate must preserve.
-/
namespace M00

/-- An 8-bit unsigned value.  `Fin 256` makes the width part of the type. -/
abbrev U8 := Fin 256

/-- The two frozen operations. -/
inductive Op where
  | checkedAdd
  | wrappingAdd
  deriving Repr, DecidableEq

/-- Trap reasons.  Only overflow exists in this experiment. -/
inductive TrapReason where
  | overflow
  deriving Repr, DecidableEq

/-- Terminal observations.  The constructor is the outcome tag; the payload is
observed only after the tag. -/
inductive Outcome where
  | value (v : U8)
  | trap (r : TrapReason)
  deriving Repr, DecidableEq

/-- The exact mathematical sum, computed in `Nat` so it cannot wrap. -/
def exactSum (a b : U8) : Nat := a.val + b.val

/-- Checked addition: exact sum when below 256, otherwise `Trap(Overflow)`. -/
def checkedOutcome (a b : U8) : Outcome :=
  if h : a.val + b.val < 256 then
    .value ⟨a.val + b.val, h⟩
  else
    .trap .overflow

/-- Wrapping addition: exact sum modulo 256. -/
def wrappingOutcome (a b : U8) : Outcome :=
  .value ⟨(a.val + b.val) % 256, Nat.mod_lt _ (by decide)⟩

/-- The contract, indexed by operation. -/
def applyOp (op : Op) (a b : U8) : Outcome :=
  match op with
  | .checkedAdd => checkedOutcome a b
  | .wrappingAdd => wrappingOutcome a b

/-- A checked result is a value exactly when the exact sum fits. -/
theorem checkedOutcome_value_iff (a b : U8) :
    (∃ v, checkedOutcome a b = .value v) ↔ a.val + b.val < 256 := by
  by_cases h : a.val + b.val < 256
  · constructor
    · intro _
      exact h
    · intro _
      exact ⟨⟨a.val + b.val, h⟩, by simp [checkedOutcome, h]⟩
  · constructor
    · rintro ⟨v, hv⟩
      have : checkedOutcome a b = .trap .overflow := by simp [checkedOutcome, h]
      rw [this] at hv
      exact Outcome.noConfusion hv
    · intro hlt
      exact absurd hlt h

/-- A checked result is a trap exactly when the exact sum does not fit. -/
theorem checkedOutcome_trap_iff (a b : U8) :
    checkedOutcome a b = .trap .overflow ↔ ¬ a.val + b.val < 256 := by
  by_cases h : a.val + b.val < 256
  · simp [checkedOutcome, h]
  · simp [checkedOutcome, h]

/-- A wrapping result is never a trap. -/
theorem wrappingOutcome_never_traps (a b : U8) :
    ∀ r, wrappingOutcome a b ≠ .trap r := by
  intro r
  unfold wrappingOutcome
  simp

end M00
