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

/-- Control-transfer check: a checked program branches exactly to its trap
location; a wrapping program has no branch at all. -/
def branchOK (op : Op) (ds : List Decoded) : Bool :=
  match op with
  | .wrappingAdd => (jcEntry ds).isNone
  | .checkedAdd =>
    match jcEntry ds, trapEntry ds with
    | some j, some t =>
      match j.instr with
      | .jc rel => j.offset + j.len + rel.val == t.offset
      | _ => false
    | _, _ => false

/-- Acceptance: the whole byte list decodes at entry 0, the decoded
instructions are exactly the intent's program, and control transfer is
consistent with the operation. -/
def validate (op : Op) (a b : U8) (bytes : List U8) : Bool :=
  match decodeProgram bytes with
  | none => false
  | some ds => decide (ds.map (·.instr) = program op a b) && branchOK op ds

/-- Accepted bytes decode to exactly the intended program. -/
theorem validate_decode {op : Op} {a b : U8} {bytes : List U8}
    (h : validate op a b bytes = true) :
    ∃ ds, decodeProgram bytes = some ds ∧ ds.map (·.instr) = program op a b := by
  unfold validate at h
  cases hd : decodeProgram bytes with
  | none => simp [hd] at h
  | some ds =>
    simp only [hd, Bool.and_eq_true] at h
    exact ⟨ds, rfl, of_decide_eq_true h.1⟩

/-- Soundness: accepted bytes mean that executing their decoded instructions
reaches the contract outcome for the intent. -/
theorem validate_sound {op : Op} {a b : U8} {bytes : List U8}
    (h : validate op a b bytes = true) :
    ∃ ds s, decodeProgram bytes = some ds ∧
      ds.map (·.instr) = program op a b ∧
      MStepStar (program op a b) initState s ∧
      s.outcome = some (applyOp op a b) := by
  obtain ⟨ds, hdec, hmap⟩ := validate_decode h
  cases op with
  | checkedAdd =>
    obtain ⟨s, hs, ho⟩ := checked_simulation a b
    exact ⟨ds, s, hdec, hmap, hs, ho⟩
  | wrappingAdd =>
    obtain ⟨s, hs, ho⟩ := wrapping_simulation a b
    exact ⟨ds, s, hdec, hmap, hs, ho⟩

/-- Mapping decoded entries back to instructions recovers the program. -/
theorem map_instr_decodedOf (off : Nat) (p : List Instr) :
    (decodedOf off p).map (·.instr) = p := by
  induction p generalizing off with
  | nil => rfl
  | cons i rest ih => simp [decodedOf, ih]

/-- Acceptance from its three components. -/
theorem validate_accepts {op : Op} {a b : U8} {bytes : List U8} {ds : List Decoded}
    (hdec : decodeProgram bytes = some ds)
    (heq : ds.map (·.instr) = program op a b)
    (hb : branchOK op ds = true) :
    validate op a b bytes = true := by
  unfold validate
  rw [hdec]
  dsimp only
  rw [decide_eq_true heq, hb]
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

end M00
