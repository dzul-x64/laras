/-
  Runnable Lean PO-05 MIR checker and evaluator:
    mir_check validate <file.hova>
    mir_check emit     <file.hova>
    mir_check eval     <file.hova> <fn> [arg1,arg2,...]
-/
import Source.Parser
import Semantic.Check
import Sir.Lower
import Sir.Validate
import Mir.Proofs

open Source Semantic Sir Mir

def parseMirArg (ty : ScalarType) (s : String) : Option Int :=
  if ty == .bool then
    if s == "true" then some 1
    else if s == "false" then some 0
    else none
  else
    let neg := s.startsWith "-"
    let digits := if neg then (s.drop 1).toString else s
    match digits.toNat? with
    | none => none
    | some n =>
      let v : Int := if neg then -(n : Int) else (n : Int)
      if inRange ty v then some v else none

def main (args : List String) : IO UInt32 := do
  match args with
  | ["validate", path] =>
    let src ← IO.FS.readFile path
    match parseSource src with
    | .error _ => IO.println "REJECT PARSE"; return 1
    | .ok m =>
      match checkModule m with
      | .error e => IO.println s!"REJECT {e.kind.toStr}"; return 1
      | .ok tm =>
        let sm := lowerModule tm
        match validateSirModule sm with
        | .error e => IO.println s!"REJECT SIR {e.toStr}"; return 1
        | .ok () =>
          match lowerSirModuleToMir sm with
          | .error msg => IO.println s!"REJECT MIR_LOWER: {msg}"; return 1
          | .ok mm =>
            match validateMirModule baseline64 mm with
            | .error e => IO.println s!"REJECT MIR {e.toStr}"; return 1
            | .ok () => IO.println "OK"; return 0
  | ["emit", path] =>
    let src ← IO.FS.readFile path
    match parseSource src with
    | .error _ => IO.println "REJECT PARSE"; return 1
    | .ok m =>
      match checkModule m with
      | .error e => IO.println s!"REJECT {e.kind.toStr}"; return 1
      | .ok tm =>
        let sm := lowerModule tm
        match lowerSirModuleToMir sm with
        | .error msg => IO.println s!"REJECT MIR_LOWER: {msg}"; return 1
        | .ok mm =>
          match validateMirModule baseline64 mm with
          | .error e => IO.println s!"REJECT MIR {e.toStr}"; return 1
          | .ok () => IO.println (mirModuleToStr mm); return 0
  | "eval" :: path :: fnName :: rest =>
    let src ← IO.FS.readFile path
    match parseSource src with
    | .error _ => IO.println "REJECT PARSE"; return 1
    | .ok m =>
      match checkModule m with
      | .error e => IO.println s!"REJECT {e.kind.toStr}"; return 1
      | .ok tm =>
        let sm := lowerModule tm
        match validateSirModule sm with
        | .error e => IO.println s!"REJECT SIR {e.toStr}"; return 1
        | .ok () =>
          match lowerSirModuleToMir sm with
          | .error msg => IO.println s!"REJECT MIR_LOWER: {msg}"; return 1
          | .ok mm =>
            match validateMirModule baseline64 mm with
            | .error e => IO.println s!"REJECT MIR {e.toStr}"; return 1
            | .ok () =>
              match sm.fns.find? (fun f => f.name == fnName) with
              | none => IO.println s!"ERROR unknown function '{fnName}'"; return 2
              | some sfn =>
                let rawArgs := match rest with
                  | [] => []
                  | ["-"] => []
                  | [csv] => csv.splitOn ","
                  | xs => xs
                if rawArgs.length != sfn.params.length then
                  IO.println "ERROR arity mismatch"; return 2
                let mut parsed : List Int := []
                for ((_, ty), s) in sfn.params.zip rawArgs do
                  match parseMirArg ty s with
                  | some v => parsed := parsed ++ [v]
                  | none => IO.println s!"ERROR invalid arg '{s}'"; return 2
                let out := evalMirFn mm fnName (sfn.retTy == .bool) (isSigned sfn.retTy) parsed 4000
                IO.println out.toOutStr
                return 0
  | _ =>
    IO.eprintln "usage: mir_check <validate|emit|eval> <file.hova> [fn] [args]"
    return 2
