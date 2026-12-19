/-
  G5: validate a bounded byte artifact against the proved intent.

  The validator decodes the exact byte region, requires the decoded
  instruction list to equal the intent's program, and requires the branch
  displacement to land on the designated trap location.  Its soundness
  theorem connects accepted bytes to the machine simulation.
-/
import M00.Encoding
import M00.Simulation

namespace M00

/-- First conditional branch in a decoded program, if any. -/
def jcEntry : List Decoded → Option Decoded
  | [] => none
  | d :: rest =>
    match d.instr with
    | .jc _ => some d
    | _ => jcEntry rest

/-- Designated trap location in a decoded program, if any. -/
def trapEntry : List Decoded → Option Decoded
  | [] => none
  | d :: rest =>
    match d.instr with
    | .trap => some d
    | _ => trapEntry rest

/-- Control-transfer check: a checked program uses a non-negative `rel8`
displacement whose byte target lands on a decoded instruction boundary equal
to the designated trap location; a wrapping program has no branch at all. -/
def branchOK (op : Op) (ds : List Decoded) : Bool :=
  match op with
  | .wrappingAdd => (jcEntry ds).isNone
  | .checkedAdd =>
    match jcEntry ds, trapEntry ds with
    | some j, some t =>
      match j.instr with
      | .jc rel =>
        let disp := signedRel8 rel
        if disp < 0 then false
        else
          let target := j.offset + j.len + disp.toNat
          (target == t.offset) && (fetchAtOffset ds target == some t)
      | _ => false
    | _, _ => false

/-- Acceptance: the whole byte list decodes at entry 0, the decoded
instructions are exactly the intent's program, flag liveness/no-clobber
discipline holds, and control transfer is consistent with the operation. -/
def validate (op : Op) (a b : U8) (bytes : List U8) : Bool :=
  match decodeProgram bytes with
  | none => false
  | some ds =>
    decide (ds.map (·.instr) = program op a b) &&
      flagDisciplineOK (ds.map (·.instr)) &&
      branchOK op ds

/-- Accepted bytes decode to exactly the intended program. -/
theorem validate_decode {op : Op} {a b : U8} {bytes : List U8}
    (h : validate op a b bytes = true) :
    ∃ ds, decodeProgram bytes = some ds ∧ ds.map (·.instr) = program op a b := by
  unfold validate at h
  cases hd : decodeProgram bytes with
  | none => simp [hd] at h
  | some ds =>
    simp only [hd, Bool.and_eq_true] at h
    exact ⟨ds, rfl, of_decide_eq_true h.1.1⟩

/-- Decode determinism: if a byte list decodes to `ds`, it equals `decodedOf 0`
of its mapped instruction list. -/
theorem decodeProgramAux_eq_decodedOf {off n : Nat} {bs : List U8} {ds : List Decoded}
    (h : decodeProgramAux off n bs = some ds) :
    ds = decodedOf off (ds.map (·.instr)) := by
  induction n generalizing off bs ds with
  | zero =>
    unfold decodeProgramAux at h
    split at h
    · cases h; rfl
    · cases h
  | succ n ih =>
    unfold decodeProgramAux at h
    cases bs with
    | nil => cases h; rfl
    | cons b rest =>
      cases hstep : decodeStep (b :: rest) with
      | none => simp [hstep] at h
      | some triple =>
        rcases triple with ⟨i, len, rest'⟩
        have hlen : len = instrLen i := by
          unfold decodeStep at hstep
          by_cases h1 : b = 0xC3
          · simp [h1] at hstep; rcases hstep with ⟨rfl, rfl, rfl⟩; rfl
          · by_cases h2 : b = 0xCC
            · simp [h2] at hstep; rcases hstep with ⟨rfl, rfl, rfl⟩; rfl
            · cases rest with
              | nil => simp [h1, h2] at hstep
              | cons b1 rest'' =>
                by_cases h3 : b = 0xB0
                · simp [h3] at hstep; rcases hstep with ⟨rfl, rfl, rfl⟩; rfl
                · by_cases h4 : b = 0xB3
                  · simp [h4] at hstep; rcases hstep with ⟨rfl, rfl, rfl⟩; rfl
                  · by_cases h5 : b = 0x00
                    · by_cases h6 : b1 = 0xD8
                      · simp [h5, h6] at hstep; rcases hstep with ⟨rfl, rfl, rfl⟩; rfl
                      · simp [h5, h6] at hstep
                    · by_cases h7 : b = 0x72
                      · simp [h7] at hstep; rcases hstep with ⟨rfl, rfl, rfl⟩; rfl
                      · simp [h1, h2, h3, h4, h5, h7] at hstep
        simp only [hstep] at h
        cases hrec : decodeProgramAux (off + len) n rest' with
        | none => simp [hrec] at h
        | some ds' =>
          simp only [hrec, Option.some.injEq] at h
          subst h hlen
          simp only [List.map_cons, decodedOf]
          exact congrArg (⟨off, i, instrLen i⟩ :: ·) (ih hrec)

