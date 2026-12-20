/-
  M15 / A2: Independent stage correspondence certificate (CERT_VERSION 2) and
  sound acceptance checker binding independent host compiler stage records
  (AST -> SIR -> MIR -> Alloc) with target profile and optimisation mode checks.
-/
namespace Compose.Corr

structure FnSigCert where
  name : String
  paramCount : Nat
  paramWidths : List Nat
  retWidth : Nat
  retSigned : Bool
  deriving BEq, DecidableEq, Repr

structure OpCert where
  blockId : Nat
  kind : String      -- "add" | "sub" | "mul" | "cmp" | "branch" | "ret" | "trap" | "mov" | "jmp" | "setcc" | "test"
  width : Nat
  flagCond : String  -- "carry" | "overflow" | "eq" | "ne" | "lt" | "le" | "gt" | "ge" | "none"
  deriving BEq, DecidableEq, Repr

structure AstFnCert where
  sig : FnSigCert
  sourceDigest : String
  ops : List OpCert
  deriving BEq, DecidableEq, Repr

structure SirFnCert where
  sig : FnSigCert
  sourceDigest : String
  ops : List OpCert
  deriving BEq, DecidableEq, Repr

structure MirFnCert where
  sig : FnSigCert
  sourceDigest : String
  ops : List OpCert
  deriving BEq, DecidableEq, Repr

structure AllocFnCert where
  name : String
  sourceDigest : String
  paramCount : Nat
  paramRegs : List String
  spillSlots : Nat
  frameSize : Nat
  allowSpill : Bool
  deriving BEq, DecidableEq, Repr

structure PipelineCert where
  certVersion : Nat := 2
  target : String := "baseline64"
  optMode : String := "none"
  sourceDigest : String
  astFns : List AstFnCert
  sirFns : List SirFnCert
  mirFns : List MirFnCert
  allocFns : List AllocFnCert
  deriving BEq, DecidableEq, Repr

def expectedSysvRegs : List String := ["rdi", "rsi", "rdx", "rcx", "r8", "r9"]

def validOptMode (m : String) : Bool :=
  m == "none" || m == "fold" || m == "copy" || m == "all"

def hasDuplicateNames (names : List String) : Bool :=
  match names with
  | [] => false
  | n :: rest => rest.contains n || hasDuplicateNames rest

def isCoreAstOp (op : OpCert) : Bool :=
  op.kind == "add" || op.kind == "sub" || op.kind == "mul" || op.kind == "cmp"

def insertSorted (x : String) : List String → List String
  | [] => [x]
  | y :: ys => if x ≤ y then x :: y :: ys else y :: insertSorted x ys

def sortStrings : List String → List String
  | [] => []
  | x :: xs => insertSorted x (sortStrings xs)

def coreOpKinds (ops : List OpCert) : List String :=
  sortStrings ((ops.filter isCoreAstOp).map (·.kind))

def checkAstToSirEdge (a : AstFnCert) (s : SirFnCert) : Bool :=
  a.sourceDigest == s.sourceDigest &&
  decide (a.sig = s.sig) &&
  decide (coreOpKinds a.ops = coreOpKinds s.ops)

def isMirLoweringOnly (op : OpCert) : Bool :=
  op.kind == "setcc" || op.kind == "test"

def sirComparableOps (ops : List OpCert) : List OpCert :=
  ops.filter (fun o => !isMirLoweringOnly o)

def checkSirToMirEdge (s : SirFnCert) (m : MirFnCert) : Bool :=
  s.sourceDigest == m.sourceDigest &&
  decide (s.sig = m.sig) &&
  decide (s.ops = sirComparableOps m.ops)

def checkMirParamRegs (paramRegs : List String) : Bool :=
  paramRegs.length <= 6 && paramRegs == expectedSysvRegs.take paramRegs.length

def checkMirToAllocEdge (m : MirFnCert) (al : AllocFnCert) : Bool :=
  m.sourceDigest == al.sourceDigest &&
  m.sig.name == al.name &&
  m.sig.paramCount == al.paramCount &&
  al.paramRegs.length == al.paramCount &&
  checkMirParamRegs al.paramRegs &&
  al.frameSize % 16 == 0 &&
  (al.allowSpill || al.spillSlots == 0)

def checkPipelineCorr (c : PipelineCert) : Bool :=
  let astNames := c.astFns.map (·.sig.name)
  let sirNames := c.sirFns.map (·.sig.name)
  let mirNames := c.mirFns.map (·.sig.name)
  let allocNames := c.allocFns.map (·.name)
  c.certVersion == 2 &&
  c.target == "baseline64" &&
  validOptMode c.optMode &&
  !c.sourceDigest.isEmpty &&
  !c.astFns.isEmpty &&
  !hasDuplicateNames astNames &&
  !hasDuplicateNames sirNames &&
  !hasDuplicateNames mirNames &&
  !hasDuplicateNames allocNames &&
  c.astFns.length == c.sirFns.length &&
  c.sirFns.length == c.mirFns.length &&
  c.mirFns.length == c.allocFns.length &&
  (c.astFns.zip c.sirFns).all (fun (a, s) => a.sourceDigest == c.sourceDigest && checkAstToSirEdge a s) &&
  (c.sirFns.zip c.mirFns).all (fun (s, m) => checkSirToMirEdge s m) &&
  (c.mirFns.zip c.allocFns).all (fun (m, al) => checkMirToAllocEdge m al)

