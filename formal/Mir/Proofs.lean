/-
  M04 / PO-05: Machine-checked theorems for flags, REX high-byte legality,
  exhaustive u8 checked/wrapping MIR simulation, and negative validator controls.
-/
import Mir.Lower
import Mir.Eval

namespace Mir

open Source Semantic Sir

theorem flags_add_u8_127_1 :
    evalAddFlags .w8 127 1 = (128, ⟨false, true, false, true⟩) := rfl

theorem flags_add_u8_255_1 :
    evalAddFlags .w8 255 1 = (0, ⟨true, false, true, false⟩) := rfl

theorem flags_add_u8_0_0 :
    evalAddFlags .w8 0 0 = (0, ⟨false, false, true, false⟩) := rfl

theorem high8_rex_illegal :
    isLegalView .rax .high8 true = false := rfl

theorem high8_r8_illegal :
    isLegalView .r8 .high8 false = false := rfl

theorem high8_rax_norex_legal :
    isLegalView .rax .high8 false = true := rfl

/-- Canonical lowered MIR for `checked_add_u8(a, b) -> u8`. -/
def checkedAddU8Mir : MirFn :=
  { name := "checked_add_u8"
    params := [(0, .w8, false), (1, .w8, false)]
    retWidth := .w8
    entry := 0
    blocks := [
      ⟨0, [.add 2 0 1 .w8 true 1], .jcc .cCarry 2 1 1⟩,
      ⟨1, [], .ret (some 2) .w8 2⟩,
      ⟨2, [], .trap .overflow 1⟩
    ] }

theorem checkedAddU8Mir_valid : validateMirFn baseline64 checkedAddU8Mir = .ok () := rfl

theorem evalAddFlags_w8_cf (a b : Fin 256) :
    (evalAddFlags .w8 (a.val : Int) (b.val : Int)).2.cf = decide (a.val + b.val ≥ 256) := by
  have ha : wrapU .w8 (a.val : Int) = (a.val : Int) := by
    simp [wrapU, RegWidth.modulus, RegWidth.bits]; omega
  have hb : wrapU .w8 (b.val : Int) = (b.val : Int) := by
    simp [wrapU, RegWidth.modulus, RegWidth.bits]; omega
  unfold evalAddFlags
  rw [ha, hb]
  simp only [RegWidth.modulus, RegWidth.bits]
  by_cases h : a.val + b.val ≥ 256
  · simp [h]; omega
  · simp [h]; omega

theorem evalAddFlags_w8_res (a b : Fin 256) :
    (evalAddFlags .w8 (a.val : Int) (b.val : Int)).1 = ((a.val + b.val : Nat) : Int) % 256 := by
  have ha : wrapU .w8 (a.val : Int) = (a.val : Int) := by
    simp [wrapU, RegWidth.modulus, RegWidth.bits]; omega
  have hb : wrapU .w8 (b.val : Int) = (b.val : Int) := by
    simp [wrapU, RegWidth.modulus, RegWidth.bits]; omega
  unfold evalAddFlags
  rw [ha, hb]
  simp only [RegWidth.modulus, RegWidth.bits]
  omega

