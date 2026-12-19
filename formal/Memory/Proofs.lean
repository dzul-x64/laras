/-
  M10 / PO-12: Machine-checked theorems for bounds, alignment, provenance,
  lifetime (stale pointer), mutability, alias conflicts, and uninitialized reads.
-/
import Memory.Model

namespace Memory

def liveMutBuf : MemObj := ⟨1, 16, 8, true, true, true, false⟩
def freedBuf : MemObj := ⟨2, 16, 8, false, true, true, false⟩
def immutBuf : MemObj := ⟨3, 16, 8, true, false, true, false⟩
def uninitBuf : MemObj := ⟨4, 16, 8, true, true, false, false⟩
def aliasedBuf : MemObj := ⟨5, 16, 8, true, true, true, true⟩

def allObjs : List MemObj := [liveMutBuf, freedBuf, immutBuf, uninitBuf, aliasedBuf]

theorem valid_read_ok : checkRead allObjs ⟨1, 8⟩ 8 8 = .ok () := rfl
theorem valid_write_ok : checkWrite allObjs ⟨1, 0⟩ 8 8 = .ok () := rfl
theorem stale_ptr_rejected : checkRead allObjs ⟨2, 0⟩ 4 4 = .error (.stalePointer 2) := rfl
theorem oob_read_rejected : checkRead allObjs ⟨1, 12⟩ 8 4 = .error (.outOfBounds 1 12 16) := rfl
theorem unaligned_rejected : checkRead allObjs ⟨1, 2⟩ 4 4 = .error (.unaligned 2 4) := rfl
theorem immut_write_rejected : checkWrite allObjs ⟨3, 0⟩ 4 4 = .error (.immutableWrite 3) := rfl
theorem uninit_read_rejected : checkRead allObjs ⟨4, 0⟩ 4 4 = .error (.uninitializedRead 4) := rfl
theorem alias_conflict_rejected : checkRead allObjs ⟨5, 0⟩ 4 4 = .error (.aliasConflict 5) := rfl

end Memory