/-- Soundness: accepted bytes mean that executing their decoded instructions
(under both instruction-index and byte-offset models) reaches the contract
outcome with zero machine faults. -/
theorem validate_sound {op : Op} {a b : U8} {bytes : List U8}
    (h : validate op a b bytes = true) :
    ∃ ds s sb, decodeProgram bytes = some ds ∧
      ds.map (·.instr) = program op a b ∧
      MStepStar (program op a b) initState s ∧
      s.outcome = some (applyOp op a b).toExec ∧
      MStepDecodedStar ds initState sb ∧
      sb.outcome = some (applyOp op a b).toExec := by
  obtain ⟨ds, hdec, hmap⟩ := validate_decode h
  have hds : ds = decodedOf 0 (program op a b) := by
    rw [← hmap]
    exact decodeProgramAux_eq_decodedOf hdec
  subst hds
  cases op with
  | checkedAdd =>
    obtain ⟨s, hs, ho⟩ := checked_simulation a b
    obtain ⟨sb, hsb, hob⟩ := byte_checked_simulation a b
    exact ⟨decodedOf 0 (program .checkedAdd a b), s, sb, hdec, hmap, hs, ho, hsb, hob⟩
  | wrappingAdd =>
    obtain ⟨s, hs, ho⟩ := wrapping_simulation a b
    obtain ⟨sb, hsb, hob⟩ := byte_wrapping_simulation a b
    exact ⟨decodedOf 0 (program .wrappingAdd a b), s, sb, hdec, hmap, hs, ho, hsb, hob⟩

/-- Mapping decoded entries back to instructions recovers the program. -/
theorem map_instr_decodedOf (off : Nat) (p : List Instr) :
    (decodedOf off p).map (·.instr) = p := by
  induction p generalizing off with
  | nil => rfl
  | cons i rest ih => simp [decodedOf, ih]

/-- Acceptance from its components. -/
theorem validate_accepts {op : Op} {a b : U8} {bytes : List U8} {ds : List Decoded}
    (hdec : decodeProgram bytes = some ds)
    (heq : ds.map (·.instr) = program op a b)
    (hf : flagDisciplineOK (program op a b) = true)
    (hb : branchOK op ds = true) :
    validate op a b bytes = true := by
  unfold validate
  rw [hdec]
  dsimp only
  rw [decide_eq_true heq, heq, hf, hb]
  rfl

/-- Rejection when the decoded instructions differ from the intent. -/
theorem validate_rejects {op : Op} {a b : U8} {bytes : List U8} {ds : List Decoded}
    (hdec : decodeProgram bytes = some ds)
    (hne : ds.map (·.instr) ≠ program op a b) :
    validate op a b bytes = false := by
  unfold validate
  rw [hdec]
  dsimp only
  rw [decide_eq_false hne]
  rfl

/-- The validator accepts the bytes the encoder produces for the intent. -/
theorem validate_program (op : Op) (a b : U8) :
    validate op a b (encodeProgram (program op a b)) = true := by
  apply validate_accepts (ds := decodedOf 0 (program op a b)) (decodeProgram_encode (p := program op a b))
  · exact map_instr_decodedOf 0 _
  · cases op <;> rfl
  · cases op <;> rfl

