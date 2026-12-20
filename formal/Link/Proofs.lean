/-
  M07 / M17 / A6: Machine-checked theorems for whole-executable ELF64 static
  artifact validation, W^X and page-alias rejection, alignment/bounds checks,
  no dynamic segments, no extra exec segments, and exact code-byte equality.
-/
import Link.ElfExec

namespace Link

def validPhdr : Phdr :=
  { pType := PT_LOAD, pFlags := 5, pOffset := 0, pVaddr := 0x400000, pFilesz := 4, pMemsz := 4, pAlign := 4096 }

def rwxPhdr : Phdr :=
  { pType := PT_LOAD, pFlags := 7, pOffset := 0, pVaddr := 0x400000, pFilesz := 4, pMemsz := 4, pAlign := 4096 }

def sampleText : List UInt8 := [0x00, 0xC8, 0x72, 0x01]
def tamperedText : List UInt8 := [0x00, 0xC8, 0x70, 0x01]

theorem valid_artifact_accepted :
    validateArtifact 2 62 sampleText 0x400000 [validPhdr] sampleText = .ok () := rfl

theorem tampered_byte_rejected :
    validateArtifact 2 62 tamperedText 0x400000 [validPhdr] sampleText = .error .codeMismatch := rfl

theorem rwx_segment_rejected :
    validateArtifact 2 62 sampleText 0x400000 [rwxPhdr] sampleText = .error (.writableExecutable 0) := rfl

theorem bad_entry_rejected :
    validateArtifact 2 62 sampleText 0x500000 [validPhdr] sampleText = .error (.extraExecSegment 0) := rfl

theorem bad_machine_rejected :
    validateArtifact 2 3 sampleText 0x400000 [validPhdr] sampleText = .error .badHeader := rfl

theorem wx_always_rejected (p : Phdr) (hload : p.isLoad = true) (hnotdyn : p.isForbiddenSeg = false)
    (hwx : p.isWX = true) (fileLen : Nat)
    (hbounds : p.pOffset + p.pFilesz ≤ fileLen ∧ p.pFilesz ≤ p.pMemsz)
    (hcong : p.pOffset % PAGE_SIZE = p.pVaddr % PAGE_SIZE)
    (halign : p.pAlign ≤ 1 ∨ (isPowerOfTwo p.pAlign = true ∧ p.pOffset % p.pAlign = p.pVaddr % p.pAlign)) :
    validatePhdrs fileLen [p] = .error (.writableExecutable 0) := by
  unfold validatePhdrs
  cases halign with
  | inl hle =>
    simp [hnotdyn, hload, hwx, hcong, show ¬(p.pFilesz > p.pMemsz) by omega,
          show ¬(p.pOffset + p.pFilesz > fileLen) by omega, show ¬(p.pAlign > 1) by omega]
  | inr hok =>
    simp [hnotdyn, hload, hwx, hcong, show ¬(p.pFilesz > p.pMemsz) by omega,
          show ¬(p.pOffset + p.pFilesz > fileLen) by omega, hok.1, hok.2]

theorem wx_in_list_rejected (fileLen idx : Nat) (seen : List (Nat × Nat × Bool × Bool))
    (pre suf : List Phdr) (p : Phdr)
    (hload : p.isLoad = true) (hnotdyn : p.isForbiddenSeg = false) (hwx : p.isWX = true) :
    validatePhdrs fileLen (pre ++ p :: suf) idx seen ≠ .ok () := by
  induction pre generalizing idx seen with
  | nil =>
    simp only [List.nil_append]
    unfold validatePhdrs
    simp only [hnotdyn, hload, hwx]
    split <;> try simp
    split <;> try simp
    split <;> try simp
    split <;> try simp
    split <;> simp
  | cons q qs ih =>
    simp only [List.cons_append]
    unfold validatePhdrs
    split <;> try simp
    split
    · split <;> try simp
      split <;> try simp
      split <;> try simp
      split <;> try simp
      split <;> try simp
      cases checkPageOverlap (pageFloor q.pVaddr) (pageCeil (q.pVaddr + q.pMemsz))
          q.isWrite q.isExec idx seen with
      | error e => simp
      | ok _ => exact ih (idx + 1) _
    · exact ih (idx + 1) seen

/-- A6: Matching file bytes that cross past the executable segment's `pFilesz` are rejected. -/
def shortExecPhdr : Phdr :=
  { pType := PT_LOAD, pFlags := 5, pOffset := 0, pVaddr := 0x400000, pFilesz := 2, pMemsz := 4, pAlign := 4096 }

theorem text_crossing_segment_end_rejected :
    validateArtifact 2 62 sampleText 0x400000 [shortExecPhdr] sampleText =
      .error .textExceedsExecSegment := rfl

