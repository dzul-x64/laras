/-
  M15 / A2 executable certificate checker reading CERT_VERSION|2 pipeline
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
  let parts := line.splitOn "|"
  match parts with
  | ["CERT_VERSION", v] =>
    match v.toNat? with
    | some n => .ok { c with certVersion := n }
    | none => .error s!"bad CERT_VERSION '{v}'"
  | ["TARGET", t] => .ok { c with target := t }
  | ["OPT_MODE", m] => .ok { c with optMode := m }
  | ["DIGEST", d] => .ok { c with sourceDigest := d }
  | ["AST", d, name, pcnt, pwidths, retw, rets, opsS] =>
    match pcnt.toNat?, retw.toNat?, parseOps opsS with
    | some pc, some rw, some ops =>
      let sig : FnSigCert := { name := name, paramCount := pc, paramWidths := parseNatList pwidths,
                               retWidth := rw, retSigned := rets == "true" }
      .ok { c with astFns := c.astFns ++ [{ sig := sig, sourceDigest := d, ops := ops }] }
    | _, _, _ => .error s!"malformed AST record: {line}"
  | ["SIR", d, name, pcnt, pwidths, retw, rets, opsS] =>
    match pcnt.toNat?, retw.toNat?, parseOps opsS with
    | some pc, some rw, some ops =>
      let sig : FnSigCert := { name := name, paramCount := pc, paramWidths := parseNatList pwidths,
                               retWidth := rw, retSigned := rets == "true" }
      .ok { c with sirFns := c.sirFns ++ [{ sig := sig, sourceDigest := d, ops := ops }] }
    | _, _, _ => .error s!"malformed SIR record: {line}"
  | ["MIR", d, name, pcnt, pwidths, retw, rets, opsS] =>
    match pcnt.toNat?, retw.toNat?, parseOps opsS with
    | some pc, some rw, some ops =>
      let sig : FnSigCert := { name := name, paramCount := pc, paramWidths := parseNatList pwidths,
                               retWidth := rw, retSigned := rets == "true" }
      .ok { c with mirFns := c.mirFns ++ [{ sig := sig, sourceDigest := d, ops := ops }] }
    | _, _, _ => .error s!"malformed MIR record: {line}"
  | ["ALLOC", d, name, pcnt, pregs, spills, fsz, asp] =>
    match pcnt.toNat?, spills.toNat?, fsz.toNat? with
    | some pc, some sp, some fs =>
      .ok { c with allocFns := c.allocFns ++ [{ name := name, sourceDigest := d, paramCount := pc,
                                                paramRegs := parseStrList pregs, spillSlots := sp,
                                                frameSize := fs, allowSpill := asp == "true" }] }
    | _, _, _ => .error s!"malformed ALLOC record: {line}"
  | _ => .error s!"unknown or malformed record: {line}"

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
    let parsed := lines.foldlM (fun acc ln => parseLine ln acc) init
    match parsed with
    | .error err =>
      IO.eprintln s!"CORR_CHECK_FAIL parse: {err}"
      return 2
    | .ok cert =>
      if checkPipelineCorr cert then
        IO.println s!"CORR_CHECK_OK v={cert.certVersion} target={cert.target} opt={cert.optMode} digest={cert.sourceDigest} fns={cert.astFns.length}"
        return 0
      else
        IO.eprintln s!"CORR_CHECK_FAIL correspondence rejected for digest={cert.sourceDigest} target={cert.target} opt={cert.optMode}"
        return 3
  | _ =>
    IO.eprintln "usage: corr_check <cert-file>"
    return 2
