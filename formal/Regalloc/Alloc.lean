/-
  M05 / PO-06: Deterministic linear-scan register allocator, frame layout,
  live ranges, validated spills, ABI traffic accounting, and EAX zero-extension.
-/
import Mir.Ir
import Mir.Isa

namespace Regalloc

open Mir

/-- Physical register allocation location for a virtual register. -/
inductive Loc where
  | phys (r : PhysReg)
  | spill (slot : Nat)
  deriving Repr, DecidableEq, Inhabited

def Loc.toStr : Loc → String
  | .phys r =>
    match r with
    | .rax => "rax" | .rbx => "rbx" | .rcx => "rcx" | .rdx => "rdx"
    | .rsi => "rsi" | .rdi => "rdi" | .rbp => "rbp" | .rsp => "rsp"
    | .r8 => "r8" | .r9 => "r9" | .r10 => "r10" | .r11 => "r11"
    | .r12 => "r12" | .r13 => "r13" | .r14 => "r14" | .r15 => "r15"
  | .spill s => s!"[rbp-{(s + 1) * 8}]"

/-- System V AMD64 parameter registers (in order). -/
def sysvParamRegs : List PhysReg := [.rdi, .rsi, .rdx, .rcx, .r8, .r9]

/-- System V AMD64 callee-saved registers (preserved across calls). -/
def calleeSavedRegs : List PhysReg := [.rbx, .r12, .r13, .r14, .r15]

/-- System V AMD64 caller-saved registers (may be clobbered by calls). -/
def callerSavedRegs : List PhysReg := [.rax, .rcx, .rdx, .rsi, .rdi, .r8, .r9, .r10, .r11]

/-- Default allocatable GPR pool (caller-saved subset excluding scratch r10/r11). -/
def defaultPool : List PhysReg := [.rdi, .rsi, .rdx, .rcx, .r8, .r9, .rax]

structure AllocConfig where
  pool : List PhysReg := defaultPool
  allowSpill : Bool := true
  requireFixedAbi : Bool := true
  deriving Repr, Inhabited

structure LiveRange where
  vreg : VReg
  start : Nat
  finish : Nat
  deriving Repr, DecidableEq, Inhabited

def LiveRange.overlaps (a b : LiveRange) : Bool :=
  a.vreg != b.vreg && a.start ≤ b.finish && b.start ≤ a.finish

structure AllocResult where
  assignments : List (VReg × Loc)
  liveRanges : List LiveRange
  spillSlots : Nat
  frameSize : Nat
  spillTraffic : Nat
  abiTraffic : Nat
  deriving Repr, DecidableEq, Inhabited

inductive RegallocError where
  | spillForbidden (vreg : VReg)
  | missingAssignment (vreg : VReg)
  | conflict (v1 v2 : VReg) (r : PhysReg)
  | badFrameAlignment (frameSize : Nat)
  | badSpillSlot (vreg : VReg) (slot : Nat) (limit : Nat)
  | illegalHigh8 (vreg : VReg) (r : PhysReg) (hasRex : Bool)
  | badAbiReturn (vreg : VReg) (got : Loc)
  | badAbiParam (vreg : VReg) (expected : PhysReg) (got : Loc)
  | callBoundaryClobber (vreg : VReg) (r : PhysReg)
  deriving Repr, DecidableEq, Inhabited

def RegallocError.toStr : RegallocError → String
  | .spillForbidden v => s!"SPILL_FORBIDDEN v{v}"
  | .missingAssignment v => s!"MISSING_ASSIGN v{v}"
  | .conflict v1 v2 r => s!"CONFLICT v{v1} v{v2} {Loc.toStr (.phys r)}"
  | .badFrameAlignment sz => s!"BAD_FRAME_ALIGN {sz}"
  | .badSpillSlot v s lim => s!"BAD_SPILL_SLOT v{v} {s} >= {lim}"
  | .illegalHigh8 v r rex => s!"ILLEGAL_HIGH8 v{v} {Loc.toStr (.phys r)} rex={rex}"
  | .badAbiReturn v got => s!"BAD_ABI_RET v{v} {got.toStr}"
  | .badAbiParam v exp got => s!"BAD_ABI_PARAM v{v} exp={Loc.toStr (.phys exp)} got={got.toStr}"
  | .callBoundaryClobber v r => s!"CALL_CLOBBER v{v} {Loc.toStr (.phys r)}"

/-- Round frame size up to a 16-byte System V ABI alignment boundary. -/
def alignFrame16 (slots : Nat) : Nat :=
  let raw := slots * 8
  let rem := raw % 16
  if rem == 0 then raw else raw + (16 - rem)

/-- Architectural zero-extension when writing to a 32-bit GPR sub-register (e.g. EAX -> RAX). -/
def writeLow32 (full64 : Nat) (val32 : Nat) : Nat :=
  let _ := full64
  val32 % (2 ^ 32)

