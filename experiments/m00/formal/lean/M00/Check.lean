/-
  G6: the byte-ingestion path used by the runnable checker.

  The checker executable parses lines of the form
  `<op> <a> <b> <hexbytes>` and calls the proved validator.  Parsing is a
  bounded host adapter; the theorem below states exactly how the adapter
  hands the parsed fixture to `validate`.
-/
import M00.Validator

namespace M00

/-- Bounded decimal-to-u8 conversion. -/
def toU8 (n : Nat) : Option U8 := if h : n < 256 then some ⟨n, h⟩ else none

/-- Operation spelling in an artifact line. -/
def parseOp (s : String) : Option Op :=
  if s = "checked" then some .checkedAdd
  else if s = "wrapping" then some .wrappingAdd
  else none

/-- One hexadecimal digit. -/
def hexDigit (c : Char) : Option Nat :=
  if '0' ≤ c && c ≤ '9' then some (c.toNat - '0'.toNat)
  else if 'a' ≤ c && c ≤ 'f' then some (10 + (c.toNat - 'a'.toNat))
  else if 'A' ≤ c && c ≤ 'F' then some (10 + (c.toNat - 'A'.toNat))
  else none

/-- Pairs of hexadecimal digits to bytes. -/
def parseHex : List Char → Option (List U8)
  | [] => some []
  | c1 :: c2 :: rest =>
    match hexDigit c1, hexDigit c2, parseHex rest with
    | some h1, some h2, some rest' => (toU8 (h1 * 16 + h2)).map (· :: rest')
    | _, _, _ => none
  | [_] => none

/-- Parse one artifact line into an intent plus emitted bytes. -/
def parseLine (line : String) : Option (Op × U8 × U8 × List U8) :=
  match line.splitOn " " with
  | [opS, aS, bS, hexS] =>
    match parseOp opS, aS.toNat? >>= toU8, bS.toNat? >>= toU8, parseHex hexS.toList with
    | some op, some a, some b, some bytes => some (op, a, b, bytes)
    | _, _, _, _ => none
  | _ => none

/-- The checker's per-line decision. -/
def checkLine (line : String) : Bool :=
  match parseLine line with
  | none => false
  | some (op, a, b, bytes) => validate op a b bytes

/-- Once a line parses, the checker is exactly the validator on the intent
and the bytes; no hash or emitter metadata participates in acceptance. -/
theorem checkLine_eq_validate {line : String} {op : Op} {a b : U8} {bytes : List U8}
    (h : parseLine line = some (op, a, b, bytes)) :
    checkLine line = validate op a b bytes := by
  simp [checkLine, h]

/-- Accepted artifact lines carry the G5 soundness statement. -/
theorem checkLine_sound {line : String} {op : Op} {a b : U8} {bytes : List U8}
    (h : parseLine line = some (op, a, b, bytes)) (hok : checkLine line = true) :
    ∃ ds s, decodeProgram bytes = some ds ∧
      ds.map (·.instr) = program op a b ∧
      MStepStar (program op a b) initState s ∧
      s.outcome = some (applyOp op a b) := by
  rw [checkLine_eq_validate h] at hok
  exact validate_sound hok

end M00
