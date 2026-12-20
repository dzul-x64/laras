/-
  M07 / PO-09: Machine-checked theorems for linked artifact validation,
  W^X enforcement, entry containment, and tamper rejection.
-/
import Link.ElfExec

namespace Link

def validPhdr : Phdr :=
  { pType := PT_LOAD, pFlags := 5, pOffset := 0, pVaddr := 0x400000, pFilesz := 4, pMemsz := 4 }

def rwxPhdr : Phdr :=
  { pType := PT_LOAD, pFlags := 7, pOffset := 0, pVaddr := 0x400000, pFilesz := 4, pMemsz := 4 }

def sampleText : List UInt8 := [0x00, 0xC8, 0x72, 0x01]
def tamperedText : List UInt8 := [0x00, 0xC8, 0x70, 0x01]

theorem valid_artifact_accepted :
    validateArtifact 2 62 sampleText 0x400000 [validPhdr] sampleText = .ok () := rfl

theorem tampered_byte_rejected :
    validateArtifact 2 62 tamperedText 0x400000 [validPhdr] sampleText = .error .codeMismatch := rfl

theorem rwx_segment_rejected :
    validateArtifact 2 62 sampleText 0x400000 [rwxPhdr] sampleText = .error (.writableExecutable 0) := rfl

theorem bad_entry_rejected :
    validateArtifact 2 62 sampleText 0x500000 [validPhdr] sampleText = .error .entryNotExecutable := rfl

theorem bad_machine_rejected :
    validateArtifact 2 3 sampleText 0x400000 [validPhdr] sampleText = .error .badHeader := rfl

theorem wx_always_rejected (p : Phdr) (hload : p.isLoad = true) (hnotdyn : p.isDynamicOrInterp = false)
    (hwx : p.isWX = true) (fileLen : Nat)
    (hbounds : p.pOffset + p.pFilesz ≤ fileLen ∧ p.pFilesz ≤ p.pMemsz) :
    validatePhdrs fileLen [p] = .error (.writableExecutable 0) := by
  unfold validatePhdrs
  simp [hnotdyn, hload, hwx, hbounds.1, hbounds.2]

theorem wx_in_list_rejected (fileLen idx : Nat) (pre suf : List Phdr) (p : Phdr)
    (hload : p.isLoad = true) (hnotdyn : p.isDynamicOrInterp = false) (hwx : p.isWX = true) :
    validatePhdrs fileLen (pre ++ p :: suf) idx ≠ .ok () := by
  induction pre generalizing idx with
  | nil =>
    simp only [List.nil_append]
    unfold validatePhdrs
    by_cases h1 : p.pOffset + p.pFilesz > fileLen || p.pFilesz > p.pMemsz
    · simp [hnotdyn, hload, h1]
    · simp [hnotdyn, hload, h1, hwx]
  | cons q qs ih =>
    simp only [List.cons_append]
    unfold validatePhdrs
    by_cases hqd : q.isDynamicOrInterp = true
    · simp [hqd]
    · by_cases hql : q.isLoad = true
      · by_cases hqb : q.pOffset + q.pFilesz > fileLen || q.pFilesz > q.pMemsz
        · simp [hqd, hql, hqb]
        · by_cases hqwx : q.isWX = true
          · simp [hqd, hql, hqb, hqwx]
          · simp [hqd, hql, hqb, hqwx]; exact ih (idx + 1)
      · simp [hqd, hql]; exact ih (idx + 1)

/-- F04: Matching file bytes that cross past the executable segment's `pFilesz` are rejected. -/
def shortExecPhdr : Phdr :=
  { pType := PT_LOAD, pFlags := 5, pOffset := 0, pVaddr := 0x400000, pFilesz := 2, pMemsz := 4 }

theorem text_crossing_segment_end_rejected :
    validateArtifact 2 62 sampleText 0x400000 [shortExecPhdr] sampleText =
      .error .textExceedsExecSegment := rfl

/-- F04: Overlapping executable `PT_LOAD` segments covering `e_entry` are rejected as ambiguous. -/
theorem ambiguous_exec_mapping_rejected :
    validateArtifact 2 62 sampleText 0x400000 [validPhdr, validPhdr] sampleText =
      .error (.ambiguousExecMapping 1) := rfl

/-- F04: Dynamic loading segments (`PT_DYNAMIC` / `PT_INTERP`) are forbidden in static profile. -/
def dynPhdr : Phdr :=
  { pType := PT_DYNAMIC, pFlags := 6, pOffset := 0, pVaddr := 0x400000, pFilesz := 0, pMemsz := 0 }

theorem dynamic_segment_rejected :
    validateArtifact 2 62 sampleText 0x400000 [validPhdr, dynPhdr] sampleText =
      .error (.dynamicSegmentForbidden 1) := rfl

end Link
