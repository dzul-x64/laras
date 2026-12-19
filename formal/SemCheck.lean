/-
  Runnable Lean PO-02 checker and evaluator:
    sem_check check <file.hova>
    sem_check eval  <file.hova> <fn> [arg1,arg2,...]
-/
import Source.Parser
import Semantic.Proofs

open Source
open Semantic

def parseArgVal (ty : ScalarType) (s : String) : Option Val :=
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
  | ["check", path] =>
    let src ← IO.FS.readFile path
    match parseSource src with
    | .error (.lex e) =>
      IO.println s!"REJECT LEX: {e.msg}"
      return 1
    | .error (.parse e) =>
      IO.println s!"REJECT PARSE: {e.msg}"
      return 1
    | .ok m =>
      match checkModule m with
      | .error e =>
        IO.println s!"REJECT {e.kind.toStr}: {e.msg}"
        return 1
      | .ok _ =>
        IO.println "OK"
        return 0
  | "eval" :: path :: fnName :: rest =>
    let src ← IO.FS.readFile path
    match parseSource src with
    | .error _ =>
      IO.println "REJECT PARSE"
      return 1
    | .ok m =>
      match checkModule m with
      | .error e =>
        IO.println s!"REJECT {e.kind.toStr}: {e.msg}"
        return 1
      | .ok tm =>
        match tm.fns.find? (fun f => f.name == fnName) with
        | none =>
          IO.println s!"ERROR unknown function '{fnName}'"
          return 2
        | some fn =>
          let rawArgs := match rest with
            | [] => []
            | ["-"] => []
            | [csv] => csv.splitOn ","
            | xs => xs
          if rawArgs.length != fn.params.length then
            IO.println s!"ERROR arity mismatch"
            return 2
          let mut parsed : List Val := []
          for ((_, ty), s) in fn.params.zip rawArgs do
            match parseArgVal ty s with
            | some v => parsed := parsed ++ [v]
            | none =>
              IO.println s!"ERROR invalid arg '{s}' for type {ty.toStr}"
              return 2
          let res := evalFn tm fnName parsed 2000
          IO.println res.toOutStr
          return 0
  | _ =>
    IO.eprintln "usage: sem_check <check|eval> <file.hova> [fn] [args]"
    return 2
