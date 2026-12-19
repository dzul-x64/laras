/-
  M05 / PO-06: Machine-checked theorems for 16-byte frame alignment, EAX zero-extension,
  high-byte REX restrictions, System V call-boundary preservation, spilling vs no-spill
  rejection, and interference conflict detection.
-/
import Regalloc.Alloc
import Mir.Proofs

namespace Regalloc

open Mir

theorem alignFrame16_mod16 (n : Nat) : alignFrame16 n % 16 = 0 := by
  unfold alignFrame16
  by_cases h : n * 8 % 16 = 0
  · simp [h]
  · simp [h]; omega

theorem writeLow32_zero_extends (hi val32 : Nat) : writeLow32 hi val32 < 2 ^ 32 := by
  unfold writeLow32
  exact Nat.mod_lt val32 (by decide)

theorem writeLow32_witness : writeLow32 0xFFFFFFFF12345678 0x0000002A = 0x2A := rfl

theorem high8_rex_rejected :
    checkHigh8Alloc 0 .rax true = .error (.illegalHigh8 0 .rax true) := rfl

theorem high8_r8_rejected :
    checkHigh8Alloc 0 .r8 false = .error (.illegalHigh8 0 .r8 false) := rfl

theorem high8_rax_norex_ok :
    checkHigh8Alloc 0 .rax false = .ok () := rfl

theorem call_boundary_clobber_rax_rejected :
    checkCallBoundary [0] [(0, .phys .rax)] = .error (.callBoundaryClobber 0 .rax) := rfl

theorem call_boundary_clobber_rdi_rejected :
    checkCallBoundary [0] [(0, .phys .rdi)] = .error (.callBoundaryClobber 0 .rdi) := rfl

theorem call_boundary_callee_saved_ok :
    checkCallBoundary [0] [(0, .phys .rbx)] = .ok () := rfl

theorem call_boundary_spill_ok :
    checkCallBoundary [0] [(0, .spill 0)] = .ok () := rfl

/-- `checkedAddU8Mir` allocates with 0 spills and passes independent validation. -/
theorem checkedAdd_u8_alloc_valid :
    match allocFn {} checkedAddU8Mir with
    | .ok res => res.spillSlots = 0 ∧ validateAlloc {} res = .ok ()
    | .error _ => False := ⟨rfl, rfl⟩

/-- High-pressure MIR function requiring 3 simultaneously live registers. -/
def highPressureMir : MirFn :=
  { name := "high_pressure"
    params := [(0, .w64, false), (1, .w64, false)]
    retWidth := .w64
    entry := 0
    blocks := [
      ⟨0, [
        .add 2 0 1 .w64 false 1,
        .add 3 2 0 .w64 false 2,
        .add 4 3 1 .w64 false 3
      ], .ret (some 4) .w64 4⟩
    ] }

theorem no_spill_rejects_pressure :
    (allocFn { pool := [.rdi, .rsi], allowSpill := false } highPressureMir).isOk = false := rfl

theorem spill_accepts_pressure_and_validates :
    match allocFn { pool := [.rdi, .rsi], allowSpill := true } highPressureMir with
    | .ok res => res.spillSlots > 0 ∧ validateAlloc { pool := [.rdi, .rsi], allowSpill := true } res = .ok ()
    | .error _ => False := ⟨by decide, rfl⟩

/-- Corrupted allocation with two overlapping live ranges assigned the same physical register. -/
theorem overlapping_live_same_reg_rejected :
    validateAlloc {} {
      assignments := [(0, .phys .rdi), (1, .phys .rdi)]
      liveRanges := [⟨0, 0, 2⟩, ⟨1, 1, 3⟩]
      spillSlots := 0
      frameSize := 0
      spillTraffic := 0
      abiTraffic := 0
    } = .error (.conflict 0 1 .rdi) := rfl

theorem fixed_abi_param_ok :
    checkFixedAbi {} checkedAddU8Mir [(0, .phys .rdi), (1, .phys .rsi)] = .ok () := rfl

theorem fixed_abi_param_mismatch_rejected :
    checkFixedAbi {} checkedAddU8Mir [(0, .phys .rax), (1, .phys .rsi)] =
      .error (.badAbiParam 0 .rdi (.phys .rax)) := rfl

theorem fixed_abi_disabled_allows_non_abi :
    checkFixedAbi { requireFixedAbi := false } checkedAddU8Mir
      [(0, .phys .rax), (1, .phys .rsi)] = .ok () := rfl

end Regalloc
