/-
  M03 / PO-03: Small-step transition relation and fuel-bounded deterministic
  evaluator for the typed semantic CFG IR (`SirModule`).
-/
import Sir.Validate

namespace Sir

open Source Semantic

abbrev SirEnv := List (SlotId × Val)

def sirEnvGet (env : SirEnv) (id : SlotId) : Option Val :=
  (env.find? (fun p => p.1 == id)).map (·.2)

def sirEnvSet (env : SirEnv) (id : SlotId) (v : Val) : SirEnv :=
  (id, v) :: env.filter (fun p => p.1 != id)

inductive SirOutcome where
  | val (v : Val)
  | trap (r : TrapReason)
  | fault (msg : String)
  deriving Repr, DecidableEq, Inhabited

def SirOutcome.toOutStr : SirOutcome → String
  | .val v => v.toOutStr
  | .trap r => s!"TRAP {r.toStr}"
  | .fault m => s!"FAULT {m}"

structure SirFrame where
  fn : SirFn
  bb : BlockId
  pc : Nat
  env : SirEnv
  retDst : Option SlotId
  deriving Repr, Inhabited

structure SirState where
  cur : SirFrame
  stack : List SirFrame
  outcome : Option SirOutcome
  deriving Repr, Inhabited

def evalPureBin (ty : ScalarType) (op : BinOp) (a b : Int) : Except String Val :=
  match evalCheckedBin ty op a b with
  | .ok v => .ok v
  | .error r => .error r.toStr

