/-
  M11 / PO-12: Static validation of raw addressing, unchecked-block preconditions,
  exact hardware ops, OS wrappers, and privilege profiles (Ring 3 user vs Ring 0 kernel).
  No privileged operation is ever executed on the host.
-/
namespace UnsafeCheck

inductive PrivilegeLevel where
  | ring3User
  | ring0Kernel
  deriving Repr, DecidableEq, Inhabited

inductive Effect where
  | pure
  | memRaw
  | syscall
  | privHw
  deriving Repr, DecidableEq, Inhabited

structure OpRequest where
  name : String
  effect : Effect
  inUnsafeBlock : Bool
  preconditionProved : Bool
  declaredEffects : List Effect
  profile : PrivilegeLevel
  deriving Repr, DecidableEq, Inhabited

inductive UnsafeError where
  | undeclaredEffect (op : String)
  | missingUnsafeBlock (op : String)
  | unprovedPrecondition (op : String)
  | privilegeDenied (op : String)
  deriving Repr, DecidableEq, Inhabited

def validateOp (req : OpRequest) : Except UnsafeError Unit :=
  if !req.declaredEffects.contains req.effect then
    .error (.undeclaredEffect req.name)
  else if req.effect != .pure && !req.inUnsafeBlock then
    .error (.missingUnsafeBlock req.name)
  else if req.effect != .pure && !req.preconditionProved then
    .error (.unprovedPrecondition req.name)
  else if req.effect == .privHw && req.profile != .ring0Kernel then
    .error (.privilegeDenied req.name)
  else
    .ok ()

end UnsafeCheck
