/-
  M02 / PO-02: Machine-checked theorems for widening soundness, common lossless
  types, checked u8 addition matching M00, truncating div/rem extremes, checked
  shifts, and short-circuit trap skipping.
-/
import Semantic.Eval

namespace Semantic

open Source

/-- Every lossless widening preserves `inRange`. -/
theorem widen_preserves_range (t1 t2 : ScalarType) (v : Int)
    (hw : canWiden t1 t2 = true) (hr : inRange t1 v = true) :
    inRange t2 v = true := by
  by_cases heq : t1 = t2
  · subst heq; exact hr
  · unfold canWiden at hw
    simp [heq] at hw
    unfold inRange at hr ⊢
    simp [hw.1] at hr ⊢
    omega

/-- If `commonType a b = some c`, both `a` and `b` widen losslessly to `c`. -/
theorem commonType_sound (a b c : ScalarType)
    (h : commonType a b = some c) :
    canWiden a c = true ∧ canWiden b c = true := by
  cases a <;> cases b <;> cases c <;>
    simp [commonType, canWiden, isIntType, minVal, maxVal] at h ⊢

/-- `i64` and `u64` have no unique common lossless integer type. -/
theorem commonType_i64_u64_none :
    commonType .i64 .u64 = none ∧ commonType .u64 .i64 = none := by
  decide

/-- M02 checked `u8` addition matches the frozen M00 contract for every pair. -/
theorem checkedAdd_u8_contract (a b : Fin 256) :
    evalCheckedBin .u8 .add (a.val : Int) (b.val : Int) =
      if a.val + b.val < 256 then .ok (.intVal .u8 ((a.val + b.val : Nat) : Int))
      else .error .overflow := by
  by_cases h : a.val + b.val < 256
  · simp only [evalCheckedBin, checkRange, inRange, isIntType, minVal, maxVal, h, ↓reduceIte]
    have hle : (0 : Int) ≤ (a.val : Int) + (b.val : Int) ∧ (a.val : Int) + (b.val : Int) ≤ 255 := by
      omega
    simp [hle]
  · simp only [evalCheckedBin, checkRange, inRange, isIntType, minVal, maxVal, h, ↓reduceIte]
    have hgt : ¬ ((0 : Int) ≤ (a.val : Int) + (b.val : Int) ∧ (a.val : Int) + (b.val : Int) ≤ 255) := by
      omega
    simp [hgt]

/-- Division extremes: zero divisor traps `divByZero`, signed min / -1 traps `overflow`. -/
theorem div_zero_traps (ty : ScalarType) (a : Int) :
    evalCheckedBin ty .div a 0 = .error .divByZero := rfl

theorem div_min_neg1_traps :
    evalCheckedBin .i8 .div (-128) (-1) = .error .overflow := rfl

theorem rem_min_neg1_traps :
    evalCheckedBin .i8 .rem (-128) (-1) = .error .overflow := rfl

theorem div_trunc_toward_zero :
    evalCheckedBin .i8 .div (-7) 2 = .ok (.intVal .i8 (-3)) ∧
    evalCheckedBin .i8 .rem (-7) 2 = .ok (.intVal .i8 (-1)) := ⟨rfl, rfl⟩

/-- Out-of-bounds shifts trap `shiftOutOfRange`. -/
theorem shift_oob_traps :
    evalShift .u8 true 1 8 = .error .shiftOutOfRange ∧
    evalShift .u8 true 1 (-1) = .error .shiftOutOfRange ∧
    evalShift .i8 false (-1) 8 = .error .shiftOutOfRange := ⟨rfl, rfl, rfl⟩

/-- Short-circuit `and` / `or` skip RHS traps completely. -/
theorem short_circuit_and_skips_trap (m : TypedModule) (fuel : Nat) (env : Env) :
    evalExpr m (fuel + 2) env (.binOp .and (.boolLit false)
      (.binOp .eq (.binOp .div (.intLit .i64 1) (.intLit .i64 0) .i64 .i64) (.intLit .i64 0) .i64 .bool)
      .bool .bool) = .ok (.boolVal false) := rfl

theorem short_circuit_or_skips_trap (m : TypedModule) (fuel : Nat) (env : Env) :
    evalExpr m (fuel + 2) env (.binOp .or (.boolLit true)
      (.binOp .eq (.binOp .div (.intLit .i64 1) (.intLit .i64 0) .i64 .i64) (.intLit .i64 0) .i64 .bool)
      .bool .bool) = .ok (.boolVal true) := rfl

end Semantic