theorem checkAstToSirEdge_implies_eq (a : AstFnCert) (s : SirFnCert) :
    checkAstToSirEdge a s = true →
    a.sourceDigest = s.sourceDigest ∧ a.sig = s.sig ∧ coreOpKinds a.ops = coreOpKinds s.ops := by
  intro h
  unfold checkAstToSirEdge at h
  simp [Bool.and_eq_true, beq_iff_eq] at h
  exact ⟨h.1.1, h.1.2, h.2⟩

theorem checkSirToMirEdge_implies_eq (s : SirFnCert) (m : MirFnCert) :
    checkSirToMirEdge s m = true →
    s.sourceDigest = m.sourceDigest ∧ s.sig = m.sig ∧ s.ops = sirComparableOps m.ops := by
  intro h
  unfold checkSirToMirEdge at h
  simp [Bool.and_eq_true, beq_iff_eq] at h
  exact ⟨h.1.1, h.1.2, h.2⟩

theorem checkMirToAllocEdge_frame_aligned (m : MirFnCert) (al : AllocFnCert) :
    checkMirToAllocEdge m al = true →
    al.frameSize % 16 = 0 ∧ al.paramCount <= 6 := by
  intro h
  unfold checkMirToAllocEdge checkMirParamRegs at h
  simp [Bool.and_eq_true, beq_iff_eq] at h
  exact ⟨h.1.2, by omega⟩

theorem checkPipelineCorr_requires_target_and_version (c : PipelineCert) :
    checkPipelineCorr c = true →
    c.certVersion = 2 ∧ c.target = "baseline64" ∧ validOptMode c.optMode = true := by
  intro h
  unfold checkPipelineCorr at h
  simp [Bool.and_eq_true, beq_iff_eq] at h
  exact ⟨h.1.1.1.1.1.1.1.1.1.1.1.1.1.1,
         h.1.1.1.1.1.1.1.1.1.1.1.1.1.2,
         h.1.1.1.1.1.1.1.1.1.1.1.1.2⟩

/-- Valid positive witness for `checked_add_u8`. -/
def sampleAddSig : FnSigCert :=
  { name := "checked_add_u8", paramCount := 2, paramWidths := [8, 8], retWidth := 8, retSigned := false }

def sampleAddOps : List OpCert :=
  [{ blockId := 0, kind := "add", width := 8, flagCond := "carry" }]

def sampleMulOps : List OpCert :=
  [{ blockId := 0, kind := "mul", width := 8, flagCond := "carry" }]

def validCert : PipelineCert :=
  { certVersion := 2
    target := "baseline64"
    optMode := "none"
    sourceDigest := "digest_add_u8"
    astFns := [{ sig := sampleAddSig, sourceDigest := "digest_add_u8", ops := sampleAddOps }]
    sirFns := [{ sig := sampleAddSig, sourceDigest := "digest_add_u8", ops := sampleAddOps }]
    mirFns := [{ sig := sampleAddSig, sourceDigest := "digest_add_u8", ops := sampleAddOps }]
    allocFns := [{ name := "checked_add_u8", sourceDigest := "digest_add_u8", paramCount := 2
                   paramRegs := ["rdi", "rsi"], spillSlots := 0, frameSize := 0, allowSpill := true }] }

theorem correspondence_valid_witness :
    checkPipelineCorr validCert = true := by
  decide

/-- Negative control 1: Swapping well-formed IR between same-signature programs (`add` vs `mul`) fails. -/
theorem swapped_ir_rejected :
    checkPipelineCorr
      { validCert with
        mirFns := [{ sig := sampleAddSig, sourceDigest := "digest_add_u8", ops := sampleMulOps }] } = false := by
  decide

/-- Negative control 2: Altering a branch/flag condition (`carry` -> `overflow`) fails. -/
theorem altered_branch_cond_rejected :
    checkPipelineCorr
      { validCert with
        mirFns := [{ sig := sampleAddSig, sourceDigest := "digest_add_u8",
                     ops := [{ blockId := 0, kind := "add", width := 8, flagCond := "overflow" }] }] } = false := by
  decide

/-- Negative control 3: Altering a typed operand width (`8` -> `64`) fails. -/
theorem altered_typed_operand_rejected :
    checkPipelineCorr
      { validCert with
        sirFns := [{ sig := sampleAddSig, sourceDigest := "digest_add_u8",
                     ops := [{ blockId := 0, kind := "add", width := 64, flagCond := "carry" }] }] } = false := by
  decide

/-- Negative control 4: Wrong SysV ABI parameter register fails. -/
theorem missing_abi_param_rejected :
    checkPipelineCorr
      { validCert with
        allocFns := [{ name := "checked_add_u8", sourceDigest := "digest_add_u8", paramCount := 2
                       paramRegs := ["rax", "rsi"], spillSlots := 0, frameSize := 0, allowSpill := true }] } = false := by
  decide

/-- Negative control 5: Stale target (`riscv64Target`) in cert fails. -/
theorem stale_target_rejected :
    checkPipelineCorr { validCert with target := "riscv64Target" } = false := by
  decide

/-- Negative control 6: Unsupported cert version (`1`) fails. -/
theorem old_cert_version_rejected :
    checkPipelineCorr { validCert with certVersion := 1 } = false := by
  decide

end Compose.Corr
