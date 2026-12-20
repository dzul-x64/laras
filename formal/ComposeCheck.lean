/-
  M15 / A2 executable certificate checker reading CERT_VERSION|3 pipeline
  records emitted independently at each compiler stage by
  `hova export-correspondence`, checking them with `Compose.Corr.checkPipelineCorr`.
-/
import Compose.Correspondence

open Compose.Corr

def parseNatList (s : String) : List Nat :=
  if s.isEmpty then []
  else (s.splitOn ",").filterMap (·.toNat?)

def parseStrList (s : String) : List String :=
  if s.isEmpty then []
  else s.splitOn ","

def isGenericPlaceholderTag (t : String) : Bool :=
  let s := t.trimAscii.toString
  s.isEmpty || s == "var" || s == "expr" || s == "unknown"

def hasValidOperandTag (otag : String) : Bool :=
  if otag.isEmpty then false
  else
    let parts := otag.splitOn ","
    parts.all (fun p => !isGenericPlaceholderTag p)

def parseOp (s : String) : Option OpCert :=
  match s.splitOn ":" with
  | [bid, kind, w, fc, otag] =>
    if !hasValidOperandTag otag then none
    else
      match bid.toNat?, w.toNat? with
      | some b, some width => some { blockId := b, kind := kind, width := width, flagCond := fc, operandTag := otag }
      | _, _ => none
  | _ => none

def parseOps (s : String) : Option (List OpCert) :=
  if s.isEmpty then some []
  else (s.splitOn ";").mapM parseOp

def parseLine (line : String) (c : PipelineCert) : Except String PipelineCert :=
  match line.splitOn "|" with
  | ["CERT_VERSION", v] =>
    match v.toNat? with
    | some n => .ok { c with certVersion := n }
    | none => .error s!"invalid CERT_VERSION: {v}"
  | ["TARGET", t] => .ok { c with target := t }
  | ["OPT_MODE", m] => .ok { c with optMode := m }
  | ["DIGEST", d] => .ok { c with sourceDigest := d }
  | ["AST", dig, name, pc, pws, rw, rs, opsStr] =>
    match pc.toNat?, rw.toNat?, parseOps opsStr with
    | some pcount, some retw, some ops =>
      let sig : FnSigCert := { name := name, paramCount := pcount, paramWidths := parseNatList pws, retWidth := retw, retSigned := (rs == "true") }
      .ok { c with astFns := c.astFns ++ [{ sig := sig, sourceDigest := dig, ops := ops }] }
    | _, _, _ => .error s!"malformed AST line: {line}"
  | ["SIR", dig, name, pc, pws, rw, rs, opsStr] =>
    match pc.toNat?, rw.toNat?, parseOps opsStr with
    | some pcount, some retw, some ops =>
      let sig : FnSigCert := { name := name, paramCount := pcount, paramWidths := parseNatList pws, retWidth := retw, retSigned := (rs == "true") }
      .ok { c with sirFns := c.sirFns ++ [{ sig := sig, sourceDigest := dig, ops := ops }] }
    | _, _, _ => .error s!"malformed SIR line: {line}"
  | ["MIR", dig, name, pc, pws, rw, rs, opsStr] =>
    match pc.toNat?, rw.toNat?, parseOps opsStr with
    | some pcount, some retw, some ops =>
      let sig : FnSigCert := { name := name, paramCount := pcount, paramWidths := parseNatList pws, retWidth := retw, retSigned := (rs == "true") }
      .ok { c with mirFns := c.mirFns ++ [{ sig := sig, sourceDigest := dig, ops := ops }] }
    | _, _, _ => .error s!"malformed MIR line: {line}"
  | ["ALLOC", dig, name, pc, pregs, spills, fsz, allow] =>
    match pc.toNat?, spills.toNat?, fsz.toNat? with
    | some pcount, some sp, some frame =>
      let al : AllocFnCert := {
        name := name, sourceDigest := dig, paramCount := pcount,
        paramRegs := parseStrList pregs, spillSlots := sp, frameSize := frame,
        allowSpill := (allow == "true")
      }
      .ok { c with allocFns := c.allocFns ++ [al] }
    | _, _, _ => .error s!"malformed ALLOC line: {line}"
  | _ => .error s!"unknown cert line: {line}"

def main (args : List String) : IO UInt32 := do
  match args with
  | [path] =>
    let content ← IO.FS.readFile path
    let lines := (content.splitOn "\n").map (·.trimAscii.toString) |>.filter (!·.isEmpty)
    if lines.isEmpty then
      IO.eprintln "CORR_CHECK_FAIL empty certificate"
      return 1
    let init : PipelineCert := {
      certVersion := 0, target := "", optMode := "",
      sourceDigest := "", astFns := [], sirFns := [], mirFns := [], allocFns := []
    }
    let mut cert := init
    for l in lines do
      match parseLine l cert with
      | .ok c' => cert := c'
      | .error e =>
        IO.eprintln s!"CORR_CHECK_FAIL {e}"
        return 2
    if checkPipelineCorr cert then
      IO.println s!"CORR_CHECK_OK v=3 target={cert.target} digest={cert.sourceDigest} fns={cert.astFns.length}"
      return 0
    else
      IO.eprintln s!"CORR_CHECK_FAIL correspondence check rejected (v={cert.certVersion} target={cert.target} digest={cert.sourceDigest})"
      return 3
  | _ =>
    IO.eprintln "usage: corr_check <cert-file>"
    return 1
