/-
  A5 / M19 executable MIR-level optimization translation validator.
  Reads a versioned pair of serialized MIR instruction streams (`BEFORE|` / `AFTER|`)
  and checks every transformation against `Opt.Mir.checkBlock`.
-/
import Opt.MirOpt

open Opt.Mir

def parseWidth (s : String) : Option Width :=
  match s with
  | "8" => some .w8
  | "16" => some .w16
  | "32" => some .w32
  | "64" => some .w64
  | _ => none

def parseMOp (s : String) : Option MOp :=
  match s with
  | "add" => some .add
  | "sub" => some .sub
  | "mul" => some .mul
  | _ => none

def parseMInstr (s : String) : Option MInstr :=
  match s.splitOn ":" with
  | ["movi", d, w, v] =>
    match d.toNat?, parseWidth w, v.toInt? with
    | some dn, some ww, some vi => some (.movImm dn ww vi)
    | _, _, _ => none
  | ["mov", d, src, w] =>
    match d.toNat?, src.toNat?, parseWidth w with
    | some dn, some sn, some ww => some (.mov dn sn ww)
    | _, _, _ => none
  | ["bin", op, d, l, r, w, sg, fl] =>
    match parseMOp op, d.toNat?, l.toNat?, r.toNat?, parseWidth w with
    | some oo, some dn, some ln, some rn, some ww =>
      some (.bin oo dn ln rn ww (sg == "true") (fl == "true"))
    | _, _, _, _, _ => none
  | ["other", tag, d] =>
    if d == "_" then some (.otherOp tag none)
    else d.toNat?.map (fun dn => .otherOp tag (some dn))
  | _ => none

def parseBlock (s : String) : Option (List MInstr) :=
  if s.isEmpty then some []
  else (s.splitOn ";").mapM parseMInstr

def main (args : List String) : IO UInt32 := do
  match args with
  | [path] =>
    let content ← IO.FS.readFile path
    let lines := (content.splitOn "\n").map (·.trimAscii.toString) |>.filter (!·.isEmpty)
    let mut mode := ""
    let mut beforeOpt : Option (List MInstr) := none
    let mut afterOpt : Option (List MInstr) := none
    for ln in lines do
      match ln.splitOn "|" with
      | ["MODE", m] => mode := m
      | ["BEFORE", b] => beforeOpt := parseBlock b
      | ["AFTER", a] => afterOpt := parseBlock a
      | _ =>
        IO.eprintln s!"OPT_CHECK_FAIL malformed line: {ln}"
        return 2
    match beforeOpt, afterOpt with
    | some b, some a =>
      if mode != "none" && mode != "fold" && mode != "copy" && mode != "all" then
        IO.eprintln s!"OPT_CHECK_FAIL invalid mode '{mode}'"
        return 2
      if checkBlock b a then
        IO.println s!"OPT_CHECK_OK mode={mode} instrs={b.length}"
        return 0
      else
        IO.eprintln s!"OPT_CHECK_FAIL unsound transformation rejected mode={mode}"
        return 3
    | _, _ =>
      IO.eprintln "OPT_CHECK_FAIL missing BEFORE or AFTER block"
      return 2
  | _ =>
    IO.eprintln "usage: opt_check <opt-cert-file>"
    return 2
