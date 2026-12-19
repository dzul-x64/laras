/-
  M04 / PO-05: Deterministic virtual-register MIR machine executing real
  `Flags { cf, of, zf, sf }` and condition codes (`evalCond`).
-/
import Mir.Validate
import Sir.Eval

namespace Mir

open Source Semantic Sir

abbrev VRegEnv := List (VReg × Int)

def vregGet (env : VRegEnv) (v : VReg) : Option Int :=
  (env.find? (fun p => p.1 == v)).map (·.2)

def vregSet (env : VRegEnv) (v : VReg) (val : Int) : VRegEnv :=
  (v, val) :: env.filter (fun p => p.1 != v)

structure MirState where
  bb : BlockId
  pc : Nat
  regs : VRegEnv
  flags : Flags
  outcome : Option SirOutcome
  deriving Repr, Inhabited

def mirStep (f : MirFn) (retIsBool : Bool) (retSigned : Bool) (s : MirState) : MirState :=
  match s.outcome with
  | some _ => s
  | none =>
    match f.findBlock? s.bb with
    | none => { s with outcome := some (.fault s!"missing bb{s.bb}") }
    | some blk =>
      if h : s.pc < blk.instrs.length then
        match blk.instrs[s.pc] with
        | .movImm d w val _ =>
          { s with pc := s.pc + 1, regs := vregSet s.regs d (wrapU w val) }
        | .mov d src w _ =>
          match vregGet s.regs src with
          | none => { s with outcome := some (.fault s!"undef v{src}") }
          | some val => { s with pc := s.pc + 1, regs := vregSet s.regs d (wrapU w val) }
        | .add d l r w _ _ =>
          match vregGet s.regs l, vregGet s.regs r with
          | some a, some b =>
            let (res, fl) := evalAddFlags w a b
            { s with pc := s.pc + 1, regs := vregSet s.regs d res, flags := fl }
          | _, _ => { s with outcome := some (.fault "undef add operand") }
        | .sub d l r w _ _ =>
          match vregGet s.regs l, vregGet s.regs r with
          | some a, some b =>
            let (res, fl) := evalSubFlags w a b
            { s with pc := s.pc + 1, regs := vregSet s.regs d res, flags := fl }
          | _, _ => { s with outcome := some (.fault "undef sub operand") }
        | .imul d l r w sg _ _ =>
          match vregGet s.regs l, vregGet s.regs r with
          | some a, some b =>
            let (res, fl) := evalImulFlags w a b sg
            { s with pc := s.pc + 1, regs := vregSet s.regs d res, flags := fl }
          | _, _ => { s with outcome := some (.fault "undef imul operand") }
        | .cmp l r w _ =>
          match vregGet s.regs l, vregGet s.regs r with
          | some a, some b =>
            let (_, fl) := evalSubFlags w a b
            { s with pc := s.pc + 1, flags := fl }
          | _, _ => { s with outcome := some (.fault "undef cmp operand") }
        | .test src w _ =>
          match vregGet s.regs src with
          | some a =>
            let ua := wrapU w a
            let half : Int := (2 ^ (w.bits - 1) : Int)
            let fl : Flags := ⟨false, false, decide (ua == 0), decide (ua ≥ half)⟩
            { s with pc := s.pc + 1, flags := fl }
          | none => { s with outcome := some (.fault "undef test operand") }
        | .setcc d cc _ =>
          let b := evalCond cc s.flags
          { s with pc := s.pc + 1, regs := vregSet s.regs d (if b then 1 else 0) }
        | .avx2Vadd .. =>
          { s with outcome := some (.fault "avx2 execution not modeled") }
      else
        match blk.term with
        | .jmp t _ => { s with bb := t, pc := 0 }
        | .jcc cc t e _ =>
          if evalCond cc s.flags then { s with bb := t, pc := 0 }
          else { s with bb := e, pc := 0 }
        | .ret none _ _ => { s with outcome := some (.val .voidVal) }
        | .ret (some src) w _ =>
          match vregGet s.regs src with
          | none => { s with outcome := some (.fault s!"undef ret v{src}") }
          | some val =>
            if retIsBool then
              { s with outcome := some (.val (.boolVal (val != 0))) }
            else
              let outV := if retSigned then wrapS w val else wrapU w val
              { s with outcome := some (.val (.intVal .i64 outV)) }
        | .trap r _ => { s with outcome := some (.trap r) }

def runMir (f : MirFn) (retIsBool retSigned : Bool) : Nat → MirState → SirOutcome
  | 0, s => s.outcome.getD (.trap .fuelExhausted)
  | n + 1, s =>
    match s.outcome with
    | some o => o
    | none => runMir f retIsBool retSigned n (mirStep f retIsBool retSigned s)

def evalMirFn (m : MirModule) (fnName : String) (retIsBool retSigned : Bool)
    (args : List Int) (fuel : Nat := 4000) : SirOutcome :=
  match m.fns.find? (fun f => f.name == fnName) with
  | none => .fault s!"unknown mir fn '{fnName}'"
  | some f =>
    if f.params.length != args.length then
      .fault "arity mismatch"
    else
      let env0 := (f.params.zip args).map (fun ((v, w, _), a) => (v, wrapU w a))
      let s0 : MirState := ⟨f.entry, 0, env0, Flags.empty, none⟩
      runMir f retIsBool retSigned fuel s0

end Mir
