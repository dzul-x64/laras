/-
  M09 / PO-11: System V AMD64 ABI signatures, qualified directory-module import
  resolution, ABI drift detection, cache invalidation, and foreign contract gating.
-/
namespace Abi

inductive AbiType where
  | u8 | u32 | u64 | i64 | bool | void
  deriving Repr, DecidableEq, Inhabited

structure FnSig where
  moduleName : String
  fnName : String
  params : List AbiType
  ret : AbiType
  isPublic : Bool
  isForeign : Bool
  hasForeignContract : Bool
  deriving Repr, DecidableEq, Inhabited

structure CacheEntry where
  unitName : String
  srcDigest : String
  depDigests : List (String × String)
  sig : FnSig
  deriving Repr, DecidableEq, Inhabited

inductive AbiError where
  | privateImport (modName fnName : String)
  | signatureDrift (fnName : String)
  | missingForeignContract (fnName : String)
  | cacheStale (unitName : String)
  | tooManyRegParams (fnName : String)
  deriving Repr, DecidableEq, Inhabited

/-- System V AMD64 passes up to 6 integer/bool arguments in registers
(`rdi, rsi, rdx, rcx, r8, r9`). -/
def checkSysVArgCount (sig : FnSig) : Except AbiError Unit :=
  if sig.params.length ≤ 6 then .ok ()
  else .error (.tooManyRegParams sig.fnName)

/-- Resolve a qualified call from caller to callee, enforcing visibility,
foreign conditional contracts, and exact ABI signature equality (drift rejection). -/
def checkQualifiedCall (expected actual : FnSig) : Except AbiError Unit :=
  if !actual.isPublic then
    .error (.privateImport actual.moduleName actual.fnName)
  else if actual.isForeign && !actual.hasForeignContract then
    .error (.missingForeignContract actual.fnName)
  else if expected.params != actual.params || expected.ret != actual.ret then
    .error (.signatureDrift actual.fnName)
  else
    checkSysVArgCount actual

/-- Check whether a separately compiled cache entry is still valid given the
current source digest and current dependency digests. -/
def checkCacheValid (entry : CacheEntry) (curSrcDigest : String)
    (curDeps : List (String × String)) : Except AbiError Unit :=
  if entry.srcDigest != curSrcDigest || entry.depDigests != curDeps then
    .error (.cacheStale entry.unitName)
  else
    .ok ()

end Abi
