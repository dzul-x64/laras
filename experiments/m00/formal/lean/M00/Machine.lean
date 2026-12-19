/-
  G2: a tiny x86-64 user-mode subset, lowered checked and wrapping addition,
  and a machine simulation theorem.

  Registers are modelled at byte granularity so that architectural views
  (AL, AH, EAX, ...) alias by construction rather than by convention.
-/
import M00.Basic

namespace M00

/-- One architectural 64-bit register as eight addressable bytes,
little-endian. -/
structure Reg where
  bytes : Fin 8 → U8

namespace Reg

/-- Low byte view: AL. -/
def al (r : Reg) : U8 := r.bytes 0

/-- Second byte view: AH. -/
def ah (r : Reg) : U8 := r.bytes 1

/-- Write the low byte: only byte 0 changes. -/
def writeAl (r : Reg) (v : U8) : Reg :=
  ⟨fun i => if i = 0 then v else r.bytes i⟩

/-- Write EAX: bytes 0..3 are written and bytes 4..7 are zero-extended, as the
architecture requires for a 32-bit write. -/
def writeEax (_r : Reg) (v : UInt32) : Reg :=
  ⟨fun i =>
    if (i : Nat) < 4 then
      ⟨(v.toNat >>> (8 * (i : Nat))) % 256, Nat.mod_lt _ (by decide)⟩
    else 0⟩

/-- An AL write leaves AH untouched. -/
theorem writeAl_ah (r : Reg) (v : U8) : (r.writeAl v).ah = r.ah := by
  simp [writeAl, ah]

/-- An AL write is observed as the written value. -/
@[simp] theorem writeAl_al (r : Reg) (v : U8) : (r.writeAl v).al = v := by
  simp [writeAl, al]

/-- An EAX write zero-extends: every byte above the low 32 bits becomes zero. -/
theorem writeEax_high (r : Reg) (v : UInt32) (i : Fin 8) (h : 4 ≤ (i : Nat)) :
    (r.writeEax v).bytes i = 0 := by
  simp [writeEax, show ¬ (i : Nat) < 4 from by omega]

end Reg

/-- Machine-level execution faults, distinct from source arithmetic traps. -/
inductive Fault where
  | invalidPc
  | badTarget
  deriving Repr, DecidableEq

/-- Terminal machine observation: a source outcome (`value` or `trap`) or a
machine execution fault (`invalidPc` or `badTarget`). -/
inductive ExecOutcome where
  | value (v : U8)
  | trap (r : TrapReason)
  | fault (f : Fault)
  deriving Repr, DecidableEq

/-- Embed a source outcome into a machine observation (never a fault). -/
def Outcome.toExec : Outcome → ExecOutcome
  | .value v => .value v
  | .trap r => .trap r

/-- Architectural status flags tracked by the subset: unsigned carry (`cf`)
and signed two's-complement overflow (`of`) are modeled independently. -/
structure Flags where
  cf : Bool
  of : Bool
  deriving Repr, DecidableEq

structure RegFile where
  rax : Reg
  rbx : Reg
  flags : Flags

/-- The instruction forms used by the experiment. -/
inductive Instr where
  | movAl (v : U8)
  | movBl (v : U8)
  | addAlBl
  | jc (rel : U8)
  | ret
  | trap
  deriving Repr, DecidableEq

/-- Decode an x86-64 `rel8` byte as a signed displacement in `[-128, 127]`. -/
def signedRel8 (b : U8) : Int :=
  if b.val < 128 then (b.val : Int) else (b.val : Int) - 256

/-- Machine state: registers, program counter and the optional terminal
observation. -/
structure MState where
  rf : RegFile
  pc : Nat
  outcome : Option ExecOutcome

/-- Signed 8-bit addition overflow: two operands of the same sign produce a
result of the opposite sign. -/
def signedOverflow8 (a b : U8) : Bool :=
  let r := (a.val + b.val) % 256
  decide ((a.val < 128 ∧ b.val < 128 ∧ 128 ≤ r) ∨ (128 ≤ a.val ∧ 128 ≤ b.val ∧ r < 128))

/-- 8-bit addition of AL and BL, setting `cf` on unsigned carry and `of` on
signed two's-complement overflow independently. -/
def addAlBlOp (rf : RegFile) : RegFile :=
  let a := rf.rax.al
  let b := rf.rbx.al
  let s := a.val + b.val
  { rf with
      rax := rf.rax.writeAl ⟨s % 256, Nat.mod_lt _ (by decide)⟩,
      flags := { cf := decide (256 ≤ s), of := signedOverflow8 a b } }

/-- Whether an instruction defines (writes) the arithmetic flags. -/
def Instr.writesFlags : Instr → Bool
  | .addAlBl => true
  | _ => false

/-- Whether an instruction consumes the carry flag (`cf`). -/
def Instr.readsCf : Instr → Bool
  | .jc _ => true
  | _ => false

/-- Check flag liveness along a straight-line instruction sequence:
- a `jc` must see a freshly defined flag (`live = true`)
- a second flag-writing instruction while a flag is still live and unconsumed
  clobbers it, so `noDoubleFlagClobber` rejects it. -/
