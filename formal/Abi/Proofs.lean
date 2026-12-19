/-
  M09 / PO-11: Machine-checked theorems for qualified import visibility,
  ABI signature drift rejection, foreign conditional contracts, and cache invalidation.
-/
import Abi.SysV

namespace Abi

def mathAddSig : FnSig :=
  { moduleName := "math", fnName := "add", params := [.u64, .u64], ret := .u64,
    isPublic := true, isForeign := false, hasForeignContract := false }

def mathAddDriftedSig : FnSig :=
  { mathAddSig with ret := .i64 }

def mathPrivSig : FnSig :=
  { mathAddSig with isPublic := false }

def foreignUnannotatedSig : FnSig :=
  { moduleName := "libc", fnName := "puts", params := [.u64], ret := .i64,
    isPublic := true, isForeign := true, hasForeignContract := false }

def foreignAnnotatedSig : FnSig :=
  { foreignUnannotatedSig with hasForeignContract := true }

def cacheV1 : CacheEntry :=
  { unitName := "app", srcDigest := "aaa", depDigests := [("math", "111")], sig := mathAddSig }

theorem valid_qualified_call_ok :
    checkQualifiedCall mathAddSig mathAddSig = .ok () := rfl

theorem private_import_rejected :
    checkQualifiedCall mathAddSig mathPrivSig = .error (.privateImport "math" "add") := rfl

theorem abi_drift_rejected :
    checkQualifiedCall mathAddSig mathAddDriftedSig = .error (.signatureDrift "add") := rfl

theorem foreign_unannotated_rejected :
    checkQualifiedCall foreignUnannotatedSig foreignUnannotatedSig =
      .error (.missingForeignContract "puts") := rfl

theorem foreign_annotated_ok :
    checkQualifiedCall foreignAnnotatedSig foreignAnnotatedSig = .ok () := rfl

theorem cache_hit_same_digests :
    checkCacheValid cacheV1 "aaa" [("math", "111")] = .ok () := rfl

theorem cache_invalidated_on_dep_change :
    checkCacheValid cacheV1 "aaa" [("math", "222")] = .error (.cacheStale "app") := rfl

theorem cache_invalidated_on_src_change :
    checkCacheValid cacheV1 "bbb" [("math", "111")] = .error (.cacheStale "app") := rfl

end Abi
