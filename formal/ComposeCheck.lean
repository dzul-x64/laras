/-
  M15 executable certificate checker reading canonical pipeline records emitted
  by `hova export-correspondence` and checking them with `Compose.Corr.checkPipelineCorr`.
-/
import Compose.Correspondence

open Compose.Corr

def parseNatList (s : String) : List Nat :=
  if s.isEmpty then []
  else (s.splitOn ",").filterMap (·.toNat?)

def parseStrList (s : String) : List String :=
  if s.isEmpty then []
  else s.splitOn ","

def parseOp (s : String) : Option OpCert :=
  match s.splitOn ":" with
  | [bid, kind, w, fc] =>
    match bid.toNat?, w.toNat? with
    | some b, some width => some { blockId := b, kind := kind, width := width, flagCond := fc }
    | _, _ => none
  | _ => none

def parseOps (s : String) : Option (List OpCert) :=
  if s.isEmpty then some []
  else (s.splitOn ";").mapM parseOp

def parseLine (line : String) (c : PipelineCert) : Except String PipelineCert :=
  let line := line.trimAscii.toString
  if line.isEmpty || line.startsWith "#" then .ok c
  else
    match line.splitOn "|" with
    | ["DIGEST", d] => .ok { c with sourceDigest := d }
    | ["AST", d, name, pcount, pwidths, retW, retS, opsStr] =>
      match pcount.toNat?, retW.toNat?, parseOps opsStr with
      | some pc, some rw, some ops =>
        let fn : AstFnCert := {
          sig := { name := name, paramCount := pc, paramWidths := parseNatList pwidths,
                   retWidth := rw, retSigned := retS == "true" }
          sourceDigest := d
          ops := ops
        }
        .ok { c with astFns := c.astFns ++ [fn] }
      | _, _, _ => .error s!"bad AST line: {line}"
    | ["SIR", d, name, pcount, pwidths, retW, retS, opsStr] =>
      match pcount.toNat?, retW.toNat?, parseOps opsStr with
      | some pc, some rw, some ops =>
        let fn : SirFnCert := {
          sig := { name := name, paramCount := pc, paramWidths := parseNatList pwidths,
                   retWidth := rw, retSigned := retS == "true" }
          sourceDigest := d
          ops := ops
        }
        .ok { c with sirFns := c.sirFns ++ [fn] }
      | _, _, _ => .error s!"bad SIR line: {line}"
    | ["MIR", d, name, pcount, pwidths, retW, retS, opsStr] =>
      match pcount.toNat?, retW.toNat?, parseOps opsStr with
      | some pc, some rw, some ops =>
        let fn : MirFnCert := {
          sig := { name := name, paramCount := pc, paramWidths := parseNatList pwidths,
                   retWidth := rw, retSigned := retS == "true" }
          sourceDigest := d
          ops := ops
        }
        .ok { c with mirFns := c.mirFns ++ [fn] }
      | _, _, _ => .error s!"bad MIR line: {line}"
    | ["ALLOC", d, name, pcount, pregs, spills, frame, allow] =>
      match pcount.toNat?, spills.toNat?, frame.toNat? with
      | some pc, some sp, some fr =>
        let fn : AllocFnCert := {
          name := name, sourceDigest := d, paramCount := pc,
          paramRegs := parseStrList pregs, spillSlots := sp, frameSize := fr,
          allowSpill := allow == "true"
        }
        .ok { c with allocFns := c.allocFns ++ [fn] }
      | _, _, _ => .error s!"bad ALLOC line: {line}"
    | _ => .error s!"unknown cert line: {line}"

def main (args : List String) : IO UInt32 := do
  match args with
  | [path] =>
    let content ← IO.FS.readFile path
    let init : PipelineCert := { sourceDigest := "", astFns := [], sirFns := [], mirFns := [], allocFns := [] }
    let parsed := (content.splitOn "\n").foldl (fun acc line =>
      match acc with
      | .error e => .error e
      | .ok c => parseLine line c) (Except.ok init)
    match parsed with
    | .error e =>
      IO.eprintln s!"CORR_PARSE_ERR {e}"
      pure 2
    | .ok cert =>
      if checkPipelineCorr cert then
        IO.println s!"CORR_OK digest={cert.sourceDigest} fns={cert.astFns.length}"
        pure 0
      else
        IO.eprintln s!"CORR_REJECTED digest={cert.sourceDigest}"
        pure 1
  | _ =>
    IO.eprintln "usage: corr_check <cert-file>"
    pure 2
