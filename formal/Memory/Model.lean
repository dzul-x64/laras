/-
  M10 / PO-12: Memory model enforcing object identity, provenance tags, layout
  alignment, bounds checks, lifetime/stale-pointer rejection, mutability/alias
  conflicts, and uninitialized read rejection.
-/
namespace Memory

abbrev ObjId := Nat

structure MemObj where
  id : ObjId
  size : Nat
  align : Nat
  alive : Bool
  mutable : Bool
  initialized : Bool
  activeMutBorrow : Bool
  deriving Repr, DecidableEq, Inhabited

structure Ptr where
  prov : ObjId
  offset : Nat
  deriving Repr, DecidableEq, Inhabited

inductive MemError where
  | unknownObject (id : ObjId)
  | stalePointer (id : ObjId)
  | outOfBounds (id : ObjId) (off size : Nat)
  | unaligned (off align : Nat)
  | immutableWrite (id : ObjId)
  | aliasConflict (id : ObjId)
  | uninitializedRead (id : ObjId)
  deriving Repr, DecidableEq, Inhabited

def findObj (objs : List MemObj) (id : ObjId) : Option MemObj :=
  objs.find? (fun o => o.id == id)

def checkRead (objs : List MemObj) (p : Ptr) (len : Nat) (reqAlign : Nat) :
    Except MemError Unit :=
  match findObj objs p.prov with
  | none => .error (.unknownObject p.prov)
  | some o =>
    if !o.alive then .error (.stalePointer o.id)
    else if p.offset % reqAlign != 0 then .error (.unaligned p.offset reqAlign)
    else if p.offset + len > o.size then .error (.outOfBounds o.id p.offset o.size)
    else if !o.initialized then .error (.uninitializedRead o.id)
    else if o.activeMutBorrow then .error (.aliasConflict o.id)
    else .ok ()

def checkWrite (objs : List MemObj) (p : Ptr) (len : Nat) (reqAlign : Nat) :
    Except MemError Unit :=
  match findObj objs p.prov with
  | none => .error (.unknownObject p.prov)
  | some o =>
    if !o.alive then .error (.stalePointer o.id)
    else if !o.mutable then .error (.immutableWrite o.id)
    else if p.offset % reqAlign != 0 then .error (.unaligned p.offset reqAlign)
    else if p.offset + len > o.size then .error (.outOfBounds o.id p.offset o.size)
    else .ok ()

end Memory
