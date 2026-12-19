/-
  Runnable Lean PO-03 SIR validator and evaluator:
    sir_check validate <file.hova>
    sir_check emit     <file.hova>
    sir_check eval     <file.hova> <fn> [arg1,arg2,...]
-/
import Source.Parser
import Semantic.Check
import Sir.Proofs

open Source
open Semantic
open Sir

def parseSirArgVal (ty : ScalarType) (s : String) : Option Val :=
  if ty == .bool then
    if s == "true" then some (.boolVal true)
    else if s == "false" then some (.boolVal false)
    else none
  else
    let neg := s.startsWith "-"
    let digits := if neg then (s.drop 1).toString else s
    match digits.toNat? with
    | none => none
    | some n =>
      let v : Int := if neg then -(n : Int) else (n : Int)
      if inRange ty v then some (.intVal ty v) else none

def main (args : List String) : IO UInt32 := do
  match args with
  | ["validate", path] =>
    let src ← IO.FS.readFile path
    match parseSource src with
    | .error _ => IO.println "REJECT PARSE"; return 1
    | .ok m =>
      match checkModule m with
      | .error e => IO.println s!"REJECT {e.kind.toStr}: {e.msg}"; return 1
      | .ok tm =>
        let sm := lowerModule tm
        match validateSirModule sm with
        | .error e => IO.println s!"REJECT SIR {e.toStr}"; return 1
        | .ok () => IO.println "OK"; return 0
  | ["emit", path] =>
    let src ← IO.FS.readFile path
    match parseSource src with
    | .error _ => IO.println "REJECT PARSE"; return 1
    | .ok m =>
      match checkModule m with
      | .error e => IO.println s!"REJECT {e.kind.toStr}: {e.msg}"; return 1
      | .ok tm =>
        let sm := lowerModule tm
        match validateSirModule sm with
        | .error e => IO.println s!"REJECT SIR {e.toStr}"; return 1
        | .ok () => IO.println (sirModuleToStr sm); return 0
  | "eval" :: path :: fnName :: rest =>
    let src ← IO.FS.readFile path
    match parseSource src with
    | .error _ => IO.println "REJECT PARSE"; return 1
    | .ok m =>
      match checkModule m with
      | .error e => IO.println s!"REJECT {e.kind.toStr}: {e.msg}"; return 1
      | .ok tm =>
        let sm := lowerModule tm
        match validateSirModule sm with
        | .error e => IO.println s!"REJECT SIR {e.toStr}"; return 1
        | .ok () =>
          match sm.fns.find? (fun f => f.name == fnName) with
          | none => IO.println s!"ERROR unknown function '{fnName}'"; return 2
          | some fn =>
            let rawArgs := match rest with
              | [] => []
              | ["-"] => []
              | [csv] => csv.splitOn ","
              | xs => xs
            if rawArgs.length != fn.params.length then
              IO.println "ERROR arity mismatch"; return 2
            let mut parsed : List Val := []
            for ((_, ty), s) in fn.params.zip rawArgs do
              match parseSirArgVal ty s with
              | some v => parsed := parsed ++ [v]
              | none => IO.println s!"ERROR invalid arg '{s}'"; return 2
            IO.println (evalSirFn sm fnName parsed 4000).toOutStr
            return 0
  | _ =>
    IO.eprintln "usage: sir_check <validate|emit|eval> <file.hova> [fn] [args]"
    return 2
