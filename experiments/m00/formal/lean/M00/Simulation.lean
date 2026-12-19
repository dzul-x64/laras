/-
  G2 simulation: the lowered x86-64 subset realizes the frozen contract.

  The proof composes explicit machine steps over `MStepStar`; every step is
  justified by one instruction lemma, so the simulation is a checked chain
  rather than a test over sample inputs.
-/
import M00.Machine

namespace M00

/-- A running state with the given register file at a program counter. -/
def S (rf : RegFile) (pc : Nat) : MState := { rf := rf, pc := pc, outcome := none }

/-- The all-zero register file used at entry; the program loads its inputs. -/
def rf0 : RegFile := { rax := ⟨fun _ => 0⟩, rbx := ⟨fun _ => 0⟩, flags := { cf := false, of := false } }

theorem initState_eq : initState = S rf0 0 := rfl

theorem step_movAl {prog : List Instr} {rf : RegFile} {pc : Nat} {v : U8}
    (h : prog[pc]? = some (.movAl v)) :
    mstep prog (S rf pc) = S { rf with rax := rf.rax.writeAl v } (pc + 1) := by
  simp [mstep, S, Instr.exec, h]

theorem step_movBl {prog : List Instr} {rf : RegFile} {pc : Nat} {v : U8}
    (h : prog[pc]? = some (.movBl v)) :
    mstep prog (S rf pc) = S { rf with rbx := rf.rbx.writeAl v } (pc + 1) := by
  simp [mstep, S, Instr.exec, h]

theorem step_addAlBl {prog : List Instr} {rf : RegFile} {pc : Nat}
    (h : prog[pc]? = some .addAlBl) :
    mstep prog (S rf pc) = S (addAlBlOp rf) (pc + 1) := by
  simp [mstep, S, Instr.exec, h]

theorem step_jc_true {prog : List Instr} {rf : RegFile} {pc : Nat} {rel : U8}
    (h : prog[pc]? = some (.jc rel)) (hcf : rf.flags.cf = true) :
    mstep prog (S rf pc) = S rf (pc + (1 + rel.val)) := by
  simp [mstep, S, Instr.exec, h, hcf]

theorem step_jc_false {prog : List Instr} {rf : RegFile} {pc : Nat} {rel : U8}
    (h : prog[pc]? = some (.jc rel)) (hcf : rf.flags.cf = false) :
    mstep prog (S rf pc) = S rf (pc + 1) := by
  simp [mstep, S, Instr.exec, h, hcf]

theorem step_ret {prog : List Instr} {rf : RegFile} {pc : Nat}
    (h : prog[pc]? = some .ret) :
    mstep prog (S rf pc) = { rf := rf, pc := pc, outcome := some (.value rf.rax.al) } := by
  simp [mstep, S, Instr.exec, h]

theorem step_trap {prog : List Instr} {rf : RegFile} {pc : Nat}
    (h : prog[pc]? = some .trap) :
    mstep prog (S rf pc) = { rf := rf, pc := pc, outcome := some (.trap .overflow) } := by
  simp [mstep, S, Instr.exec, h]

/-- Checked outcome when the exact sum fits. -/
theorem checkedOutcome_eq_value (a b : U8) (h : a.val + b.val < 256) :
    checkedOutcome a b = .value ⟨a.val + b.val, h⟩ := by
  simp [checkedOutcome, h]

/-- Checked outcome when the exact sum does not fit. -/
theorem checkedOutcome_eq_trap (a b : U8) (h : ¬ a.val + b.val < 256) :
    checkedOutcome a b = .trap .overflow := by
  simp [checkedOutcome, h]

/-- Wrapping outcome is the residue. -/
theorem wrappingOutcome_eq (a b : U8) :
    wrappingOutcome a b = .value ⟨(a.val + b.val) % 256, Nat.mod_lt _ (by decide)⟩ := rfl

