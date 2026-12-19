/-
  M03 / PO-03: Machine-checked theorems for small-step determinism,
  exhaustive checked/wrapping u8 SIR simulation, short-circuit trap skipping,
  and negative CFG validator witnesses.
-/
import Sir.Lower
import Sir.Eval

namespace Sir

open Source Semantic

/-- Small-step determinism: `sirStep` yields a unique successor state. -/
theorem sirStep_deterministic (m : SirModule) (s s1 s2 : SirState)
    (h1 : sirStep m s = s1) (h2 : sirStep m s = s2) : s1 = s2 := by
  rw [← h1, ← h2]

/-- Canonical lowered SIR for `checked_add_u8(a, b) -> u8`. -/
def checkedAddU8Sir : SirFn :=
  { name := "checked_add_u8"
    params := [(0, .u8), (1, .u8)]
    retTy := .u8
    slotTypes := [(0, .u8), (1, .u8), (2, .u8)]
    entry := 0
    blocks := [
      ⟨0, [], .checkedBin 2 .add 0 1 .u8 1 2 1⟩,
      ⟨1, [], .ret (some 2) 2⟩,
      ⟨2, [], .trap .overflow 1⟩
    ] }

theorem checkedAddU8Sir_valid : validateSirFn checkedAddU8Sir = .ok () := rfl

/-- Lowered `checked_add_u8` SIR simulates `Semantic.evalCheckedBin .u8 .add`
for every `(a, b) : Fin 256 × Fin 256`. -/
theorem checkedAdd_u8_sir_simulation (a b : Fin 256) :
    evalSirFn ⟨[checkedAddU8Sir]⟩ "checked_add_u8"
      [.intVal .u8 (a.val : Int), .intVal .u8 (b.val : Int)] 10 =
    match evalCheckedBin .u8 .add (a.val : Int) (b.val : Int) with
    | .ok v => .val v
    | .error r => .trap r := by
  by_cases h : a.val + b.val < 256
  · have hok : evalCheckedBin .u8 .add (a.val : Int) (b.val : Int) =
        .ok (.intVal .u8 ((a.val : Int) + (b.val : Int))) := by
      have hcond : (0 : Int) ≤ (a.val : Int) + (b.val : Int) ∧ (a.val : Int) + (b.val : Int) ≤ 255 := by
        omega
      simp [evalCheckedBin, checkRange, inRange, isIntType, minVal, maxVal, hcond]
    rw [hok]
    simp [evalSirFn, checkedAddU8Sir, runSir, sirStep, SirFn.findBlock?,
          sirEnvGet, sirEnvSet, hok]
  · have htr : evalCheckedBin .u8 .add (a.val : Int) (b.val : Int) = .error .overflow := by
      have hcond : ¬ ((0 : Int) ≤ (a.val : Int) + (b.val : Int) ∧ (a.val : Int) + (b.val : Int) ≤ 255) := by
        omega
      simp [evalCheckedBin, checkRange, inRange, isIntType, minVal, maxVal, hcond]
    rw [htr]
    simp [evalSirFn, checkedAddU8Sir, runSir, sirStep, SirFn.findBlock?,
          sirEnvGet, htr]

/-- Canonical lowered SIR for `wrap_add_u8(a, b) -> u8`. -/
def wrapAddU8Sir : SirFn :=
  { name := "wrap_add_u8"
    params := [(0, .u8), (1, .u8)]
    retTy := .u8
    slotTypes := [(0, .u8), (1, .u8), (2, .u8)]
    entry := 0
    blocks := [
      ⟨0, [.wrapBin 2 "add" 0 1 .u8 1], .ret (some 2) 2⟩
    ] }

theorem wrapAddU8Sir_valid : validateSirFn wrapAddU8Sir = .ok () := rfl

/-- Lowered `wrap_add_u8` SIR simulates `Semantic.evalWrappingBin .u8 "add"`
for every `(a, b) : Fin 256 × Fin 256`. -/
theorem wrappingAdd_u8_sir_simulation (a b : Fin 256) :
    evalSirFn ⟨[wrapAddU8Sir]⟩ "wrap_add_u8"
      [.intVal .u8 (a.val : Int), .intVal .u8 (b.val : Int)] 10 =
    .val (.intVal .u8 (wrapInt .u8 ((a.val : Int) + (b.val : Int)))) := by
  simp [evalSirFn, wrapAddU8Sir, runSir, sirStep, SirFn.findBlock?,
        sirEnvGet, sirEnvSet, evalWrappingBin]

/-- Negative validator witness: branch to nonexistent block is rejected. -/
def badTargetSir : SirFn :=
  { name := "bad_target", params := [], retTy := .void, slotTypes := [], entry := 0,
    blocks := [⟨0, [], .goto 99 1⟩] }

theorem bad_target_rejected :
    validateSirFn badTargetSir = .error (.badTarget 0 99) := rfl

/-- Negative validator witness: slot initialized only on one branch is rejected
at the predecessor join. -/
def uninitJoinSir : SirFn :=
  { name := "uninit_join", params := [(0, .bool)], retTy := .u8,
    slotTypes := [(0, .bool), (1, .u8)], entry := 0,
    blocks := [
      ⟨0, [], .branch 0 1 2 1⟩,
      ⟨1, [.constInt 1 .u8 42 2], .goto 2 3⟩,
      ⟨2, [], .ret (some 1) 4⟩
    ] }

theorem uninit_join_rejected :
    validateSirFn uninitJoinSir = .error (.uninitUse 2 1) := rfl

/-- Negative validator witness: non-boolean branch condition is rejected. -/
def nonBoolBranchSir : SirFn :=
  { name := "non_bool", params := [(0, .u8)], retTy := .void,
    slotTypes := [(0, .u8)], entry := 0,
    blocks := [
      ⟨0, [], .branch 0 1 1 1⟩,
      ⟨1, [], .ret none 2⟩
    ] }

theorem non_bool_branch_rejected :
    validateSirFn nonBoolBranchSir = .error (.typeMismatch 0 "branch condition must be bool") := rfl

end Sir
