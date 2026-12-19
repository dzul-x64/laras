/-
  Runnable byte checker: reads `<op> <a> <b> <hexbytes>` lines on stdin,
  validates each line with the proved validator, and exits nonzero if any
  line is rejected or malformed.
-/
import M00.Check

open M00

def main : IO UInt32 := do
  let stdin ← IO.getStdin
  let input ← stdin.readToEnd
  let lines := (input.splitOn "\n").filter (fun l => !l.isEmpty)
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
