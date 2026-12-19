/-
  G4: real x86-64 bytes for the supported instruction forms, a narrow
  decoder with offsets, and a checked decode-after-encode theorem.
-/
import M00.Machine

namespace M00

/-- Byte length of each supported instruction form. -/
def instrLen : Instr → Nat
  | .movAl _ => 2
  | .movBl _ => 2
  | .addAlBl => 2
  | .jc _ => 2
  | .ret => 1
  | .trap => 1

/-- Real x86-64 encodings: B0 ib (mov al, imm8), B3 ib (mov bl, imm8),
00 D8 (add al, bl), 72 cb (jb rel8), C3 (ret), CC (int3, the designated
trap marker of the bounded model). -/
def encodeInstr : Instr → List U8
  | .movAl v => [0xB0, v]
  | .movBl v => [0xB3, v]
  | .addAlBl => [0x00, 0xD8]
  | .jc rel => [0x72, rel]
  | .ret => [0xC3]
  | .trap => [0xCC]

/-- Concatenated program bytes. -/
def encodeProgram (p : List Instr) : List U8 := p.flatMap encodeInstr

/-- One decoded instruction with its offset and length. -/
structure Decoded where
  offset : Nat
  instr : Instr
  len : Nat
  deriving Repr, DecidableEq

/-- Narrow decoder for the supported forms.  Any other byte rejects. -/
def decodeStep : List U8 → Option (Instr × Nat × List U8)
  | b0 :: rest =>
    if b0 = 0xC3 then some (.ret, 1, rest)
    else if b0 = 0xCC then some (.trap, 1, rest)
    else
      match rest with
      | b1 :: rest' =>
        if b0 = 0xB0 then some (.movAl b1, 2, rest')
        else if b0 = 0xB3 then some (.movBl b1, 2, rest')
        else if b0 = 0x00 then
          if b1 = 0xD8 then some (.addAlBl, 2, rest') else none
        else if b0 = 0x72 then some (.jc b1, 2, rest')
        else none
      | [] => none
  | [] => none

/-- Decode a bounded byte region from a given offset, consuming at most
`fuel` instructions.  Leftover bytes reject. -/
def decodeProgramAux (off : Nat) : Nat → List U8 → Option (List Decoded)
  | 0, bs => if bs = [] then some [] else none
  | n + 1, bs =>
    match bs with
    | [] => some []
    | _ =>
      match decodeStep bs with
      | none => none
      | some (i, len, rest) =>
        match decodeProgramAux (off + len) n rest with
        | none => none
        | some ds => some (⟨off, i, len⟩ :: ds)

/-- Decode the whole byte list from entry offset 0. -/
def decodeProgram (bs : List U8) : Option (List Decoded) :=
  decodeProgramAux 0 bs.length bs

/-- Expected decoded layout of a program starting at an offset. -/
def decodedOf (off : Nat) : List Instr → List Decoded
  | [] => []
  | i :: rest => ⟨off, i, instrLen i⟩ :: decodedOf (off + instrLen i) rest

/-- One encoded instruction followed by any bytes decodes to itself. -/
theorem decodeStep_append (i : Instr) (rest : List U8) :
    decodeStep (encodeInstr i ++ rest) = some (i, instrLen i, rest) := by
  cases i <;> rfl

/-- Unfolding one supported instruction at the head of a byte region. -/
theorem decodeProgramAux_cons (off n : Nat) (i : Instr) (rest : List U8) :
    decodeProgramAux off (n + 1) (encodeInstr i ++ rest) =
      (match decodeProgramAux (off + instrLen i) n rest with
       | none => none
       | some ds => some (⟨off, i, instrLen i⟩ :: ds)) := by
  cases i <;> rfl

/-- Decoding is the inverse of encoding.  The fuel is written as the number
of remaining instructions plus slack, so one step always leaves the same
shape for the induction hypothesis. -/
theorem decodeProgramAux_encode_extra (p : List Instr) (off k : Nat) :
    decodeProgramAux off (p.length + k) (encodeProgram p) = some (decodedOf off p) := by
  induction p generalizing off k with
  | nil =>
    simp only [List.length_nil, Nat.zero_add, encodeProgram, List.flatMap_nil,
      decodedOf]
    cases k <;> rfl
  | cons i rest ih =>
    have hfuel : (i :: rest).length + k = (rest.length + k) + 1 := by
      simp
      omega
    rw [hfuel]
    simp only [encodeProgram, List.flatMap_cons]
    rw [decodeProgramAux_cons]
    rw [show List.flatMap encodeInstr rest = encodeProgram rest from rfl]
    rw [ih (off + instrLen i) k]
    rfl

/-- Encoding never shrinks: one fuel unit per byte is enough. -/
theorem encode_length_ge (p : List Instr) : p.length ≤ (encodeProgram p).length := by
  induction p with
  | nil => simp
  | cons i rest ih =>
    have h1 : 1 ≤ (encodeInstr i).length := by cases i <;> simp [encodeInstr]
    have h2 : rest.length ≤ (List.flatMap encodeInstr rest).length := ih
    simp only [List.length_cons, encodeProgram, List.flatMap_cons, List.length_append]
    omega

/-- Decoding the encoded program yields the expected layout at offset 0. -/
theorem decodeProgram_encode (p : List Instr) :
    decodeProgram (encodeProgram p) = some (decodedOf 0 p) := by
  unfold decodeProgram
  obtain ⟨k, hk⟩ := Nat.le.dest (encode_length_ge p)
  rw [← hk]
  exact decodeProgramAux_encode_extra p 0 k

/-- Fetch the decoded instruction whose start byte offset equals `off`.
Any interior offset or out-of-range offset returns `none`. -/
def fetchAtOffset : List Decoded → Nat → Option Decoded
  | [], _ => none
  | d :: rest, off => if d.offset = off then some d else fetchAtOffset rest off

/-- One byte-offset machine step over decoded instructions.
- Absent fetch at `s.pc` halts with `.fault .invalidPc`.
- `jc rel` decodes `rel` as signed `rel8`: negative (backwards) displacements
  or targets that do not land on a valid decoded instruction boundary halt with
  `.fault .badTarget`. -/
def stepDecoded (ds : List Decoded) (s : MState) : MState :=
  match s.outcome with
  | some _ => s
  | none =>
    match fetchAtOffset ds s.pc with
    | none => { s with outcome := some (.fault .invalidPc) }
    | some d =>
      match d.instr with
      | .movAl v =>
        { rf := { s.rf with rax := s.rf.rax.writeAl v }, pc := d.offset + d.len, outcome := none }
      | .movBl v =>
        { rf := { s.rf with rbx := s.rf.rbx.writeAl v }, pc := d.offset + d.len, outcome := none }
      | .addAlBl =>
        { rf := addAlBlOp s.rf, pc := d.offset + d.len, outcome := none }
      | .jc rel =>
        if s.rf.flags.cf then
          let disp := signedRel8 rel
          if disp < 0 then
            { s with outcome := some (.fault .badTarget) }
          else
            let target := d.offset + d.len + disp.toNat
            match fetchAtOffset ds target with
            | none => { s with outcome := some (.fault .badTarget) }
            | some _ => { rf := s.rf, pc := target, outcome := none }
        else
          { rf := s.rf, pc := d.offset + d.len, outcome := none }
      | .ret =>
        { rf := s.rf, pc := d.offset, outcome := some (.value s.rf.rax.al) }
      | .trap =>
        { rf := s.rf, pc := d.offset, outcome := some (.trap .overflow) }

inductive MStepDecoded (ds : List Decoded) : MState → MState → Prop where
  | step {s s' : MState} (h : stepDecoded ds s = s') : MStepDecoded ds s s'

inductive MStepDecodedStar (ds : List Decoded) : MState → MState → Prop where
  | refl (s : MState) : MStepDecodedStar ds s s
  | head {s s' s'' : MState} (h : MStepDecoded ds s s') (hs : MStepDecodedStar ds s' s'') :
      MStepDecodedStar ds s s''

/-- Byte-offset execution of `checkedProg` agrees with `checkedOutcome` for all
`u8` input pairs and never produces a machine fault. -/
theorem byte_checked_simulation (a b : U8) :
    ∃ s, MStepDecodedStar (decodedOf 0 (checkedProg a b)) initState s ∧
      s.outcome = some (checkedOutcome a b).toExec := by
  let ds := decodedOf 0 (checkedProg a b)
  let rf0 : RegFile := initState.rf
  let rf1 : RegFile := { rf0 with rax := rf0.rax.writeAl a }
  let rf2 : RegFile := { rf1 with rbx := rf1.rbx.writeAl b }
  let rf3 : RegFile := addAlBlOp rf2
  have c1 : MStepDecoded ds initState { rf := rf1, pc := 2, outcome := none } :=
    MStepDecoded.step (by rfl)
  have c2 : MStepDecoded ds { rf := rf1, pc := 2, outcome := none } { rf := rf2, pc := 4, outcome := none } :=
    MStepDecoded.step (by rfl)
  have c3 : MStepDecoded ds { rf := rf2, pc := 4, outcome := none } { rf := rf3, pc := 6, outcome := none } :=
    MStepDecoded.step (by rfl)
  by_cases h : a.val + b.val < 256
  · have hcf : decide (256 ≤ a.val + b.val) = false := by
      rw [decide_eq_false_iff_not]
      omega
    have hmod : (a.val + b.val) % 256 = a.val + b.val := Nat.mod_eq_of_lt h
    have c4 : MStepDecoded ds { rf := rf3, pc := 6, outcome := none } { rf := rf3, pc := 8, outcome := none } :=
      MStepDecoded.step (by
        simp [stepDecoded, ds, fetchAtOffset, decodedOf, checkedProg, instrLen,
              rf3, addAlBlOp, rf2, rf1, rf0, initState, hcf])
    have c5 : MStepDecoded ds { rf := rf3, pc := 8, outcome := none }
        { rf := rf3, pc := 8, outcome := some (.value rf3.rax.al) } :=
      MStepDecoded.step (by rfl)
    refine ⟨{ rf := rf3, pc := 8, outcome := some (.value rf3.rax.al) }, ?_, ?_⟩
    · exact MStepDecodedStar.head c1 (MStepDecodedStar.head c2 (MStepDecodedStar.head c3
        (MStepDecodedStar.head c4 (MStepDecodedStar.head c5 (MStepDecodedStar.refl _)))))
    · simp [rf3, addAlBlOp, rf2, rf1, rf0, initState, hmod, checkedOutcome, h, Outcome.toExec]
  · have hge : 256 ≤ a.val + b.val := by omega
    have hcf : decide (256 ≤ a.val + b.val) = true := by
      rw [decide_eq_true_eq]
      exact hge
    have c4 : MStepDecoded ds { rf := rf3, pc := 6, outcome := none } { rf := rf3, pc := 9, outcome := none } :=
      MStepDecoded.step (by
        simp [stepDecoded, ds, fetchAtOffset, decodedOf, checkedProg, instrLen,
              signedRel8, rf3, addAlBlOp, rf2, rf1, rf0, initState, hcf])
    have c5 : MStepDecoded ds { rf := rf3, pc := 9, outcome := none }
        { rf := rf3, pc := 9, outcome := some (.trap .overflow) } :=
      MStepDecoded.step (by rfl)
    refine ⟨{ rf := rf3, pc := 9, outcome := some (.trap .overflow) }, ?_, ?_⟩
    · exact MStepDecodedStar.head c1 (MStepDecodedStar.head c2 (MStepDecodedStar.head c3
        (MStepDecodedStar.head c4 (MStepDecodedStar.head c5 (MStepDecodedStar.refl _)))))
    · simp [checkedOutcome, h, Outcome.toExec]

/-- Byte-offset execution of `wrappingProg` agrees with `wrappingOutcome` for all
`u8` input pairs and never produces a machine fault. -/
theorem byte_wrapping_simulation (a b : U8) :
    ∃ s, MStepDecodedStar (decodedOf 0 (wrappingProg a b)) initState s ∧
      s.outcome = some (wrappingOutcome a b).toExec := by
  let ds := decodedOf 0 (wrappingProg a b)
  let rf0 : RegFile := initState.rf
  let rf1 : RegFile := { rf0 with rax := rf0.rax.writeAl a }
  let rf2 : RegFile := { rf1 with rbx := rf1.rbx.writeAl b }
  let rf3 : RegFile := addAlBlOp rf2
  have c1 : MStepDecoded ds initState { rf := rf1, pc := 2, outcome := none } :=
    MStepDecoded.step (by rfl)
  have c2 : MStepDecoded ds { rf := rf1, pc := 2, outcome := none } { rf := rf2, pc := 4, outcome := none } :=
    MStepDecoded.step (by rfl)
  have c3 : MStepDecoded ds { rf := rf2, pc := 4, outcome := none } { rf := rf3, pc := 6, outcome := none } :=
    MStepDecoded.step (by rfl)
  have c4 : MStepDecoded ds { rf := rf3, pc := 6, outcome := none }
      { rf := rf3, pc := 6, outcome := some (.value rf3.rax.al) } :=
    MStepDecoded.step (by rfl)
  refine ⟨{ rf := rf3, pc := 6, outcome := some (.value rf3.rax.al) }, ?_, ?_⟩
  · exact MStepDecodedStar.head c1 (MStepDecodedStar.head c2 (MStepDecodedStar.head c3
      (MStepDecodedStar.head c4 (MStepDecodedStar.refl _))))
  · simp [rf3, addAlBlOp, rf2, rf1, rf0, initState, wrappingOutcome, Outcome.toExec]

end M00
