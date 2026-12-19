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

/-- Accepted artifact lines carry the G5 soundness statement (both
instruction-index and byte-offset execution, zero faults). -/
theorem checkLine_sound {line : String} {op : Op} {a b : U8} {bytes : List U8}
    (h : parseLine line = some (op, a, b, bytes)) (hok : checkLine line = true) :
    ∃ ds s sb, decodeProgram bytes = some ds ∧
      ds.map (·.instr) = program op a b ∧
      MStepStar (program op a b) initState s ∧
      s.outcome = some (applyOp op a b).toExec ∧
      MStepDecodedStar ds initState sb ∧
      sb.outcome = some (applyOp op a b).toExec := by
  rw [checkLine_eq_validate h] at hok
  exact validate_sound hok

/-- Expected exhaustive batch cardinality: `{checked, wrapping} × u8 × u8`. -/
def expectedBatchCount : Nat := 131072

/-- Bijective index into the `[0, 131072)` coverage bitset. -/
def caseIndex (op : Op) (a b : U8) : Nat :=
  (match op with | .checkedAdd => 0 | .wrappingAdd => 65536) + a.val * 256 + b.val

/-- Batch-acceptance rejection reasons. -/
inductive BatchError where
  | empty
  | blankLine (lineNo : Nat)
  | malformed (lineNo : Nat) (line : String)
  | rejected (lineNo : Nat) (line : String)
  | duplicate (lineNo : Nat) (op : Op) (a b : U8)
  | incomplete (accepted : Nat) (expected : Nat)
  deriving Repr, DecidableEq

/-- Validate a complete batch of lines:
- empty batch is rejected
- any blank line inside the batch is rejected
- every line must parse and satisfy `validate op a b bytes`
- every `(op, a, b)` pair may appear at most once
- exact count `expectedBatchCount` (131,072) is required, so by pigeonhole
  every pair in `{checked, wrapping} × [0..255] × [0..255]` is covered exactly once. -/
def checkBatch (lines : List String) : Except BatchError Nat :=
  if lines.isEmpty then
    .error .empty
  else
    let rec go (seen : Array Bool) (lineNo accepted : Nat) : List String → Except BatchError Nat
      | [] =>
        if accepted == expectedBatchCount then
          .ok accepted
        else
          .error (.incomplete accepted expectedBatchCount)
      | line :: rest =>
        if line.isEmpty then
          .error (.blankLine lineNo)
        else
          match parseLine line with
          | none => .error (.malformed lineNo line)
          | some (op, a, b, bytes) =>
            if !(validate op a b bytes) then
              .error (.rejected lineNo line)
            else
              let idx := caseIndex op a b
              if seen.getD idx false then
                .error (.duplicate lineNo op a b)
              else
                go (seen.set! idx true) (lineNo + 1) (accepted + 1) rest
    go (Array.replicate expectedBatchCount false) 1 0 lines

/-- An empty batch is always rejected. -/
theorem checkBatch_empty_rejected : checkBatch [] = .error .empty := rfl

/-- A batch starting with a blank line is always rejected. -/
theorem checkBatch_blank_rejected (rest : List String) :
    checkBatch ("" :: rest) = .error (.blankLine 1) := by
  simp [checkBatch, checkBatch.go]

end M00