/-- One deterministic small-step transition of the SIR machine. -/
def sirStep (m : SirModule) (s : SirState) : SirState :=
  match s.outcome with
  | some _ => s
  | none =>
    match s.cur.fn.findBlock? s.cur.bb with
    | none => { s with outcome := some (.fault s!"missing block bb{s.cur.bb}") }
    | some blk =>
      if h : s.cur.pc < blk.instrs.length then
        let instr := blk.instrs[s.cur.pc]
        match instr with
        | .constInt dst ty v _ =>
          { s with cur := { s.cur with pc := s.cur.pc + 1, env := sirEnvSet s.cur.env dst (.intVal ty v) } }
        | .constBool dst v _ =>
          { s with cur := { s.cur with pc := s.cur.pc + 1, env := sirEnvSet s.cur.env dst (.boolVal v) } }
        | .copy dst src _ =>
          match sirEnvGet s.cur.env src with
          | none => { s with outcome := some (.fault s!"undef slot %{src}") }
          | some v =>
            let v' := match s.cur.fn.slotType? dst, v with
              | some dt, .intVal _ n => .intVal dt n
              | _, other => other
            { s with cur := { s.cur with pc := s.cur.pc + 1, env := sirEnvSet s.cur.env dst v' } }
        | .bitNot dst src ty _ =>
          match sirEnvGet s.cur.env src with
          | some (.intVal _ n) =>
            let w := wrapInt ty n
            let mask : Int := (modulus ty : Int) - 1
            let u := ((w % (modulus ty : Int)) + (modulus ty : Int)) % (modulus ty : Int)
            { s with cur := { s.cur with pc := s.cur.pc + 1, env := sirEnvSet s.cur.env dst (.intVal ty (wrapInt ty (mask - u))) } }
          | _ => { s with outcome := some (.fault s!"bad bitnot slot %{src}") }
        | .logNot dst src _ =>
          match sirEnvGet s.cur.env src with
          | some (.boolVal b) =>
            { s with cur := { s.cur with pc := s.cur.pc + 1, env := sirEnvSet s.cur.env dst (.boolVal (!b)) } }
          | _ => { s with outcome := some (.fault s!"bad lognot slot %{src}") }
        | .wrapBin dst opName lhs rhs ty _ =>
          match sirEnvGet s.cur.env lhs, sirEnvGet s.cur.env rhs with
          | some (.intVal _ a), some (.intVal _ b) =>
            match evalWrappingBin ty opName a b with
            | .ok v => { s with cur := { s.cur with pc := s.cur.pc + 1, env := sirEnvSet s.cur.env dst v } }
            | .error r => { s with outcome := some (.trap r) }
          | _, _ => { s with outcome := some (.fault "bad wrapBin operands") }
        | .pureBin dst op lhs rhs opTy _ =>
          match sirEnvGet s.cur.env lhs, sirEnvGet s.cur.env rhs with
          | some (.intVal _ a), some (.intVal _ b) =>
            match evalPureBin opTy op a b with
            | .ok v => { s with cur := { s.cur with pc := s.cur.pc + 1, env := sirEnvSet s.cur.env dst v } }
            | .error msg => { s with outcome := some (.fault msg) }
          | _, _ => { s with outcome := some (.fault "bad pureBin operands") }
        | .call dst callee args _ =>
          match m.fns.find? (fun f => f.name == callee) with
          | none =>
            -- Ignore unknown void external call in bounded subset.
            { s with cur := { s.cur with pc := s.cur.pc + 1 } }
          | some targetFn =>
            let argVals := args.filterMap (sirEnvGet s.cur.env)
            if argVals.length != args.length || argVals.length != targetFn.params.length then
              { s with outcome := some (.fault s!"bad call args to {callee}") }
            else
              let env0 := (targetFn.params.zip argVals).map (fun ((id, ty), v) =>
                match v with | .intVal _ n => (id, .intVal ty n) | other => (id, other))
              let caller := { s.cur with pc := s.cur.pc + 1, retDst := dst }
              let calleeFrame : SirFrame := ⟨targetFn, targetFn.entry, 0, env0, none⟩
              { cur := calleeFrame, stack := caller :: s.stack, outcome := none }
      else
        match blk.term with
        | .goto t _ => { s with cur := { s.cur with bb := t, pc := 0 } }
        | .branch cond t e _ =>
          match sirEnvGet s.cur.env cond with
          | some (.boolVal true) => { s with cur := { s.cur with bb := t, pc := 0 } }
          | some (.boolVal false) => { s with cur := { s.cur with bb := e, pc := 0 } }
          | _ => { s with outcome := some (.fault s!"bad branch cond %{cond}") }
        | .checkedBin dst op lhs rhs opTy okNext trapBb _ =>
          match sirEnvGet s.cur.env lhs, sirEnvGet s.cur.env rhs with
          | some (.intVal _ a), some (.intVal _ b) =>
            let res := match op with
              | .shl => evalShift opTy true a b
              | .shr => evalShift opTy false a b
              | _ => evalCheckedBin opTy op a b
            match res with
            | .ok v =>
              { s with cur := { s.cur with bb := okNext, pc := 0, env := sirEnvSet s.cur.env dst v } }
            | .error r =>
              -- Jump to the explicit trap block with the exact trap reason!
              match s.cur.fn.findBlock? trapBb with
              | some _ =>
                { s with cur := { s.cur with bb := trapBb, pc := 0 }, outcome := some (.trap r) }
              | none =>
                { s with outcome := some (.trap r) }
          | _, _ => { s with outcome := some (.fault "bad checkedBin operands") }
        | .checkedNeg dst src ty okNext trapBb _ =>
          match sirEnvGet s.cur.env src with
          | some (.intVal _ n) =>
            match checkRange ty (-n) with
            | .ok v =>
              { s with cur := { s.cur with bb := okNext, pc := 0, env := sirEnvSet s.cur.env dst v } }
            | .error r =>
              { s with cur := { s.cur with bb := trapBb, pc := 0 }, outcome := some (.trap r) }
          | _ => { s with outcome := some (.fault "bad checkedNeg operand") }
        | .checkedCast dst src dstTy okNext trapBb _ =>
          match sirEnvGet s.cur.env src with
          | some v =>
            match evalCast dstTy v with
            | .ok v' =>
              { s with cur := { s.cur with bb := okNext, pc := 0, env := sirEnvSet s.cur.env dst v' } }
            | .error r =>
              { s with cur := { s.cur with bb := trapBb, pc := 0 }, outcome := some (.trap r) }
          | none => { s with outcome := some (.fault "bad checkedCast operand") }
        | .ret valOpt _ =>
          let retVal := match valOpt with
            | none => Val.voidVal
            | some id => (sirEnvGet s.cur.env id).getD .voidVal
          match s.stack with
          | [] => { s with outcome := some (.val retVal) }
          | caller :: rest =>
            let callerEnv := match caller.retDst with
              | none => caller.env
              | some d => sirEnvSet caller.env d retVal
            { cur := { caller with env := callerEnv, retDst := none }, stack := rest, outcome := none }
        | .trap r _ =>
          { s with outcome := some (.trap r) }

/-- Run `sirStep` until halted or `fuel` steps expire. -/
def runSir (m : SirModule) : Nat → SirState → SirOutcome
  | 0, s => s.outcome.getD (.trap .fuelExhausted)
  | f + 1, s =>
    match s.outcome with
    | some o => o
    | none => runSir m f (sirStep m s)

def evalSirFn (m : SirModule) (fnName : String) (args : List Val) (fuel : Nat := 4000) : SirOutcome :=
  match m.fns.find? (fun f => f.name == fnName) with
  | none => .fault s!"unknown function '{fnName}'"
  | some fn =>
    if fn.params.length != args.length then
      .fault s!"arity mismatch calling '{fnName}'"
    else
      let env0 := (fn.params.zip args).map (fun ((id, ty), v) =>
        match v with | .intVal _ n => (id, .intVal ty n) | other => (id, other))
      let s0 : SirState := { cur := ⟨fn, fn.entry, 0, env0, none⟩, stack := [], outcome := none }
      runSir m fuel s0

end Sir
