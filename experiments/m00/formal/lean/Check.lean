/-
  Runnable byte checker: reads `<op> <a> <b> <hexbytes>` lines on stdin.

  Default mode (`--batch`): requires non-empty input, zero blank lines, every
  line passing the proved validator, no duplicate `(op, a, b)` pairs, and exact
  131,072-case exhaustive coverage.

  Single-line mode (`--line`): validates individual lines and still fails closed
  on empty input or any rejected/blank line.
-/
import M00.Check

open M00

/-- Split raw text into lines, stripping only a single trailing newline if present. -/
def splitLinesExact (input : String) : List String :=
  if input.isEmpty then
    []
  else
    let parts := input.splitOn "\n"
    match parts.reverse with
    | "" :: revRest => revRest.reverse
    | _ => parts

def main (args : List String) : IO UInt32 := do
  let lineMode := args == ["--line"]
  let validArgs := args.isEmpty || args == ["--batch"] || lineMode
  if !validArgs then
    IO.eprintln s!"usage: m00_check [--batch|--line]"
    return 2
  let stdin ← IO.getStdin
  let input ← stdin.readToEnd
  let lines := splitLinesExact input
  if lineMode then
    if lines.isEmpty then
      IO.println "REJECT empty input"
      IO.println "accepted=0 rejected=1"
      return 1
    let mut accepted : UInt32 := 0
    let mut rejected : UInt32 := 0
    for line in lines do
      if checkLine line then
        accepted := accepted + 1
      else
        rejected := rejected + 1
        IO.println s!"REJECT {line}"
    IO.println s!"accepted={accepted} rejected={rejected}"
    return if rejected == 0 then 0 else 1
  else
    match checkBatch lines with
    | .ok n =>
      IO.println s!"accepted={n} rejected=0 coverage=complete"
      return 0
    | .error .empty =>
      IO.println "REJECT empty batch"
      return 1
    | .error (.blankLine lineNo) =>
      IO.println s!"REJECT blank line at {lineNo}"
      return 1
    | .error (.malformed lineNo line) =>
      IO.println s!"REJECT malformed line {lineNo}: {line}"
      return 1
    | .error (.rejected lineNo line) =>
      IO.println s!"REJECT line {lineNo}: {line}"
      return 1
    | .error (.duplicate lineNo op a b) =>
      IO.println s!"REJECT duplicate at line {lineNo}: {repr op} {a.val} {b.val}"
      return 1
    | .error (.incomplete accepted expected) =>
      IO.println s!"REJECT incomplete batch: accepted={accepted} expected={expected}"
      return 1