/-- A6: Overlapping executable `PT_LOAD` segments covering `e_entry` are rejected as ambiguous. -/
theorem ambiguous_exec_mapping_rejected :
    validateArtifact 2 62 sampleText 0x400000 [validPhdr, validPhdr] sampleText =
      .error (.ambiguousExecMapping 1) := rfl

/-- A6: Dynamic loading segments (`PT_DYNAMIC` / `PT_INTERP` / `PT_TLS`) are forbidden. -/
def dynPhdr : Phdr :=
  { pType := PT_DYNAMIC, pFlags := 6, pOffset := 0, pVaddr := 0x400000, pFilesz := 0, pMemsz := 0, pAlign := 8 }

theorem dynamic_segment_rejected :
    validateArtifact 2 62 sampleText 0x400000 [validPhdr, dynPhdr] sampleText =
      .error (.dynamicSegmentForbidden 1) := rfl

/-- A6: Page-level W/X alias between separate `PT_LOAD` segments is rejected. -/
def rwAliasPhdr : Phdr :=
  { pType := PT_LOAD, pFlags := 6, pOffset := 4, pVaddr := 0x400004, pFilesz := 0, pMemsz := 4, pAlign := 4096 }

/-- A6 (Reaudit 70de17e): Paired load-page congruence tests independent of `p_align`. -/
def congruentAlign1Phdr : Phdr :=
  { pType := PT_LOAD, pFlags := 5, pOffset := 0x100, pVaddr := 0x401100, pFilesz := 4, pMemsz := 4, pAlign := 1 }

def mismatchAlign1Phdr : Phdr :=
  { pType := PT_LOAD, pFlags := 5, pOffset := 0x100, pVaddr := 0x401000, pFilesz := 4, pMemsz := 4, pAlign := 1 }

def mismatchAlign0Phdr : Phdr :=
  { pType := PT_LOAD, pFlags := 5, pOffset := 0x100, pVaddr := 0x401000, pFilesz := 4, pMemsz := 4, pAlign := 0 }

def mismatchAlign256Phdr : Phdr :=
  { pType := PT_LOAD, pFlags := 5, pOffset := 0x100, pVaddr := 0x401000, pFilesz := 4, pMemsz := 4, pAlign := 256 }

theorem page_congruent_align1_accepted :
    validatePhdrs 0x200 [congruentAlign1Phdr] = .ok () := rfl

theorem page_mismatch_align1_rejected :
    validatePhdrs 0x200 [mismatchAlign1Phdr] = .error (.pageCongruenceMismatch 0) := rfl

theorem page_mismatch_align0_rejected :
    validatePhdrs 0x200 [mismatchAlign0Phdr] = .error (.pageCongruenceMismatch 0) := rfl

theorem page_mismatch_align256_rejected :
    validatePhdrs 0x200 [mismatchAlign256Phdr] = .error (.pageCongruenceMismatch 0) := rfl

theorem wx_page_alias_rejected :
    validateArtifact 2 62 sampleText 0x400000 [validPhdr, rwAliasPhdr] sampleText =
      .error (.writableExecutableAlias 1) := rfl

/-- A6: Unapproved extra executable `PT_LOAD` segment outside `e_entry` is rejected. -/
def extraExecPhdr : Phdr :=
  { pType := PT_LOAD, pFlags := 5, pOffset := 0, pVaddr := 0x500000, pFilesz := 4, pMemsz := 4, pAlign := 4096 }

theorem extra_exec_segment_rejected :
    validateArtifact 2 62 sampleText 0x400000 [validPhdr, extraExecPhdr] sampleText =
      .error (.extraExecSegment 1) := rfl

/-- A6: Invalid `pFilesz > pMemsz` is rejected. -/
def badMemSzPhdr : Phdr :=
  { pType := PT_LOAD, pFlags := 5, pOffset := 0, pVaddr := 0x400000, pFilesz := 4, pMemsz := 2, pAlign := 4096 }

theorem invalid_file_mem_size_rejected :
    validateArtifact 2 62 sampleText 0x400000 [badMemSzPhdr] sampleText =
      .error (.invalidFileMemSize 0) := rfl

/-- A6: Misaligned `pOffset % pAlign != pVaddr % pAlign` is rejected. -/
def badAlignPhdr : Phdr :=
  { pType := PT_LOAD, pFlags := 5, pOffset := 0, pVaddr := 0x400001, pFilesz := 4, pMemsz := 4, pAlign := 4096 }

theorem bad_alignment_rejected :
    validateArtifact 2 62 sampleText 0x400001 [badAlignPhdr] sampleText =
      .error (.badAlignment 0) := rfl

end Link
