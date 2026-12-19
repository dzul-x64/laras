/-
  Runnable Lean PO-01 checker: reads a `.hova` source file, parses it with
  the formal M01 parser, verifies formatter round-trip and idempotence, and
  prints the canonical AST fingerprint (or `REJECT <kind>: <msg>` with exit 1).
-/
import Source.Proofs

open Source

def lexKindStr : LexErrorKind → String
  | .lexIndent => "LEX_INDENT"
  | .lexLiteral => "LEX_LITERAL"
  | .lexChar => "LEX_CHAR"

def parseKindStr : ParseErrorKind → String
  | .parseBlock => "PARSE_BLOCK"
  | .parseSyntax => "PARSE_SYNTAX"
  | .parseAmbig => "PARSE_AMBIG"

def main (args : List String) : IO UInt32 := do
  match args with
  | [path] =>
    let src ← IO.FS.readFile path
    match parseSource src with
    | .error (.lex e) =>
      IO.println s!"REJECT {lexKindStr e.kind}: line {e.line}: {e.msg}"
      return 1
    | .error (.parse e) =>
      IO.println s!"REJECT {parseKindStr e.kind}: {e.msg}"
      return 1
    | .ok m =>
      if !(wfModule m) then
        IO.println "REJECT WF: parsed AST failed wfModule check"
        return 1
      let fmt1 := formatModule m
      match parseSource fmt1 with
      | .error _ =>
        IO.println "REJECT ROUNDTRIP: formatted output failed to re-parse"
        return 1
      | .ok m2 =>
        if m2 != m then
          IO.println "REJECT ROUNDTRIP: re-parsed AST differs from original"
          return 1
        let fmt2 := formatModule m2
        if fmt2 != fmt1 then
          IO.println "REJECT IDEMPOTENCE: fmt(parse(fmt(m))) != fmt(m)"
          return 1
        IO.println (moduleFingerprint m)
        return 0
  | _ =>
    IO.eprintln "usage: source_check <file.hova>"
    return 2