/-- Swapping the checked artifact under the wrapping intent is rejected. -/
theorem swap_checked_under_wrapping (a b : U8) :
    validate .wrappingAdd a b (encodeProgram (checkedProg a b)) = false := by
  apply validate_rejects (ds := decodedOf 0 (checkedProg a b)) (decodeProgram_encode (p := checkedProg a b))
  rw [map_instr_decodedOf]
  simp [program, checkedProg, wrappingProg]

/-- Swapping the wrapping artifact under the checked intent is rejected. -/
theorem swap_wrapping_under_checked (a b : U8) :
    validate .checkedAdd a b (encodeProgram (wrappingProg a b)) = false := by
  apply validate_rejects (ds := decodedOf 0 (wrappingProg a b)) (decodeProgram_encode (p := wrappingProg a b))
  rw [map_instr_decodedOf]
  simp [program, checkedProg, wrappingProg]

/-- A redirected branch (displacement 0 instead of 1) is rejected even though
the instruction list otherwise matches. -/
theorem redirect_rejected (a b : U8) :
    validate .checkedAdd a b
      (encodeProgram [.movAl a, .movBl b, .addAlBl, .jc 0, .ret, .trap]) = false := by
  apply validate_rejects (ds := decodedOf 0 [.movAl a, .movBl b, .addAlBl, .jc 0, .ret, .trap])
    (decodeProgram_encode (p := [.movAl a, .movBl b, .addAlBl, .jc 0, .ret, .trap]))
  rw [map_instr_decodedOf]
  simp [program, checkedProg]

/-- A truncated artifact (missing trap byte) is rejected. -/
theorem truncated_rejected (a b : U8) :
    validate .checkedAdd a b
      (encodeProgram [.movAl a, .movBl b, .addAlBl, .jc 1, .ret]) = false := by
  apply validate_rejects (ds := decodedOf 0 [.movAl a, .movBl b, .addAlBl, .jc 1, .ret])
    (decodeProgram_encode (p := [.movAl a, .movBl b, .addAlBl, .jc 1, .ret]))
  rw [map_instr_decodedOf]
  simp [program, checkedProg]

/-- An unsupported instruction form (a disabled feature) is rejected. -/
theorem unsupported_rejected (a b : U8) :
    validate .wrappingAdd a b
      (encodeProgram [.movAl a, .movBl b, .addAlBl, .jc 1, .ret]) = false := by
  apply validate_rejects (ds := decodedOf 0 [.movAl a, .movBl b, .addAlBl, .jc 1, .ret])
    (decodeProgram_encode (p := [.movAl a, .movBl b, .addAlBl, .jc 1, .ret]))
  rw [map_instr_decodedOf]
  simp [program, wrappingProg]

/-- A backwards `rel8` branch (0xFE = -2) is rejected by `branchOK` directly. -/
theorem backwards_rel8_rejected (a b : U8) :
    branchOK .checkedAdd
      (decodedOf 0 [.movAl a, .movBl b, .addAlBl, .jc 0xFE, .ret, .trap]) = false := rfl

/-- A mixed-size sequence where `jc 1` lands inside `movAl 99` (byte 9) is
rejected by `branchOK`. -/
theorem interior_target_rejected (a b : U8) :
    branchOK .checkedAdd
      (decodedOf 0 [.movAl a, .movBl b, .addAlBl, .jc 1, .movAl 99, .trap]) = false := rfl

/-- Executing the backwards `rel8` branch on the byte-offset model halts with
`.fault .badTarget`, never `.trap .overflow`. -/
theorem byte_backwards_is_bad_target :
    let ds := decodedOf 0 [.movAl 255, .movBl 1, .addAlBl, .jc 0xFE, .ret, .trap]
    let rf1 : RegFile := { initState.rf with rax := initState.rf.rax.writeAl 255 }
    let rf2 : RegFile := { rf1 with rbx := rf1.rbx.writeAl 1 }
    let rf3 : RegFile := addAlBlOp rf2
    stepDecoded ds { rf := rf3, pc := 6, outcome := none } =
      { rf := rf3, pc := 6, outcome := some (.fault .badTarget) } := by
  rfl

end M00
