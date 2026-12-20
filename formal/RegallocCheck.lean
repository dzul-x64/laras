/-
  CLI driver for Lean M05 / PO-06 register allocation replay.
  Usage:
    regalloc_check alloc <file.hova> [--no-spill] [--pool N]
-/
import Source.Parser
import Semantic.Check
import Sir.Lower
import Sir.Validate
import Mir.Lower
import Mir.Validate
import Regalloc.Alloc

open Source Semantic Sir Mir Regalloc

def poolOfCount : Nat → List PhysReg
  | 1 => [.rdi]
  | 2 => [.rdi, .rsi]
  | 3 => [.rdi, .rsi, .rdx]
  | 4 => [.rdi, .rsi, .rdx, .rcx]
  | 5 => [.rdi, .rsi, .rdx, .rcx, .r8]
  | 6 => [.rdi, .rsi, .rdx, .rcx, .r8, .r9]
  | _ => defaultPool

def runAlloc (src : String) (allowSpill : Bool) (poolN : Nat) : IO UInt32 := do
  match parseSource src with
  | .error _ =>
    IO.println "REJECT PARSE"
    return 1
  | .ok m =>
    match checkModule m with
    | .error e =>
      IO.println s!"REJECT {e.kind.toStr}"
      return 1
    | .ok tm =>
      let sm := lowerModule tm
      match validateSirModule sm with
      | .error e =>
        IO.println s!"REJECT SIR {e.toStr}"
        return 1
      | .ok () =>
        match lowerSirModuleToMir sm with
        | .error msg =>
          IO.println s!"REJECT MIR_LOWER: {msg}"
          return 1
        | .ok mm =>
          match validateMirModule baseline64 mm with
          | .error e =>
            IO.println s!"REJECT MIR {e.toStr}"
            return 1
          | .ok () =>
            let cfg : AllocConfig := { pool := poolOfCount poolN, allowSpill := allowSpill }
            let mut ok := true
            for f in mm.fns do
              match allocFn cfg f with
              | .error e =>
                IO.println s!"REJECT {e.toStr}"
                ok := false
              | .ok res =>
                match validateAlloc cfg f res with
                | .error e =>
                  IO.println s!"REJECT {e.toStr}"
                  ok := false
                | .ok () =>
                  IO.println s!"{f.name}: {allocResultToStr res}"
            return if ok then 0 else 1

def main (args : List String) : IO UInt32 := do
  match args with
  | "alloc" :: path :: rest =>
    let allowSpill := !rest.contains "--no-spill"
    let poolN :=
      match rest.dropWhile (· != "--pool") with
      | "--pool" :: nStr :: _ => nStr.toNat?.getD 7
      | _ => 7
    let src ← IO.FS.readFile path
    runAlloc src allowSpill poolN
  | _ =>
    IO.println "usage: regalloc_check alloc <file.hova> [--no-spill] [--pool N]"
    return 2
