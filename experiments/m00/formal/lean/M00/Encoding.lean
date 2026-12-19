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

end M00