/-- Lowered `checked_add_u8` MIR simulates `Semantic.evalCheckedBin .u8 .add`
for every `(a, b) : Fin 256 × Fin 256`. -/
theorem checkedAdd_u8_mir_simulation (a b : Fin 256) :
    evalMirFn ⟨[checkedAddU8Mir]⟩ "checked_add_u8" false false
      [(a.val : Int), (b.val : Int)] 10 =
    match evalCheckedBin .u8 .add (a.val : Int) (b.val : Int) with
    | .ok (.intVal _ v) => .val (.intVal .i64 v)
    | .ok other => .val other
    | .error r => .trap r := by
  have ha : wrapU .w8 (a.val : Int) = (a.val : Int) := by
    simp [wrapU, RegWidth.modulus, RegWidth.bits]; omega
  have hb : wrapU .w8 (b.val : Int) = (b.val : Int) := by
    simp [wrapU, RegWidth.modulus, RegWidth.bits]; omega
  let env0 : VRegEnv := [(0, (a.val : Int)), (1, (b.val : Int))]
  let resVal : Int := (evalAddFlags .w8 (a.val : Int) (b.val : Int)).1
  let flVal : Flags := (evalAddFlags .w8 (a.val : Int) (b.val : Int)).2
  let s0 : MirState := ⟨0, 0, env0, Flags.empty, none⟩
  let s1 : MirState := ⟨0, 1, (2, resVal) :: env0, flVal, none⟩
  have hstep0 : mirStep checkedAddU8Mir false false s0 = s1 := rfl
  have hcf := evalAddFlags_w8_cf a b
  have hres := evalAddFlags_w8_res a b
  have hinit : evalMirFn ⟨[checkedAddU8Mir]⟩ "checked_add_u8" false false
      [(a.val : Int), (b.val : Int)] 10 = runMir checkedAddU8Mir false false 10 s0 := by
    simp [evalMirFn, checkedAddU8Mir, ha, hb, s0, env0]
  rw [hinit]
  change runMir checkedAddU8Mir false false 9 (mirStep checkedAddU8Mir false false s0) = _
  rw [hstep0]
  by_cases h : a.val + b.val < 256
  · have hcfF : flVal.cf = false := by
      show (evalAddFlags .w8 (a.val : Int) (b.val : Int)).2.cf = false
      rw [hcf, decide_eq_false_iff_not]; omega
    have hstep1 : mirStep checkedAddU8Mir false false s1 =
        ⟨1, 0, (2, resVal) :: env0, flVal, none⟩ := by
      simp [mirStep, checkedAddU8Mir, MirFn.findBlock?, s1, evalCond, hcfF]
    have hwrap : wrapU .w8 resVal = (a.val : Int) + (b.val : Int) := by
      change wrapU .w8 (evalAddFlags .w8 (a.val : Int) (b.val : Int)).1 = _
      rw [hres]; simp [wrapU, RegWidth.modulus, RegWidth.bits]; omega
    have hstep2 : mirStep checkedAddU8Mir false false
        ⟨1, 0, (2, resVal) :: env0, flVal, none⟩ =
        ⟨1, 0, (2, resVal) :: env0, flVal, some (.val (.intVal .i64 ((a.val : Int) + (b.val : Int))))⟩ := by
      simp [mirStep, checkedAddU8Mir, MirFn.findBlock?, vregGet, hwrap]
    have hok : evalCheckedBin .u8 .add (a.val : Int) (b.val : Int) =
        .ok (.intVal .u8 ((a.val : Int) + (b.val : Int))) := by
      have hcond : (0 : Int) ≤ (a.val : Int) + (b.val : Int) ∧ (a.val : Int) + (b.val : Int) ≤ 255 := by
        omega
      simp [evalCheckedBin, checkRange, inRange, isIntType, minVal, maxVal, hcond]
    rw [hok]
    change runMir checkedAddU8Mir false false 8 (mirStep checkedAddU8Mir false false s1) = _
    rw [hstep1]
    change runMir checkedAddU8Mir false false 7
      (mirStep checkedAddU8Mir false false ⟨1, 0, (2, resVal) :: env0, flVal, none⟩) = _
    rw [hstep2]
    rfl
  · have hcfT : flVal.cf = true := by
      show (evalAddFlags .w8 (a.val : Int) (b.val : Int)).2.cf = true
      rw [hcf, decide_eq_true_eq]; omega
    have hstep1 : mirStep checkedAddU8Mir false false s1 =
        ⟨2, 0, (2, resVal) :: env0, flVal, none⟩ := by
      simp [mirStep, checkedAddU8Mir, MirFn.findBlock?, s1, evalCond, hcfT]
    have hstep2 : mirStep checkedAddU8Mir false false
        ⟨2, 0, (2, resVal) :: env0, flVal, none⟩ =
        ⟨2, 0, (2, resVal) :: env0, flVal, some (.trap .overflow)⟩ := rfl
    have htr : evalCheckedBin .u8 .add (a.val : Int) (b.val : Int) = .error .overflow := by
      have hcond : ¬ ((0 : Int) ≤ (a.val : Int) + (b.val : Int) ∧ (a.val : Int) + (b.val : Int) ≤ 255) := by
        omega
      simp [evalCheckedBin, checkRange, inRange, isIntType, minVal, maxVal, hcond]
    rw [htr]
    change runMir checkedAddU8Mir false false 8 (mirStep checkedAddU8Mir false false s1) = _
    rw [hstep1]
    change runMir checkedAddU8Mir false false 7
      (mirStep checkedAddU8Mir false false ⟨2, 0, (2, resVal) :: env0, flVal, none⟩) = _
    rw [hstep2]
    rfl

/-- Negative validator witness: AVX2 instruction rejected on baseline64. -/
def avx2Mir : MirFn :=
  { name := "avx2_bad", params := [], retWidth := .w64, entry := 0,
    blocks := [⟨0, [.avx2Vadd 0 1 2 1], .ret none .w64 2⟩] }

theorem avx2_rejected_on_baseline :
    validateMirFn baseline64 avx2Mir = .error (.unsupportedFeature 0 .avx2) := rfl

/-- Negative validator witness: `jcc` with no preceding flag definition rejects. -/
def staleFlagMir : MirFn :=
  { name := "stale", params := [], retWidth := .w64, entry := 0,
    blocks := [⟨0, [], .jcc .cCarry 1 1 1⟩, ⟨1, [], .ret none .w64 2⟩] }

theorem stale_flag_rejected :
    validateMirFn baseline64 staleFlagMir = .error (.staleFlag 0) := rfl

/-- Negative validator witness: second flag-writing op before consuming required flags rejects. -/
def flagClobberMir : MirFn :=
  { name := "clobber", params := [(0, .w8, false), (1, .w8, false)], retWidth := .w8, entry := 0,
    blocks := [⟨0, [.add 2 0 1 .w8 true 1, .add 3 0 1 .w8 false 2], .jcc .cCarry 1 1 3⟩,
               ⟨1, [], .ret none .w8 4⟩] }

theorem flag_clobber_rejected :
    validateMirFn baseline64 flagClobberMir = .error (.flagClobber 0) := rfl

end Mir
