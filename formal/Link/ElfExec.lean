/-
  M07 / M17 / A6: Formal ELF64 executable artifact validator for static
  baseline64 linker outputs.
  Enforces ET_EXEC/EM_X86_64, no PT_DYNAMIC/PT_INTERP/PT_TLS, p_filesz <= p_memsz,
  valid power-of-two p_align, strict W^X, no overlapping PT_LOAD page intervals
  (no W/X page aliasing), unique executable PT_LOAD covering the entire
  [entry, entry + expectedText.length) range, no extra executable PT_LOAD segments,
  and exact code-byte equality.
-/
namespace Link

structure Phdr where
  pType : Nat    -- 1 = PT_LOAD
  pFlags : Nat   -- 1 = PF_X, 2 = PF_W, 4 = PF_R
  pOffset : Nat
  pVaddr : Nat
  pFilesz : Nat
  pMemsz : Nat
  pAlign : Nat := 4096
  deriving Repr, DecidableEq, Inhabited

def PT_LOAD : Nat := 1
def PT_DYNAMIC : Nat := 2
def PT_INTERP : Nat := 3
def PT_TLS : Nat := 7
def PF_X : Nat := 1
def PF_W : Nat := 2
def PAGE_SIZE : Nat := 4096

def isPowerOfTwo (n : Nat) : Bool :=
  n > 0 && Nat.land n (n - 1) == 0

def pageFloor (addr : Nat) : Nat :=
  (addr / PAGE_SIZE) * PAGE_SIZE

def pageCeil (addr : Nat) : Nat :=
  ((addr + PAGE_SIZE - 1) / PAGE_SIZE) * PAGE_SIZE

def Phdr.isLoad (p : Phdr) : Bool := p.pType == PT_LOAD
def Phdr.isForbiddenSeg (p : Phdr) : Bool :=
  p.pType == PT_DYNAMIC || p.pType == PT_INTERP || p.pType == PT_TLS
def Phdr.isExec (p : Phdr) : Bool := Nat.land p.pFlags PF_X != 0
def Phdr.isWrite (p : Phdr) : Bool := Nat.land p.pFlags PF_W != 0
def Phdr.isWX (p : Phdr) : Bool := p.isWrite && p.isExec

inductive LinkError where
  | badHeader
  | invalidFileMemSize (idx : Nat)
  | badAlignment (idx : Nat)
  | pageCongruenceMismatch (idx : Nat)
  | segmentOutOfBounds (idx : Nat)
  | writableExecutable (idx : Nat)
  | dynamicSegmentForbidden (idx : Nat)
  | overlappingLoadSegment (idx : Nat)
  | writableExecutableAlias (idx : Nat)
  | extraExecSegment (idx : Nat)
  | ambiguousExecMapping (idx : Nat)
  | entryNotExecutable
  | textExceedsExecSegment
  | codeMismatch
  deriving Repr, DecidableEq, Inhabited

def checkPageOverlap (lo hi : Nat) (isW isX : Bool) (idx : Nat)
    (prev : List (Nat × Nat × Bool × Bool)) : Except LinkError Unit :=
  match prev with
  | [] => .ok ()
  | (plo, phi, pw, px) :: rest =>
    if lo < phi && plo < hi then
      if (isW && px) || (isX && pw) then
        .error (.writableExecutableAlias idx)
      else if isX && px then
        .error (.ambiguousExecMapping idx)
      else
        .error (.overlappingLoadSegment idx)
    else
      checkPageOverlap lo hi isW isX idx rest

def validatePhdrs (fileLen : Nat) (phdrs : List Phdr) (idx : Nat := 0)
    (seen : List (Nat × Nat × Bool × Bool) := []) : Except LinkError Unit :=
  match phdrs with
  | [] => .ok ()
  | p :: rest =>
    if p.isForbiddenSeg then
      .error (.dynamicSegmentForbidden idx)
    else if p.isLoad then
      if p.pFilesz > p.pMemsz then
        .error (.invalidFileMemSize idx)
      else if p.pAlign > 1 && (!isPowerOfTwo p.pAlign || p.pOffset % p.pAlign != p.pVaddr % p.pAlign) then
        .error (.badAlignment idx)
      else if p.pOffset % PAGE_SIZE != p.pVaddr % PAGE_SIZE then
        .error (.pageCongruenceMismatch idx)
      else if p.pOffset + p.pFilesz > fileLen then
        .error (.segmentOutOfBounds idx)
      else if p.isWX then
        .error (.writableExecutable idx)
      else
        let pgLo := pageFloor p.pVaddr
        let pgHi := pageCeil (p.pVaddr + p.pMemsz)
        match checkPageOverlap pgLo pgHi p.isWrite p.isExec idx seen with
        | .error e => .error e
        | .ok () =>
          validatePhdrs fileLen rest (idx + 1) ((pgLo, pgHi, p.isWrite, p.isExec) :: seen)
    else
      validatePhdrs fileLen rest (idx + 1) seen

/-- Returns `(fileOff, segFileEnd)` of the unique executable `PT_LOAD` segment
covering `entry`, rejecting ambiguous mappings and extra executable segments. -/
def entryFileOffsetAndEnd (entry : Nat) (phdrs : List Phdr) (idx : Nat := 0)
    (acc : Option (Nat × Nat) := none) : Except LinkError (Nat × Nat) :=
  match phdrs with
  | [] =>
    match acc with
    | some pair => .ok pair
    | none => .error .entryNotExecutable
  | p :: rest =>
    if p.isLoad && p.isExec then
      if p.pVaddr ≤ entry && entry < p.pVaddr + p.pFilesz then
        match acc with
        | some _ => .error (.ambiguousExecMapping idx)
        | none =>
          let off := p.pOffset + (entry - p.pVaddr)
          let segEnd := p.pOffset + p.pFilesz
          entryFileOffsetAndEnd entry rest (idx + 1) (some (off, segEnd))
      else
        .error (.extraExecSegment idx)
    else
      entryFileOffsetAndEnd entry rest (idx + 1) acc

def sliceEq (buf : List UInt8) (off : Nat) (expected : List UInt8) : Bool :=
  (buf.drop off).take expected.length == expected

def validateArtifact (eType eMachine : Nat) (fileBytes : List UInt8) (entry : Nat)
    (phdrs : List Phdr) (expectedText : List UInt8) : Except LinkError Unit :=
  if eType != 2 || eMachine != 62 then
    .error .badHeader
  else
    match validatePhdrs fileBytes.length phdrs with
    | .error e => .error e
    | .ok () =>
      match entryFileOffsetAndEnd entry phdrs with
      | .error e => .error e
      | .ok (off, segEnd) =>
        if off + expectedText.length > segEnd then
          .error .textExceedsExecSegment
        else if sliceEq fileBytes off expectedText then
          .ok ()
        else
          .error .codeMismatch

end Link
