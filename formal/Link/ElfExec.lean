/-
  M07 / PO-09: Formal ELF64 executable artifact validator for pinned-linker outputs.
  Enforces ET_EXEC/EM_X86_64, valid PT_LOAD bounds, W^X permissions, entry point
  containment inside an executable PT_LOAD segment, and exact code-byte equality.
-/
namespace Link

structure Phdr where
  pType : Nat    -- 1 = PT_LOAD
  pFlags : Nat   -- 1 = PF_X, 2 = PF_W, 4 = PF_R
  pOffset : Nat
  pVaddr : Nat
  pFilesz : Nat
  pMemsz : Nat
  deriving Repr, DecidableEq, Inhabited

def PT_LOAD : Nat := 1
def PF_X : Nat := 1
def PF_W : Nat := 2

def Phdr.isLoad (p : Phdr) : Bool := p.pType == PT_LOAD
def Phdr.isExec (p : Phdr) : Bool := Nat.land p.pFlags PF_X != 0
def Phdr.isWrite (p : Phdr) : Bool := Nat.land p.pFlags PF_W != 0
def Phdr.isWX (p : Phdr) : Bool := p.isWrite && p.isExec

inductive LinkError where
  | badHeader
  | segmentOutOfBounds (idx : Nat)
  | writableExecutable (idx : Nat)
  | entryNotExecutable
  | codeMismatch
  deriving Repr, DecidableEq, Inhabited

def validatePhdrs (fileLen : Nat) (phdrs : List Phdr) (idx : Nat := 0) : Except LinkError Unit :=
  match phdrs with
  | [] => .ok ()
  | p :: rest =>
    if p.isLoad then
      if p.pOffset + p.pFilesz > fileLen || p.pFilesz > p.pMemsz then
        .error (.segmentOutOfBounds idx)
      else if p.isWX then
        .error (.writableExecutable idx)
      else
        validatePhdrs fileLen rest (idx + 1)
    else
      validatePhdrs fileLen rest (idx + 1)

def entryFileOffset (entry : Nat) (phdrs : List Phdr) : Option Nat :=
  match phdrs with
  | [] => none
  | p :: rest =>
    if p.isLoad && p.isExec && p.pVaddr ≤ entry && entry < p.pVaddr + p.pFilesz then
      some (p.pOffset + (entry - p.pVaddr))
    else
      entryFileOffset entry rest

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
      match entryFileOffset entry phdrs with
      | none => .error .entryNotExecutable
      | some off =>
        if sliceEq fileBytes off expectedText then .ok ()
        else .error .codeMismatch

end Link