/-- The checked sequence reaches the checked outcome for every input pair. -/
theorem checked_simulation (a b : U8) :
    ∃ s, MStepStar (checkedProg a b) initState s ∧ s.outcome = some (checkedOutcome a b).toExec := by
  by_cases h : a.val + b.val < 256
  · have hcf : decide (256 ≤ a.val + b.val) = false := by
      rw [decide_eq_false_iff_not]
      omega
    have hmod : (a.val + b.val) % 256 = a.val + b.val := Nat.mod_eq_of_lt h
    let rf1 : RegFile := { rf0 with rax := rf0.rax.writeAl a }
    let rf2 : RegFile := { rf1 with rbx := rf1.rbx.writeAl b }
    let rf3 : RegFile := addAlBlOp rf2
    let sfin : MState := { rf := rf3, pc := 4, outcome := some (.value rf3.rax.al) }
    have c1 : MStep (checkedProg a b) initState (S rf1 1) :=
      MStep.step (by
        rw [initState_eq]
        exact step_movAl (rf := rf0) (pc := 0) (v := a) (by rfl))
    have c2 : MStep (checkedProg a b) (S rf1 1) (S rf2 2) :=
      MStep.step (step_movBl (rf := rf1) (pc := 1) (v := b) (by rfl))
    have c3 : MStep (checkedProg a b) (S rf2 2) (S rf3 3) :=
      MStep.step (step_addAlBl (rf := rf2) (pc := 2) (by rfl))
    have c4 : MStep (checkedProg a b) (S rf3 3) (S rf3 4) :=
      MStep.step (step_jc_false (rf := rf3) (pc := 3) (rel := 1) (by rfl) (by
        simp [rf3, addAlBlOp, rf2, rf1, rf0, hcf]))
    have c5 : MStep (checkedProg a b) (S rf3 4) sfin :=
      MStep.step (step_ret (rf := rf3) (pc := 4) (by rfl))
    refine ⟨sfin, ?_, ?_⟩
    · exact MStepStar.head c1 (MStepStar.head c2 (MStepStar.head c3 (MStepStar.head c4 (MStepStar.head c5 (MStepStar.refl _)))))
    · simp [sfin, rf3, addAlBlOp, rf2, rf1, rf0, hmod, checkedOutcome_eq_value a b h, Outcome.toExec]
  · have hge : 256 ≤ a.val + b.val := by omega
    have hcf : decide (256 ≤ a.val + b.val) = true := by
      rw [decide_eq_true_eq]
      exact hge
    let rf1 : RegFile := { rf0 with rax := rf0.rax.writeAl a }
    let rf2 : RegFile := { rf1 with rbx := rf1.rbx.writeAl b }
    let rf3 : RegFile := addAlBlOp rf2
    let sfin : MState := { rf := rf3, pc := 5, outcome := some (.trap .overflow) }
    have c1 : MStep (checkedProg a b) initState (S rf1 1) :=
      MStep.step (by
        rw [initState_eq]
        exact step_movAl (rf := rf0) (pc := 0) (v := a) (by rfl))
    have c2 : MStep (checkedProg a b) (S rf1 1) (S rf2 2) :=
      MStep.step (step_movBl (rf := rf1) (pc := 1) (v := b) (by rfl))
    have c3 : MStep (checkedProg a b) (S rf2 2) (S rf3 3) :=
      MStep.step (step_addAlBl (rf := rf2) (pc := 2) (by rfl))
    have c4 : MStep (checkedProg a b) (S rf3 3) (S rf3 5) :=
      MStep.step (step_jc_true (rf := rf3) (pc := 3) (rel := 1) (by rfl) (by
        simp [rf3, addAlBlOp, rf2, rf1, rf0, hcf]))
    have c5 : MStep (checkedProg a b) (S rf3 5) sfin :=
      MStep.step (step_trap (rf := rf3) (pc := 5) (by rfl))
    refine ⟨sfin, ?_, ?_⟩
    · exact MStepStar.head c1 (MStepStar.head c2 (MStepStar.head c3 (MStepStar.head c4 (MStepStar.head c5 (MStepStar.refl _)))))
    · simp [sfin, checkedOutcome_eq_trap a b h, Outcome.toExec]

/-- The wrapping sequence reaches the wrapping outcome for every input pair. -/
theorem wrapping_simulation (a b : U8) :
    ∃ s, MStepStar (wrappingProg a b) initState s ∧ s.outcome = some (wrappingOutcome a b).toExec := by
  let rf1 : RegFile := { rf0 with rax := rf0.rax.writeAl a }
  let rf2 : RegFile := { rf1 with rbx := rf1.rbx.writeAl b }
  let rf3 : RegFile := addAlBlOp rf2
  let sfin : MState := { rf := rf3, pc := 3, outcome := some (.value rf3.rax.al) }
  have c1 : MStep (wrappingProg a b) initState (S rf1 1) :=
    MStep.step (by
      rw [initState_eq]
      exact step_movAl (rf := rf0) (pc := 0) (v := a) (by rfl))
  have c2 : MStep (wrappingProg a b) (S rf1 1) (S rf2 2) :=
    MStep.step (step_movBl (rf := rf1) (pc := 1) (v := b) (by rfl))
  have c3 : MStep (wrappingProg a b) (S rf2 2) (S rf3 3) :=
    MStep.step (step_addAlBl (rf := rf2) (pc := 2) (by rfl))
  have c4 : MStep (wrappingProg a b) (S rf3 3) sfin :=
    MStep.step (step_ret (rf := rf3) (pc := 3) (by rfl))
  refine ⟨sfin, ?_, ?_⟩
  · exact MStepStar.head c1 (MStepStar.head c2 (MStepStar.head c3 (MStepStar.head c4 (MStepStar.refl _))))
  · simp [sfin, rf3, addAlBlOp, rf2, rf1, rf0, wrappingOutcome_eq, Outcome.toExec]

/-- Machine faults are unreachable for accepted checked programs. -/
theorem checked_no_fault (a b : U8) :
    ∃ s, MStepStar (checkedProg a b) initState s ∧ ∀ f, s.outcome ≠ some (.fault f) := by
  obtain ⟨s, hs, ho⟩ := checked_simulation a b
  refine ⟨s, hs, ?_⟩
  intro f hf
  rw [ho] at hf
  cases h : checkedOutcome a b <;> simp [h, Outcome.toExec] at hf

/-- Machine faults are unreachable for accepted wrapping programs. -/
theorem wrapping_no_fault (a b : U8) :
    ∃ s, MStepStar (wrappingProg a b) initState s ∧ ∀ f, s.outcome ≠ some (.fault f) := by
  obtain ⟨s, hs, ho⟩ := wrapping_simulation a b
  refine ⟨s, hs, ?_⟩
  intro f hf
  rw [ho] at hf
  cases h : wrappingOutcome a b <;> simp [h, Outcome.toExec] at hf

/-- The observation relation holds at the end of the checked sequence. -/
theorem checked_observes (a b : U8) :
    ∃ s, MStepStar (checkedProg a b) initState s ∧ ObservedBy (checkedOutcome a b) s :=
  checked_simulation a b

/-- The observation relation holds at the end of the wrapping sequence. -/
theorem wrapping_observes (a b : U8) :
    ∃ s, MStepStar (wrappingProg a b) initState s ∧ ObservedBy (wrappingOutcome a b) s :=
  wrapping_simulation a b

end M00