/-- Extract defs and uses from a single MIR instruction. -/
def instrVRegs : MirInstr → List VReg
  | .movImm d _ _ _ => [d]
  | .mov d s _ _ => [d, s]
  | .add d l r _ _ _ => [d, l, r]
  | .sub d l r _ _ _ => [d, l, r]
  | .imul d l r _ _ _ _ => [d, l, r]
  | .cmp l r _ _ => [l, r]
  | .test s _ _ => [s]
  | .setcc d _ _ => [d]
  | .avx2Vadd d l r _ => [d, l, r]

def termVRegs : MirTerm → List VReg
  | .ret (some s) _ _ => [s]
  | _ => []

/-- Insert or extend a virtual register's live range at instruction index `pos`. -/
def touchRange (ranges : List LiveRange) (v : VReg) (pos : Nat) : List LiveRange :=
  match ranges with
  | [] => [⟨v, pos, pos⟩]
  | r :: rs =>
    if r.vreg == v then
      ⟨r.vreg, min r.start pos, max r.finish pos⟩ :: rs
    else
      r :: touchRange rs v pos

def touchAll (ranges : List LiveRange) (vs : List VReg) (pos : Nat) : List LiveRange :=
  vs.foldl (fun acc v => touchRange acc v pos) ranges

/-- Compute linear-order live ranges for a MIR function. -/
def computeLiveRanges (f : MirFn) : List LiveRange :=
  let paramVs := f.params.map (fun (v, _, _) => v)
  let r0 := touchAll [] paramVs 0
  let stepBlock := fun (st : List LiveRange × Nat) (b : MirBlock) =>
    let (rs, pos) := st
    let (rs', pos') := b.instrs.foldl
      (fun (acc : List LiveRange × Nat) ins =>
        (touchAll acc.1 (instrVRegs ins) acc.2, acc.2 + 1))
      (rs, pos)
    (touchAll rs' (termVRegs b.term) pos', pos' + 1)
  (f.blocks.foldl stepBlock (r0, 1)).1

def lookupLoc (assigns : List (VReg × Loc)) (v : VReg) : Option Loc :=
  (assigns.find? (fun p => p.1 == v)).map (fun p => p.2)

/-- Count instructions that touch a spilled vreg (spill traffic, separate from ABI traffic). -/
def countSpillTraffic (f : MirFn) (assigns : List (VReg × Loc)) : Nat :=
  let isSpill := fun v => match lookupLoc assigns v with | some (.spill _) => true | _ => false
  f.blocks.foldl (fun acc b =>
    let bi := b.instrs.foldl (fun a ins => a + (instrVRegs ins).countP isSpill) 0
    let bt := (termVRegs b.term).countP isSpill
    acc + bi + bt) 0

/-- Count ABI moves (parameter entries that require placement beyond trivial identity). -/
def countAbiTraffic (f : MirFn) (assigns : List (VReg × Loc)) : Nat :=
  let pCount := f.params.zip sysvParamRegs |>.countP fun ((v, _, _), abiReg) =>
    match lookupLoc assigns v with
    | some (.phys r) => r != abiReg
    | _ => true
  let rCount := f.blocks.countP fun b =>
    match b.term with
    | .ret (some v) _ _ =>
      match lookupLoc assigns v with
      | some (.phys .rax) => false
      | _ => true
    | _ => false
  pCount + rCount

/-- Deterministic insertion sort of live ranges by `(start, vreg)`. -/
def insertRange (x : LiveRange) : List LiveRange → List LiveRange
  | [] => [x]
  | y :: ys =>
    if x.start < y.start || (x.start == y.start && x.vreg ≤ y.vreg) then
      x :: y :: ys
    else
      y :: insertRange x ys

def sortRanges (rs : List LiveRange) : List LiveRange :=
  rs.foldl (fun acc r => insertRange r acc) []

/-- Pick the first free physical register from `pool` not held by an overlapping active interval. -/
def pickFreeReg (pool : List PhysReg) (active : List (LiveRange × PhysReg)) (cur : LiveRange) : Option PhysReg :=
  pool.find? fun r =>
    !active.any (fun (ar, reg) => reg == r && ar.overlaps cur)

/-- Linear scan register allocation over sorted live ranges. -/
def linearScanAux (cfg : AllocConfig) :
    List LiveRange → List (LiveRange × PhysReg) → List (VReg × Loc) → Nat →
    Except RegallocError (List (VReg × Loc) × Nat)
  | [], _, assigns, spills => .ok (assigns, spills)
  | r :: rest, active, assigns, spills =>
    let active' := active.filter (fun (ar, _) => ar.finish ≥ r.start)
    match pickFreeReg cfg.pool active' r with
    | some reg =>
      linearScanAux cfg rest ((r, reg) :: active') (assigns ++ [(r.vreg, .phys reg)]) spills
    | none =>
      if cfg.allowSpill then
        linearScanAux cfg rest active' (assigns ++ [(r.vreg, .spill spills)]) (spills + 1)
      else
        .error (.spillForbidden r.vreg)

/-- Run deterministic linear-scan register allocation on a `MirFn`. -/
def allocFn (cfg : AllocConfig) (f : MirFn) : Except RegallocError AllocResult :=
  let ranges := sortRanges (computeLiveRanges f)
  match linearScanAux cfg ranges [] [] 0 with
  | .error e => .error e
  | .ok (assigns, spills) =>
    .ok {
      assignments := assigns
      liveRanges := ranges
      spillSlots := spills
      frameSize := alignFrame16 spills
      spillTraffic := countSpillTraffic f assigns
      abiTraffic := countAbiTraffic f assigns
    }

/-- Check pairwise interference conflicts in an assignment list. -/
def checkConflicts (ranges : List LiveRange) (assigns : List (VReg × Loc)) : Except RegallocError Unit :=
  let rec goPair (r1 : LiveRange) (l1 : Loc) : List LiveRange → Except RegallocError Unit
    | [] => .ok ()
    | r2 :: rs2 =>
      if r1.overlaps r2 then
        match l1, lookupLoc assigns r2.vreg with
        | .phys p1, some (.phys p2) =>
          if p1 == p2 then .error (.conflict r1.vreg r2.vreg p1)
          else goPair r1 l1 rs2
        | _, _ => goPair r1 l1 rs2
      else goPair r1 l1 rs2
  let rec go : List LiveRange → Except RegallocError Unit
    | [] => .ok ()
    | r :: rs =>
      match lookupLoc assigns r.vreg with
      | none => .error (.missingAssignment r.vreg)
      | some l =>
        match goPair r l rs with
        | .error e => .error e
        | .ok () => go rs
  go ranges

/-- Independently validate a register allocation result against live ranges,
spill policy, slot bounds, and 16-byte frame alignment. -/
def validateAlloc (cfg : AllocConfig) (res : AllocResult) : Except RegallocError Unit :=
  if res.frameSize % 16 != 0 then
    .error (.badFrameAlignment res.frameSize)
  else
    let rec checkAssigns : List (VReg × Loc) → Except RegallocError Unit
      | [] => .ok ()
      | (v, loc) :: rest =>
        match loc with
        | .spill s =>
          if !cfg.allowSpill then .error (.spillForbidden v)
          else if s ≥ res.spillSlots then .error (.badSpillSlot v s res.spillSlots)
          else checkAssigns rest
        | .phys _ => checkAssigns rest
    match checkAssigns res.assignments with
    | .error e => .error e
    | .ok () => checkConflicts res.liveRanges res.assignments

/-- Validate a `high8` view request against REX prefix and register restrictions. -/
def checkHigh8Alloc (v : VReg) (r : PhysReg) (hasRex : Bool) : Except RegallocError Unit :=
  if isLegalView r .high8 hasRex then .ok ()
  else .error (.illegalHigh8 v r hasRex)

/-- Validate that no virtual register live across a call boundary is placed in a
System V caller-saved register. Callee-saved registers and spill slots are accepted. -/
def checkCallBoundary (liveAcrossCall : List VReg) (assigns : List (VReg × Loc)) :
    Except RegallocError Unit :=
  match liveAcrossCall with
  | [] => .ok ()
  | v :: vs =>
    match lookupLoc assigns v with
    | none => .error (.missingAssignment v)
    | some (.spill _) => checkCallBoundary vs assigns
    | some (.phys r) =>
      if callerSavedRegs.contains r then
        .error (.callBoundaryClobber v r)
      else
        checkCallBoundary vs assigns

/-- Enforce System V AMD64 fixed parameter register placement when `cfg.requireFixedAbi` is true. -/
def checkFixedAbi (cfg : AllocConfig) (f : MirFn) (assigns : List (VReg × Loc)) :
    Except RegallocError Unit :=
  if !cfg.requireFixedAbi then .ok ()
  else
    let rec go : List ((VReg × RegWidth × Bool) × PhysReg) → Except RegallocError Unit
      | [] => .ok ()
      | ((v, _, _), abiReg) :: rest =>
        match lookupLoc assigns v with
        | none => .error (.missingAssignment v)
        | some (.phys r) =>
          if r == abiReg then go rest
          else .error (.badAbiParam v abiReg (.phys r))
        | some loc => .error (.badAbiParam v abiReg loc)
    go (f.params.zip sysvParamRegs)

def allocResultToStr (res : AllocResult) : String :=
  let asStr := String.intercalate ", " (res.assignments.map fun (v, l) => s!"v{v}->{l.toStr}")
  s!"spills={res.spillSlots} frame={res.frameSize} spill_traffic={res.spillTraffic} abi_traffic={res.abiTraffic} assign=[{asStr}]"

end Regalloc
