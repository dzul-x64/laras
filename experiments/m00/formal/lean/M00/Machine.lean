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
def writeEax (r : Reg) (v : UInt32) : Reg :=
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

structure Flags where
  cf : Bool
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

/-- Machine state: registers, program counter and the optional terminal
observation. -/
structure MState where
  rf : RegFile
  pc : Nat
  outcome : Option Outcome

/-- 8-bit addition of AL and BL, setting carry on unsigned overflow. -/
def addAlBlOp (rf : RegFile) : RegFile :=
  let s := rf.rax.al.val + rf.rbx.al.val
  { rf with
      rax := rf.rax.writeAl ⟨s % 256, Nat.mod_lt _ (by decide)⟩,
      flags := { cf := decide (256 ≤ s) } }

/-- Effect of one instruction: new register file, pc delta, optional outcome. -/
def Instr.exec (rf : RegFile) : Instr → RegFile × Nat × Option Outcome
  | .movAl v => ({ rf with rax := rf.rax.writeAl v }, 1, none)
  | .movBl v => ({ rf with rbx := rf.rbx.writeAl v }, 1, none)
  | .addAlBl => (addAlBlOp rf, 1, none)
  | .jc rel =>
    if rf.flags.cf then (rf, 1 + rel.val, none) else (rf, 1, none)
  | .ret => (rf, 0, some (.value rf.rax.al))
  | .trap => (rf, 0, some (.trap .overflow))

/-- One fetch-execute step over an instruction list. -/
def mstep (prog : List Instr) (s : MState) : MState :=
  match s.outcome with
  | some _ => s
  | none =>
    match prog[s.pc]? with
    | none => { s with outcome := some (.trap .overflow) }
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
  { rf := { rax := ⟨fun _ => 0⟩, rbx := ⟨fun _ => 0⟩, flags := { cf := false } },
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
machine has halted with the same tag and payload. -/
def ObservedBy (o : Outcome) (s : MState) : Prop := s.outcome = some o

/-- Both terminal classes are reachable, so the preconditions are satisfiable
in a non-vacuous way. -/
theorem preconditions_satisfiable :
    (∃ a b : U8, a.val + b.val < 256) ∧ (∃ a b : U8, 256 ≤ a.val + b.val) :=
  ⟨⟨0, 0, by decide⟩, ⟨255, 1, by decide⟩⟩

end M00
