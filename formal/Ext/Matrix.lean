/-
  M13+ / PO-12: Explicit extension matrix model for IEEE-754 rounding/NaN
  canonicalization, SSE2 128-bit lane bounds, Acquire/Release atomic ordering,
  and explicit target-fallback rejection for unsupported/deferred profiles.
-/
namespace Ext

inductive ExtRow where
  | fpF64CanonicalNan
  | simdSse2Lane128
  | atomicAcqRel
  | avx512
  | aarch64Target
  | riscv64Target
  | relaxedWeakMemory
  deriving Repr, DecidableEq, Inhabited

inductive SupportStatus where
  | authorizedContract
  | deferred (missingDecision : String)
  deriving Repr, DecidableEq, Inhabited

def statusOf : ExtRow → SupportStatus
  | .fpF64CanonicalNan => .authorizedContract
  | .simdSse2Lane128 => .authorizedContract
  | .atomicAcqRel => .authorizedContract
  | .avx512 => .deferred "EVEX/mask register model and CPUID dispatch policy unspecified"
  | .aarch64Target => .deferred "ARMv8 memory model and AAPCS64 ABI proof root unspecified"
  | .riscv64Target => .deferred "RV64I/M/A formal ISA model and psABI profile unspecified"
  | .relaxedWeakMemory => .deferred "Weak-memory litmus/out-of-thin-air semantics unspecified"

inductive MemOrder where
  | relaxed | acquire | release | seqCst
  deriving Repr, DecidableEq, Inhabited

/-- Canonical quiet NaN bit pattern (IEEE-754 binary64). -/
def canonicalQNaN64 : Nat := 0x7FF8000000000000

def checkSimdLane (laneCount laneIdx : Nat) : Bool := laneIdx < laneCount

def checkAtomicLoadOrder : MemOrder → Bool
  | .acquire | .seqCst => true
  | _ => false

def checkAtomicStoreOrder : MemOrder → Bool
  | .release | .seqCst => true
  | _ => false

def requireAuthorized (row : ExtRow) : Bool :=
  match statusOf row with
  | .authorizedContract => true
  | .deferred _ => false

end Ext