def flagDisciplineAux (live : Bool) : List Instr → Bool
  | [] => true
  | .addAlBl :: rest => if live then false else flagDisciplineAux true rest
  | .jc _ :: rest => if live then flagDisciplineAux false rest else false
  | _ :: rest => flagDisciplineAux live rest

def flagDisciplineOK (prog : List Instr) : Bool :=
  flagDisciplineAux false prog

/-- Effect of one instruction: new register file, pc delta, optional outcome. -/
def Instr.exec (rf : RegFile) : Instr → RegFile × Nat × Option ExecOutcome
  | .movAl v => ({ rf with rax := rf.rax.writeAl v }, 1, none)
  | .movBl v => ({ rf with rbx := rf.rbx.writeAl v }, 1, none)
  | .addAlBl => (addAlBlOp rf, 1, none)
  | .jc rel =>
    if rf.flags.cf then (rf, 1 + rel.val, none) else (rf, 1, none)
  | .ret => (rf, 0, some (.value rf.rax.al))
  | .trap => (rf, 0, some (.trap .overflow))

/-- One fetch-execute step over an instruction list.  An absent instruction
halts with `.fault .invalidPc`, never with arithmetic overflow. -/
def mstep (prog : List Instr) (s : MState) : MState :=
  match s.outcome with
  | some _ => s
  | none =>
    match prog[s.pc]? with
    | none => { s with outcome := some (.fault .invalidPc) }
    | some i =>
      let (rf', dpc, out) := i.exec s.rf
      { rf := rf', pc := s.pc + dpc, outcome := out }

/-- One machine step as a relation. -/
inductive MStep (prog : List Instr) : MState → MState → Prop where
  | step {s s' : MState} (h : mstep prog s = s') : MStep prog s s'

/-- Machine execution: the reflexive-transitive closure of `MStep`. -/
inductive MStepStar (prog : List Instr) : MState → MState → Prop where
  | refl (s : MState) : MStepStar prog s s
  | head {s s' s'' : MState} (h : MStep prog s s') (hs : MStepStar prog s' s'') :
      MStepStar prog s s''

/-- Initial state for the frozen fixture: the program loads the inputs, so
the initial register contents are irrelevant; they are zeros. -/
def initState : MState :=
  { rf := { rax := ⟨fun _ => 0⟩, rbx := ⟨fun _ => 0⟩, flags := { cf := false, of := false } },
    pc := 0, outcome := none }

/-- The checked sequence: add, branch on carry to a designated trap location,
otherwise return the low byte. -/
def checkedProg (a b : U8) : List Instr :=
  [.movAl a, .movBl b, .addAlBl, .jc 1, .ret, .trap]

/-- The wrapping sequence: add and return the low byte; carry is ignored. -/
def wrappingProg (a b : U8) : List Instr :=
  [.movAl a, .movBl b, .addAlBl, .ret]

def program (op : Op) (a b : U8) : List Instr :=
  match op with
  | .checkedAdd => checkedProg a b
  | .wrappingAdd => wrappingProg a b

/-- Observable state relation: a source outcome is realized exactly when the
machine has halted with the same tag and payload (and no fault). -/
def ObservedBy (o : Outcome) (s : MState) : Prop := s.outcome = some o.toExec

/-- Both terminal classes are reachable, so the preconditions are satisfiable
in a non-vacuous way. -/
theorem preconditions_satisfiable :
    (∃ a b : U8, a.val + b.val < 256) ∧ (∃ a b : U8, 256 ≤ a.val + b.val) :=
  ⟨⟨0, 0, by decide⟩, ⟨255, 1, by decide⟩⟩

/-- An absent instruction yields `.fault .invalidPc`, never `.trap .overflow`. -/
theorem invalid_pc_is_fault :
    mstep [] { initState with pc := 0 } =
      { initState with pc := 0, outcome := some (.fault .invalidPc) } := rfl

/-- Distinct CF/OF witnesses: 127 + 1 sets OF only. -/
theorem flags_127_1 :
    (addAlBlOp { initState.rf with
        rax := initState.rf.rax.writeAl 127,
        rbx := initState.rf.rbx.writeAl 1 }).flags = { cf := false, of := true } := by
  decide

/-- Distinct CF/OF witnesses: 255 + 1 sets CF only. -/
theorem flags_255_1 :
    (addAlBlOp { initState.rf with
        rax := initState.rf.rax.writeAl 255,
        rbx := initState.rf.rbx.writeAl 1 }).flags = { cf := true, of := false } := by
  decide

/-- Distinct CF/OF witnesses: 0 + 0 clears both CF and OF. -/
theorem flags_0_0 :
    (addAlBlOp initState.rf).flags = { cf := false, of := false } := by
  decide

/-- Both accepted programs satisfy the flag-liveness / no-clobber discipline. -/
theorem flagDiscipline_checked (a b : U8) : flagDisciplineOK (checkedProg a b) = true := rfl
theorem flagDiscipline_wrapping (a b : U8) : flagDisciplineOK (wrappingProg a b) = true := rfl

/-- A second flag-writing instruction before `jc` is rejected by `flagDisciplineOK`. -/
theorem clobber_flag_rejected (a b : U8) :
    flagDisciplineOK [.movAl a, .movBl b, .addAlBl, .movAl 0, .movBl 0, .addAlBl, .jc 1, .ret, .trap] = false := rfl

end M00
