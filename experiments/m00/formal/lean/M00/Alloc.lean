/-
  G3: a constrained virtual-to-physical assignment with an interfering live
  interval, proved against the register-view aliases of the machine model.
-/
import M00.Machine

namespace M00

/-- A physical location view used by the assignment. -/
inductive View where
  | byte (i : Fin 8)
  | eax
  deriving Repr, DecidableEq

/-- Two views overlap when a write through one may change a read through the
other.  EAX covers bytes 0..3; AH is byte 1, AL is byte 0. -/
def Overlap : View → View → Prop
  | .byte i, .byte j => i = j
  | .byte i, .eax => (i : Nat) < 4
  | .eax, .byte j => (j : Nat) < 4
  | .eax, .eax => True

/-- A virtual value with its live interval and assigned view. -/
structure Live where
  id : Nat
  start : Nat
  stop : Nat
  view : View
  deriving Repr

/-- Two live ranges interfere when they overlap in time. -/
def Interferes (l1 l2 : Live) : Prop := l1.start < l2.stop ∧ l2.start < l1.stop

/-- An assignment is valid when interfering values never share an
overlapping view. -/
def Valid (l1 l2 : Live) : Prop :=
  Interferes l1 l2 → ¬ Overlap l1.view l2.view

/-- First live value: defined before the second and used after it. -/
def live1 : Live := { id := 1, start := 0, stop := 4, view := .byte 1 }

/-- Second live value, interfering with `live1`. -/
def live2 : Live := { id := 2, start := 2, stop := 3, view := .byte 0 }

/-- An interfering assignment through EAX overlaps AH (byte 1). -/
def live2Eax : Live := { id := 2, start := 2, stop := 3, view := .eax }

/-- A same-view assignment is also rejected. -/
def live2Same : Live := { id := 2, start := 2, stop := 3, view := .byte 1 }

theorem live_interferes : Interferes live1 live2 := by simp [Interferes, live1, live2]

/-- AH/AL assignment is accepted. -/
theorem valid_ah_al : Valid live1 live2 := by
  intro _ h
  simp [live1, live2, Overlap] at h

/-- AH/EAX assignment is rejected: the intervals interfere and EAX covers AH. -/
theorem invalid_ah_eax : ¬ Valid live1 live2Eax := by
  intro hv
  have hi : Interferes live1 live2Eax := by simp [Interferes, live1, live2Eax]
  have ho : Overlap live1.view live2Eax.view := by simp [live1, live2Eax, Overlap]
  exact hv hi ho

/-- AH/AH assignment is rejected: the same register view cannot hold two
simultaneously live values. -/
theorem invalid_ah_ah : ¬ Valid live1 live2Same := by
  intro hv
  have hi : Interferes live1 live2Same := by simp [Interferes, live1, live2Same]
  have ho : Overlap live1.view live2Same.view := by simp [live1, live2Same, Overlap]
  exact hv hi ho

/-- The accepted assignment preserves the live value: writing AL leaves the
AH-held value intact. -/
theorem valid_assignment_preserves (r : Reg) (v : U8) :
    (r.writeAl v).ah = r.ah := Reg.writeAl_ah r v

/-- The rejected EAX assignment can destroy the AH-held value: a 32-bit write
zero-extends and overwrites byte 1. -/
theorem invalid_assignment_violates :
    ∃ (r : Reg) (v : UInt32), (r.writeEax v).bytes 1 ≠ r.bytes 1 := by
  refine ⟨⟨fun _ => 0⟩, 256, ?_⟩
  simp [Reg.writeEax]

/-- A 32-bit write always zeroes bytes 4..7, so any value held there must not
be live across it. -/
theorem eax_write_zeroes_high (r : Reg) (v : UInt32) (i : Fin 8) (h : 4 ≤ (i : Nat)) :
    (r.writeEax v).bytes i = 0 := Reg.writeEax_high r v i h

end M00
