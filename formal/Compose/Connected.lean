/-
  M18 / A1 (Jalur A): Non-circular loaded-bytes x86-64 semantic preservation.

  IMPORTANT:
  - The baseline circular M18 theorem (where `obsRefines` appeared inside
    `acceptedChain` and was projected out) is preserved below inside
    `namespace HistoricalM18Counterexample` for audit traceability ONLY.
  - The active `namespace Compose.Connected`:
    1. Contains NO `srcObs`, NO `machObs`, and NO `obsRefines` in
       `ConnectedEvidence`, `checkActualChain`, or `HostAssumptions`.
    2. Defines `execLoadedElf` which extracts the mapped bytes via
       `Link.entryFileOffsetAndEnd`, decodes each instruction DIRECTLY from
       the byte stream via `Encode.decodeOne`, and executes it to produce
       `.normalVal`, `.trapUd2Overflow`, `.trapInt3Legacy`, `.outOfFuel`, or
       `.decodeFault`.
    3. Defines `AdmittedProg` (`.checkedAddU8`, `.branchSkipOverflow`,
       `.boundedLoopSum`), pure `evalSource`, and real `Encode.encodeOne`-based
       `compileProg`.
    4. Proves `checkedAddU8_loaded_bytes_refines_source` universally over ALL
       65,536 `(a, b : Fin 256)` input pairs, plus 4 distinct non-vacuous
       witnesses (normal, overflow trap, branch skipping failing op, bounded
       loop sum 1..10 = 55) with DISTINCT ELF byte artifacts.
  - Scope disclosure (residual TCB): parser-to-AST refinement, GNU `ld`,
    Linux kernel ELF loader, physical x86-64 CPU, and arbitrary programs
    outside `AdmittedProg` remain outside this machine-checked theorem.
-/
import Compose.Correspondence
import Compose.EndToEnd
import Link.Proofs
import Encode.Proofs

/-! ### Historical baseline counterexample (NON-NORMATIVE, superseded by A1) -/
namespace HistoricalM18Counterexample

open Compose.Corr Link Encode

inductive OldOutcome where
  | normalVal (v : Int)
  | trapUd2Overflow
  | trapInt3Legacy
  deriving Repr, DecidableEq

def oldObsRefines (s m : OldOutcome) : Prop :=
  match s, m with
  | .normalVal sv, .normalVal mv => sv = mv
  | .trapUd2Overflow, .trapUd2Overflow => True
  | _, _ => False

structure OldEvidence where
  sourceDigest : String
  cert : PipelineCert
  srcObs : OldOutcome
  machObs : OldOutcome

/-- Baseline circular predicate: embedded `oldObsRefines` as a premise! -/
def oldCircularAcceptedChain (ev : OldEvidence) : Prop :=
  checkPipelineCorr ev.cert = true ∧ oldObsRefines ev.srcObs ev.machObs

/-- Preserved counterexample showing why the baseline theorem was vacuous. -/
theorem baseline_circular_projection (ev : OldEvidence) (h : oldCircularAcceptedChain ev) :
    oldObsRefines ev.srcObs ev.machObs :=
  h.2

end HistoricalM18Counterexample

/-! ### Active A1 (Jalur A) non-circular loaded-bytes semantic preservation -/
namespace Compose.Connected

open Compose.Corr Link Encode Source Semantic Sir Mir Regalloc

/-- Declared supported target profile identifier. Only `baseline64` is authorized. -/
def profileSupported (targetName : String) (eType eMachine : Nat) : Prop :=
  targetName = "baseline64" ∧ eType = 2 ∧ eMachine = 62

/-- Explicit residual assumptions for host execution (Linux ELF loader & x86-64 CPU). -/
structure HostAssumptions where
  elfLoaderFaithful : Bool
  cpuX64Faithful : Bool
  staticNoDynamic : Bool
  deriving BEq, DecidableEq, Repr

def assumptionsHold (a : HostAssumptions) : Prop :=
  a.elfLoaderFaithful = true ∧ a.cpuX64Faithful = true ∧ a.staticNoDynamic = true

/-- Canonical semantic outcome derived from execution (NEVER supplied as metadata). -/
inductive DerivedOutcome where
  | normalVal (v : Int)
  | trapUd2Overflow
  | trapInt3Legacy
  | outOfFuel
  | decodeFault
  deriving Repr, DecidableEq

/-- Minimal x86-64 machine state for executing decoded bytes directly. -/
structure MachineState where
  regs : Fin 16 → Int
  cf : Bool := false
  of : Bool := false
  zf : Bool := false
  sf : Bool := false
  pc : Nat := 0

def setReg (r : Fin 16 → Int) (idx : Fin 16) (v : Int) : Fin 16 → Int :=
  fun i => if i == idx then v else r i

def fin16OfFin4 (i : Fin 4) : Fin 16 := ⟨i.val, by omega⟩

/-- Advance `pc` by `len` plus signed relative displacement `disp` (returns `none` if negative). -/
def jumpTarget (pc len : Nat) (disp : Int) : Option Nat :=
  let t : Int := (pc + len : Int) + disp
  if t ≥ 0 then some t.toNat else none

/-- Execute real x86-64 machine code directly from a byte list via `Encode.decodeOne`. -/
def execTextBytes (text : List UInt8) (st : MachineState) : Nat → DerivedOutcome
  | 0 => .outOfFuel
  | fuel + 1 =>
    let tail := text.drop st.pc
    match decodeOne tail with
    | none => .decodeFault
    | some (ins, rest) =>
      let len := tail.length - rest.length
      let nextPc := st.pc + len
      match ins with
      | .nop =>
        execTextBytes text { st with pc := nextPc } fuel
      | .ret =>
        .normalVal (st.regs ⟨0, by decide⟩)
      | .ud2 =>
        .trapUd2Overflow
      | .int3 =>
        .trapInt3Legacy
      | .add8RR dst src =>
        let di := fin16OfFin4 dst
        let si := fin16OfFin4 src
        let a := (st.regs di) % 256
        let b := (st.regs si) % 256
        let sum := a + b
        let cf := decide (sum ≥ 256)
        let res := sum % 256
        let zf := decide (res == 0)
        let sf := decide (res ≥ 128)
        let of := decide ((a < 128 && b < 128 && res ≥ 128) || (a ≥ 128 && b ≥ 128 && res < 128))
        execTextBytes text
          { st with regs := setReg st.regs di res, cf := cf, of := of, zf := zf, sf := sf, pc := nextPc }
          fuel
      | .add64RR dst src =>
        let sum := st.regs dst + st.regs src
        execTextBytes text
          { st with regs := setReg st.regs dst sum, zf := decide (sum == 0), sf := decide (sum < 0), pc := nextPc }
          fuel
      | .sub64RR dst src =>
        let diff := st.regs dst - st.regs src
        execTextBytes text
          { st with regs := setReg st.regs dst diff, zf := decide (diff == 0), sf := decide (diff < 0), pc := nextPc }
          fuel
      | .cmp64RR lhs rhs =>
        let diff := st.regs lhs - st.regs rhs
        execTextBytes text
          { st with cf := decide (st.regs lhs < st.regs rhs), of := false,
                    zf := decide (diff == 0), sf := decide (diff < 0), pc := nextPc }
          fuel
      | .mov64Imm32 dst imm =>
        execTextBytes text
          { st with regs := setReg st.regs dst imm, pc := nextPc }
          fuel
      | .jmpRel8 disp =>
        match jumpTarget st.pc len disp with
        | some t => execTextBytes text { st with pc := t } fuel
        | none => .decodeFault
      | .jcRel8 disp =>
        if st.cf then
          match jumpTarget st.pc len disp with
          | some t => execTextBytes text { st with pc := t } fuel
          | none => .decodeFault
        else
          execTextBytes text { st with pc := nextPc } fuel
      | .joRel8 disp =>
        if st.of then
          match jumpTarget st.pc len disp with
          | some t => execTextBytes text { st with pc := t } fuel
          | none => .decodeFault
        else
          execTextBytes text { st with pc := nextPc } fuel
      | .jzRel8 disp =>
        if st.zf then
          match jumpTarget st.pc len disp with
          | some t => execTextBytes text { st with pc := t } fuel
          | none => .decodeFault
        else
          execTextBytes text { st with pc := nextPc } fuel
      | .jleRel8 disp =>
        if st.zf || (st.sf != st.of) then
          match jumpTarget st.pc len disp with
          | some t => execTextBytes text { st with pc := t } fuel
          | none => .decodeFault
        else
          execTextBytes text { st with pc := nextPc } fuel
      | _ => .decodeFault

/-- Execute mapped bytes directly out of an ELF64 executable using `Link.entryFileOffsetAndEnd`. -/
def execLoadedElf (elfBytes : List UInt8) (entry : Nat) (phdrs : List Phdr)
    (textLen : Nat) (initRegs : Fin 16 → Int) (fuel : Nat) : DerivedOutcome :=
  match entryFileOffsetAndEnd entry phdrs with
  | .error _ => .decodeFault
  | .ok (off, _) =>
    let loadedText := (elfBytes.drop off).take textLen
    execTextBytes loadedText { regs := initRegs } fuel

/-- Bridge lemma: validated ELF64 executable maps the exact intended `text` bytes at `entry`. -/
theorem sliceEq_of_validateArtifact (elfBytes : List UInt8) (entry : Nat)
    (phdrs : List Phdr) (text : List UInt8)
    (hval : validateArtifact 2 62 elfBytes entry phdrs text = .ok ()) :
    ∃ off segEnd,
      entryFileOffsetAndEnd entry phdrs = .ok (off, segEnd) ∧
      (elfBytes.drop off).take text.length = text := by
  unfold validateArtifact at hval
  simp only [bne_self_eq_false, Bool.false_or, ite_false] at hval
  cases hph : validatePhdrs elfBytes.length phdrs with
  | error e => simp [hph] at hval
  | ok _ =>
    simp [hph] at hval
    cases hent : entryFileOffsetAndEnd entry phdrs with
    | error e => simp [hent] at hval
    | ok pair =>
      rcases pair with ⟨off, segEnd⟩
      simp [hent] at hval
      split at hval
      · cases hval
      · split at hval
        · next heq =>
          exact ⟨off, segEnd, rfl, by simpa [sliceEq, beq_iff_eq] using heq⟩
        · cases hval

/-- Admitted Jalur A program subset (arithmetic + branch skipping trap + bounded loop). -/
inductive AdmittedProg where
  | checkedAddU8
  | branchSkipOverflow (safeVal : Int)
  | boundedLoopSum
  deriving Repr, DecidableEq

/-- Pure source-level semantics for `AdmittedProg`. -/
def evalSource (p : AdmittedProg) (inputs : List Int) : DerivedOutcome :=
  match p, inputs with
  | .checkedAddU8, [a, b] =>
    match Semantic.evalCheckedBin .u8 .add a b with
    | .ok (.intVal _ v) => .normalVal v
    | .ok _ => .trapUd2Overflow
    | .error _ => .trapUd2Overflow
  | .branchSkipOverflow safeVal, [cond] =>
    if cond == 0 then .trapUd2Overflow else .normalVal safeVal
  | .boundedLoopSum, [n] =>
    if n < 1 then .normalVal 0
    else
      let k := n.toNat
      .normalVal (((k * (k + 1)) / 2 : Nat) : Int)
  | _, _ => .decodeFault

/-- Encode a list of `X64Instr`s into flat machine bytes using `Encode.encodeOne`. -/
def encodeSeqList : List X64Instr → List UInt8
  | [] => []
  | ins :: rest =>
    match encodeOne ins with
    | .ok bs => bs ++ encodeSeqList rest
    | .error _ => []

/-- Real byte-level code generator for `AdmittedProg`. -/
def compileProg : AdmittedProg → List UInt8
  | .checkedAddU8 =>
    encodeSeqList [
      .add8RR ⟨0, by decide⟩ ⟨1, by decide⟩,
      .jcRel8 1,
      .ret,
      .ud2
    ]
  | .branchSkipOverflow safeVal =>
    encodeSeqList [
      .mov64Imm32 ⟨8, by decide⟩ 0,
      .cmp64RR ⟨7, by decide⟩ ⟨8, by decide⟩,
      .jzRel8 8,
      .mov64Imm32 ⟨0, by decide⟩ safeVal,
      .ret,
      .mov64Imm32 ⟨0, by decide⟩ 255,
      .mov64Imm32 ⟨1, by decide⟩ 1,
      .add8RR ⟨0, by decide⟩ ⟨1, by decide⟩,
      .jcRel8 1,
      .ret,
      .ud2
    ]
  | .boundedLoopSum =>
    encodeSeqList [
      .mov64Imm32 ⟨0, by decide⟩ 0,
      .mov64Imm32 ⟨1, by decide⟩ 1,
      .mov64Imm32 ⟨8, by decide⟩ 1,
      .cmp64RR ⟨1, by decide⟩ ⟨7, by decide⟩,
      .jleRel8 1,
      .ret,
      .add64RR ⟨0, by decide⟩ ⟨1, by decide⟩,
      .add64RR ⟨1, by decide⟩ ⟨8, by decide⟩,
      .jmpRel8 (-14)
    ]

/-- Build initial CPU register state from runtime integer inputs. -/
def initRegsFor (p : AdmittedProg) (inputs : List Int) : Fin 16 → Int :=
  match p, inputs with
  | .checkedAddU8, [a, b] =>
    fun i => if i.val == 0 then a else if i.val == 1 then b else 0
  | .branchSkipOverflow _, [cond] =>
    fun i => if i.val == 7 then cond else 0
  | .boundedLoopSum, [n] =>
    fun i => if i.val == 7 then n else 0
  | _, _ => fun _ => 0

/-- Non-circular evidence bundle: contains NO `srcObs`, NO `machObs`, and NO
`obsRefines` fields! -/
structure ConnectedEvidence where
  targetName : String
  eType : Nat
  eMachine : Nat
  sourceDigest : String
  cert : PipelineCert
  textBytes : List UInt8
  elfBytes : List UInt8
  entryAddr : Nat
  phdrs : List Phdr

/-- Canonical expected AST summary binding each `AdmittedProg` directly to its
`CERT_VERSION 3` certificate (prevents cross-pairing valid cert Q with artifact P). -/
def expectedAstSummary : AdmittedProg → List (String × List (String × String))
  | .checkedAddU8 => [("checked_add_u8", [("add", "u8(p0,p1)")])]
  | .branchSkipOverflow _ => [("branch_skip_overflow", [("add", "u8(p0,p1)")])]
  | .boundedLoopSum => [("bounded_loop_sum", [("add", "i64(acc,i)")])]

def branchSkipCert : PipelineCert :=
  let sig : FnSigCert :=
    { name := "branch_skip_overflow", paramCount := 3, paramWidths := [8, 8, 8], retWidth := 8, retSigned := false }
  let ops : List OpCert :=
    [{ blockId := 0, kind := "add", width := 8, flagCond := "carry", operandTag := "u8(p0,p1)" }]
  { certVersion := 3, target := "baseline64", optMode := "none", sourceDigest := "digest_branch_skip"
    astFns := [{ sig := sig, sourceDigest := "digest_branch_skip", ops := ops }]
    sirFns := [{ sig := sig, sourceDigest := "digest_branch_skip", ops := ops }]
    mirFns := [{ sig := sig, sourceDigest := "digest_branch_skip", ops := ops }]
    allocFns := [{ name := "branch_skip_overflow", sourceDigest := "digest_branch_skip", paramCount := 3
                   paramRegs := ["rdi", "rsi", "rdx"], spillSlots := 0, frameSize := 0, allowSpill := true }] }

def loopSumCert : PipelineCert :=
  let sig : FnSigCert :=
    { name := "bounded_loop_sum", paramCount := 1, paramWidths := [64], retWidth := 64, retSigned := true }
  let ops : List OpCert :=
    [{ blockId := 0, kind := "add", width := 64, flagCond := "none", operandTag := "i64(acc,i)" }]
  { certVersion := 3, target := "baseline64", optMode := "none", sourceDigest := "digest_loop_sum"
    astFns := [{ sig := sig, sourceDigest := "digest_loop_sum", ops := ops }]
    sirFns := [{ sig := sig, sourceDigest := "digest_loop_sum", ops := ops }]
    mirFns := [{ sig := sig, sourceDigest := "digest_loop_sum", ops := ops }]
    allocFns := [{ name := "bounded_loop_sum", sourceDigest := "digest_loop_sum", paramCount := 1
                   paramRegs := ["rdi"], spillSlots := 0, frameSize := 0, allowSpill := true }] }

/-- Non-circular acceptance predicate binding program `p` DIRECTLY to `ev.cert`,
stage correspondence (`CERT_VERSION 3`), emitted bytes, ELF64 validation, and
distinct `ud2` vs `int3` trap encoding. -/
def checkActualChain (p : AdmittedProg) (ev : ConnectedEvidence) : Prop :=
  ev.cert.sourceDigest = ev.sourceDigest ∧
  ev.cert.astFns.map (fun a => (a.sig.name, orderedCoreOps a.ops)) = expectedAstSummary p ∧
  checkPipelineCorr ev.cert = true ∧
  ev.textBytes = compileProg p ∧
  validateArtifact ev.eType ev.eMachine ev.elfBytes ev.entryAddr ev.phdrs ev.textBytes = .ok () ∧
  (encodeOne .ud2 ≠ encodeOne .int3)

/-- Helper: `checkedAddU8` byte sequence is exactly `[0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B]`. -/
theorem compile_checkedAddU8_bytes :
    compileProg .checkedAddU8 = [0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B] := rfl

/-- One-step reduction helper so concrete witness proofs never unfold unused fuel branches. -/
private theorem execTextBytes_step (text : List UInt8) (st : MachineState) (fuel : Nat) :
    execTextBytes text st (fuel + 1) =
      let tail := text.drop st.pc
      match decodeOne tail with
      | none => .decodeFault
      | some (ins, rest) =>
        let len := tail.length - rest.length
        let nextPc := st.pc + len
        match ins with
        | .nop => execTextBytes text { st with pc := nextPc } fuel
        | .ret => .normalVal (st.regs ⟨0, by decide⟩)
        | .ud2 => .trapUd2Overflow
        | .int3 => .trapInt3Legacy
        | .add8RR dst src =>
          let di := fin16OfFin4 dst
          let si := fin16OfFin4 src
          let a := (st.regs di) % 256
          let b := (st.regs si) % 256
          let sum := a + b
          let cf := decide (sum ≥ 256)
          let res := sum % 256
          let zf := decide (res == 0)
          let sf := decide (res ≥ 128)
          let of := decide ((a < 128 && b < 128 && res ≥ 128) || (a ≥ 128 && b ≥ 128 && res < 128))
          execTextBytes text
            { st with regs := setReg st.regs di res, cf := cf, of := of, zf := zf, sf := sf, pc := nextPc }
            fuel
        | .add64RR dst src =>
          let sum := st.regs dst + st.regs src
          execTextBytes text
            { st with regs := setReg st.regs dst sum, zf := decide (sum == 0), sf := decide (sum < 0), pc := nextPc }
            fuel
        | .sub64RR dst src =>
          let diff := st.regs dst - st.regs src
          execTextBytes text
            { st with regs := setReg st.regs dst diff, zf := decide (diff == 0), sf := decide (diff < 0), pc := nextPc }
            fuel
        | .cmp64RR lhs rhs =>
          let diff := st.regs lhs - st.regs rhs
          execTextBytes text
            { st with cf := decide (st.regs lhs < st.regs rhs), of := false,
                      zf := decide (diff == 0), sf := decide (diff < 0), pc := nextPc }
            fuel
        | .mov64Imm32 dst imm =>
          execTextBytes text
            { st with regs := setReg st.regs dst imm, pc := nextPc }
            fuel
        | .jmpRel8 disp =>
          match jumpTarget st.pc len disp with
          | some t => execTextBytes text { st with pc := t } fuel
          | none => .decodeFault
        | .jcRel8 disp =>
          if st.cf then
            match jumpTarget st.pc len disp with
            | some t => execTextBytes text { st with pc := t } fuel
            | none => .decodeFault
          else
            execTextBytes text { st with pc := nextPc } fuel
        | .joRel8 disp =>
          if st.of then
            match jumpTarget st.pc len disp with
            | some t => execTextBytes text { st with pc := t } fuel
            | none => .decodeFault
          else
            execTextBytes text { st with pc := nextPc } fuel
        | .jzRel8 disp =>
          if st.zf then
            match jumpTarget st.pc len disp with
            | some t => execTextBytes text { st with pc := t } fuel
            | none => .decodeFault
          else
            execTextBytes text { st with pc := nextPc } fuel
        | .jleRel8 disp =>
          if st.zf || (st.sf != st.of) then
            match jumpTarget st.pc len disp with
            | some t => execTextBytes text { st with pc := t } fuel
            | none => .decodeFault
          else
            execTextBytes text { st with pc := nextPc } fuel
        | _ => .decodeFault := rfl

/-- Step lemma that matches a decoded instruction at `st.pc` without unfolding `decodeOne`. -/
private theorem execTextBytes_decode_eq (text : List UInt8) (st : MachineState) (fuel : Nat)
    (ins : X64Instr) (rest : List UInt8)
    (hdec : decodeOne (text.drop st.pc) = some (ins, rest)) :
    execTextBytes text st (fuel + 1) =
      let len := (text.drop st.pc).length - rest.length
      let nextPc := st.pc + len
      match ins with
      | .nop => execTextBytes text { st with pc := nextPc } fuel
      | .ret => .normalVal (st.regs ⟨0, by decide⟩)
      | .ud2 => .trapUd2Overflow
      | .int3 => .trapInt3Legacy
      | .add8RR dst src =>
        let di := fin16OfFin4 dst
        let si := fin16OfFin4 src
        let a := (st.regs di) % 256
        let b := (st.regs si) % 256
        let sum := a + b
        let cf := decide (sum ≥ 256)
        let res := sum % 256
        let zf := decide (res == 0)
        let sf := decide (res ≥ 128)
        let of := decide ((a < 128 && b < 128 && res ≥ 128) || (a ≥ 128 && b ≥ 128 && res < 128))
        execTextBytes text
          { st with regs := setReg st.regs di res, cf := cf, of := of, zf := zf, sf := sf, pc := nextPc }
          fuel
      | .add64RR dst src =>
        let sum := st.regs dst + st.regs src
        execTextBytes text
          { st with regs := setReg st.regs dst sum, zf := decide (sum == 0), sf := decide (sum < 0), pc := nextPc }
          fuel
      | .sub64RR dst src =>
        let diff := st.regs dst - st.regs src
        execTextBytes text
          { st with regs := setReg st.regs dst diff, zf := decide (diff == 0), sf := decide (diff < 0), pc := nextPc }
          fuel
      | .cmp64RR lhs rhs =>
        let diff := st.regs lhs - st.regs rhs
        execTextBytes text
          { st with cf := decide (st.regs lhs < st.regs rhs), of := false,
                    zf := decide (diff == 0), sf := decide (diff < 0), pc := nextPc }
          fuel
      | .mov64Imm32 dst imm =>
        execTextBytes text
          { st with regs := setReg st.regs dst imm, pc := nextPc }
          fuel
      | .jmpRel8 disp =>
        match jumpTarget st.pc len disp with
        | some t => execTextBytes text { st with pc := t } fuel
        | none => .decodeFault
      | .jcRel8 disp =>
        if st.cf then
          match jumpTarget st.pc len disp with
          | some t => execTextBytes text { st with pc := t } fuel
          | none => .decodeFault
        else
          execTextBytes text { st with pc := nextPc } fuel
      | .joRel8 disp =>
        if st.of then
          match jumpTarget st.pc len disp with
          | some t => execTextBytes text { st with pc := t } fuel
          | none => .decodeFault
        else
          execTextBytes text { st with pc := nextPc } fuel
      | .jzRel8 disp =>
        if st.zf then
          match jumpTarget st.pc len disp with
          | some t => execTextBytes text { st with pc := t } fuel
          | none => .decodeFault
        else
          execTextBytes text { st with pc := nextPc } fuel
      | .jleRel8 disp =>
        if st.zf || (st.sf != st.of) then
          match jumpTarget st.pc len disp with
          | some t => execTextBytes text { st with pc := t } fuel
          | none => .decodeFault
        else
          execTextBytes text { st with pc := nextPc } fuel
      | _ => .decodeFault := by
  rw [execTextBytes_step]
  dsimp only
  split
  · next h => rw [hdec] at h; cases h
  · next i r h => rw [hdec] at h; cases h; cases ins <;> rfl

/-- Universal machine-level refinement for `checkedAddU8` over ALL 65,536 `(u8, u8)` pairs:
executing the REAL decoded x86-64 bytes directly from the byte stream matches
`evalSource .checkedAddU8 [a.val, b.val]` for every input pair! -/
theorem checkedAddU8_exec_refines_source (a b : Fin 256) :
    execTextBytes (compileProg .checkedAddU8)
      { regs := initRegsFor .checkedAddU8 [a.val, b.val] } 10 =
    evalSource .checkedAddU8 [a.val, b.val] := by
  have ha : a.val < 256 := a.isLt
  have hb : b.val < 256 := b.isLt
  have hmodA : (a.val : Int) % 256 = (a.val : Int) := by omega
  have hmodB : (b.val : Int) % 256 = (b.val : Int) := by omega
  rw [compile_checkedAddU8_bytes]
  -- Step 1: decode and execute `00 C8` (`add8RR al, cl`) at pc=0
  have hdec0 : decodeOne (([0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B] : List UInt8).drop 0) =
      some (.add8RR ⟨0, by decide⟩ ⟨1, by decide⟩, ([0x72, 0x01, 0xC3, 0x0F, 0x0B] : List UInt8)) := by
    simp [decodeOne]
  have hstep1 := execTextBytes_decode_eq
    [0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B]
    { regs := initRegsFor .checkedAddU8 [a.val, b.val] } 9
    (.add8RR ⟨0, by decide⟩ ⟨1, by decide⟩) [0x72, 0x01, 0xC3, 0x0F, 0x0B] hdec0
  rw [show (10 : Nat) = 9 + 1 from rfl, hstep1]
  dsimp only [List.drop_zero, initRegsFor, fin16OfFin4, List.length_cons, List.length_nil]
  -- Step 2: decode `72 01` (`jcRel8 1`) at pc=2 and branch on CF = (a + b >= 256)
  have hdec2 : decodeOne ([0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B].drop 2) =
      some (.jcRel8 1, [0xC3, 0x0F, 0x0B]) := by
    simp [decodeOne, decodeInt8]
  rw [show (9 : Nat) = 8 + 1 from rfl,
      execTextBytes_decode_eq _ _ 8 (.jcRel8 1) [0xC3, 0x0F, 0x0B] hdec2]
  dsimp only [List.drop, List.length_cons, List.length_nil]
  by_cases hlt : a.val + b.val < 256
  · have hcf : decide (((a.val : Int) % 256 + (b.val : Int) % 256) ≥ 256) = false := by
      simp [hmodA, hmodB]; omega
    have hsumMod : ((a.val : Int) % 256 + (b.val : Int) % 256) % 256 = (a.val : Int) + (b.val : Int) := by
      simp [hmodA, hmodB]; omega
    have hsrc : evalSource .checkedAddU8 [a.val, b.val] = .normalVal ((a.val : Int) + (b.val : Int)) := by
      dsimp only [evalSource]
      rw [Semantic.checkedAdd_u8_contract a b]
      simp [hlt]
    rw [hsrc]
    have hdec4 : decodeOne ([0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B].drop 4) =
        some (.ret, [0x0F, 0x0B]) := by simp [decodeOne]
    have h10 : ((⟨1, by decide⟩ : Fin 16) == (⟨0, by decide⟩ : Fin 16)) = false := rfl
    have h00 : ((⟨0, by decide⟩ : Fin 16) == (⟨0, by decide⟩ : Fin 16)) = true := rfl
    have h10n : ((1 : Nat) == 0) = false := rfl
    have h00n : ((0 : Nat) == 0) = true := rfl
    have h11n : ((1 : Nat) == 1) = true := rfl
    have hcf' : ¬((a.val : Int) + (b.val : Int) ≥ 256) := by omega
    have hpc2 : (1 + 1 + 1 + 1 + 1 + 1 + 1 - (1 + 1 + 1 + 1 + 1) : Nat) = 2 := rfl
    have hlen2 : ((List.drop 2 ([0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B] : List UInt8)).length -
                  (1 + 1 + 1) : Nat) = 2 := rfl
    simp only [h10, h00, h10n, h00n, h11n, hmodA, hmodB, hlt, hcf', hcf, decide_false,
               Bool.false_eq_true, ite_false, beq_self_eq_true, ite_true, Nat.zero_add,
               hpc2, hlen2]
    rw [show (8 : Nat) = 7 + 1 from rfl,
        execTextBytes_decode_eq _ _ 7 .ret [0x0F, 0x0B] hdec4]
    simp [setReg]; omega
  · have hcf : decide (((a.val : Int) + (b.val : Int)) ≥ 256) = true := by
      simp; omega
    have hsrc : evalSource .checkedAddU8 [a.val, b.val] = .trapUd2Overflow := by
      dsimp only [evalSource]
      rw [Semantic.checkedAdd_u8_contract a b]
      simp [hlt]
    rw [hsrc]
    have hdec5 : decodeOne ([0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B].drop 5) =
        some (.ud2, []) := by simp [decodeOne]
    have h10 : ((⟨1, by decide⟩ : Fin 16) == (⟨0, by decide⟩ : Fin 16)) = false := rfl
    have h00 : ((⟨0, by decide⟩ : Fin 16) == (⟨0, by decide⟩ : Fin 16)) = true := rfl
    have h10n : ((1 : Nat) == 0) = false := rfl
    have h00n : ((0 : Nat) == 0) = true := rfl
    have h11n : ((1 : Nat) == 1) = true := rfl
    have hpc2 : (1 + 1 + 1 + 1 + 1 + 1 + 1 - (1 + 1 + 1 + 1 + 1) : Nat) = 2 := rfl
    have hlen2 : ((List.drop 2 ([0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B] : List UInt8)).length -
                  (1 + 1 + 1) : Nat) = 2 := rfl
    have hj5 : jumpTarget 2 2 1 = some 5 := rfl
    simp only [setReg, h10, h00, h10n, h00n, h11n, hmodA, hmodB, hlt, hcf, decide_true,
               Bool.false_eq_true, ite_true, ite_false, beq_self_eq_true, Nat.zero_add,
               hpc2, hlen2, hj5]
    rw [show (8 : Nat) = 7 + 1 from rfl,
        execTextBytes_decode_eq _ _ 7 .ud2 [] hdec5]

/-- Full end-to-end non-circular preservation theorem (A1, Jalur A):
Given `profileSupported`, `assumptionsHold`, and `checkActualChain .checkedAddU8 ev`,
executing the ACTUAL bytes loaded from `ev.elfBytes` at `ev.entryAddr` via
`Link.entryFileOffsetAndEnd` + `Encode.decodeOne` produces the exact same outcome
as `evalSource .checkedAddU8 [a, b]` across ALL 65,536 `(u8, u8)` input pairs! -/
theorem connected_semantic_preservation_checkedAddU8
    (a : HostAssumptions) (ev : ConnectedEvidence)
    (hprof : profileSupported ev.targetName ev.eType ev.eMachine)
    (_hassump : assumptionsHold a)
    (hchain : checkActualChain .checkedAddU8 ev) :
    ev.targetName = "baseline64" ∧
    checkPipelineCorr ev.cert = true ∧
    (encodeOne .ud2 ≠ encodeOne .int3) ∧
    (∀ x y : Fin 256,
      execLoadedElf ev.elfBytes ev.entryAddr ev.phdrs (compileProg .checkedAddU8).length
        (initRegsFor .checkedAddU8 [x.val, y.val]) 10 =
      evalSource .checkedAddU8 [x.val, y.val]) := by
  rcases hprof with ⟨ht, he, hm⟩
  rcases hchain with ⟨_, _, hcorr, htxt, hval, hud2⟩
  rw [he, hm, htxt] at hval
  rcases sliceEq_of_validateArtifact ev.elfBytes ev.entryAddr ev.phdrs (compileProg .checkedAddU8) hval
    with ⟨off, segEnd, hent, hslice⟩
  refine ⟨ht, hcorr, hud2, ?_⟩
  intro x y
  unfold execLoadedElf
  rw [hent]
  dsimp only
  rw [hslice]
  exact checkedAddU8_exec_refines_source x y

/-- Helper to construct a distinct, valid single-segment static ELF64 mock artifact for `text`. -/
def mkValidPhdr (text : List UInt8) : Phdr :=
  { pType := PT_LOAD, pFlags := 5, pOffset := 0, pVaddr := 0x401000,
    pFilesz := text.length, pMemsz := text.length, pAlign := 4096 }

def mkEvidence (digest : String) (cert : PipelineCert) (p : AdmittedProg) : ConnectedEvidence :=
  let t := compileProg p
  { targetName := "baseline64"
    eType := 2
    eMachine := 62
    sourceDigest := digest
    cert := cert
    textBytes := t
    elfBytes := t
    entryAddr := 0x401000
    phdrs := [mkValidPhdr t] }

/-! ### 4 Distinct Non-Vacuous Positive Witnesses (Each With Its Own Compiled Byte Artifact) -/

def addU8Evidence : ConnectedEvidence := mkEvidence "digest_add_u8" validCert .checkedAddU8

theorem addU8_chain_accepted : checkActualChain .checkedAddU8 addU8Evidence := by
  have hval : validateArtifact addU8Evidence.eType addU8Evidence.eMachine
      addU8Evidence.elfBytes addU8Evidence.entryAddr addU8Evidence.phdrs
      addU8Evidence.textBytes = .ok () := by
    simp [addU8Evidence, mkEvidence, compile_checkedAddU8_bytes, mkValidPhdr,
          validateArtifact, validatePhdrs, Phdr.isForbiddenSeg, Phdr.isLoad, Phdr.isWX,
          Phdr.isWrite, Phdr.isExec, isPowerOfTwo, checkPageOverlap,
          entryFileOffsetAndEnd, sliceEq, PT_LOAD, PT_DYNAMIC, PT_INTERP, PT_TLS, PF_X, PF_W,
          PAGE_SIZE]
  exact ⟨rfl, rfl, correspondence_valid_witness, rfl, hval, Encode.ud2_ne_int3_bytes⟩

/-- Witness 1: Normal run `checkedAddU8(120, 5)` executed from loaded ELF bytes = `.normalVal 125`. -/
theorem witness_normal_120_5 :
    execLoadedElf addU8Evidence.elfBytes addU8Evidence.entryAddr addU8Evidence.phdrs
      addU8Evidence.textBytes.length (initRegsFor .checkedAddU8 [120, 5]) 10 =
    evalSource .checkedAddU8 [120, 5] ∧
    evalSource .checkedAddU8 [120, 5] = .normalVal 125 := by
  have h := (connected_semantic_preservation_checkedAddU8
    { elfLoaderFaithful := true, cpuX64Faithful := true, staticNoDynamic := true }
    addU8Evidence ⟨rfl, rfl, rfl⟩ ⟨rfl, rfl, rfl⟩ addU8_chain_accepted).2.2.2
    ⟨120, by decide⟩ ⟨5, by decide⟩
  exact ⟨h, by decide⟩

/-- Witness 2: Overflow trap `checkedAddU8(255, 1)` executed from loaded ELF bytes = `.trapUd2Overflow`. -/
theorem witness_trap_255_1 :
    execLoadedElf addU8Evidence.elfBytes addU8Evidence.entryAddr addU8Evidence.phdrs
      addU8Evidence.textBytes.length (initRegsFor .checkedAddU8 [255, 1]) 10 =
    evalSource .checkedAddU8 [255, 1] ∧
    evalSource .checkedAddU8 [255, 1] = .trapUd2Overflow := by
  have h := (connected_semantic_preservation_checkedAddU8
    { elfLoaderFaithful := true, cpuX64Faithful := true, staticNoDynamic := true }
    addU8Evidence ⟨rfl, rfl, rfl⟩ ⟨rfl, rfl, rfl⟩ addU8_chain_accepted).2.2.2
    ⟨255, by decide⟩ ⟨1, by decide⟩
  exact ⟨h, by decide⟩

/-- Witness 3: Branch skipping a failing `255 + 1` operation (distinct 41-byte artifact!).
When `cond = 1`, skips trap and returns `.normalVal 42`. When `cond = 0`, executes trap (`ud2`). -/
def branchSkipEvidence : ConnectedEvidence :=
  let t := compileProg (.branchSkipOverflow 42)
  { targetName := "baseline64", eType := 2, eMachine := 62,
    sourceDigest := "digest_branch_skip", cert := branchSkipCert,
    textBytes := t, elfBytes := t, entryAddr := 0x401000, phdrs := [mkValidPhdr t] }

theorem branchSkip_bytes :
    compileProg (.branchSkipOverflow 42) =
      [0x49, 0xC7, 0xC0, 0x00, 0x00, 0x00, 0x00,
       0x4C, 0x39, 0xC7,
       0x74, 0x08,
       0x48, 0xC7, 0xC0, 0x2A, 0x00, 0x00, 0x00,
       0xC3,
       0x48, 0xC7, 0xC0, 0xFF, 0x00, 0x00, 0x00,
       0x48, 0xC7, 0xC1, 0x01, 0x00, 0x00, 0x00,
       0x00, 0xC8,
       0x72, 0x01,
       0xC3,
       0x0F, 0x0B] := rfl

theorem branchSkip_eval_safe :
    execTextBytes (compileProg (.branchSkipOverflow 42))
      { regs := initRegsFor (.branchSkipOverflow 42) [1] } 20 = .normalVal 42 := by
  rw [branchSkip_bytes]
  let r0 : List UInt8 := [0x4C, 0x39, 0xC7, 0x74, 0x08, 0x48, 0xC7, 0xC0, 0x2A, 0x00, 0x00, 0x00, 0xC3,
             0x48, 0xC7, 0xC0, 0xFF, 0x00, 0x00, 0x00, 0x48, 0xC7, 0xC1, 0x01, 0x00, 0x00, 0x00,
             0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B]
  let r1 : List UInt8 := [0x74, 0x08, 0x48, 0xC7, 0xC0, 0x2A, 0x00, 0x00, 0x00, 0xC3,
             0x48, 0xC7, 0xC0, 0xFF, 0x00, 0x00, 0x00, 0x48, 0xC7, 0xC1, 0x01, 0x00, 0x00, 0x00,
             0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B]
  let r2 : List UInt8 := [0x48, 0xC7, 0xC0, 0x2A, 0x00, 0x00, 0x00, 0xC3,
             0x48, 0xC7, 0xC0, 0xFF, 0x00, 0x00, 0x00, 0x48, 0xC7, 0xC1, 0x01, 0x00, 0x00, 0x00,
             0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B]
  let r3 : List UInt8 := [0xC3, 0x48, 0xC7, 0xC0, 0xFF, 0x00, 0x00, 0x00, 0x48, 0xC7, 0xC1, 0x01, 0x00, 0x00, 0x00,
             0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B]
  let r4 : List UInt8 := [0x48, 0xC7, 0xC0, 0xFF, 0x00, 0x00, 0x00, 0x48, 0xC7, 0xC1, 0x01, 0x00, 0x00, 0x00,
             0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B]
  rw [execTextBytes_decode_eq _ _ 19 (.mov64Imm32 ⟨8, by decide⟩ 0) r0 (by simp [decodeOne, decodeInt32LE, r0])]
  dsimp only [List.drop, List.length_cons, List.length_nil, r0]
  rw [execTextBytes_decode_eq _ _ 18 (.cmp64RR ⟨7, by decide⟩ ⟨8, by decide⟩) r1 (by simp [decodeOne, r1])]
  dsimp only [List.drop, List.length_cons, List.length_nil, r1]
  rw [execTextBytes_decode_eq _ _ 17 (.jzRel8 8) r2 (by simp [decodeOne, decodeInt8, r2])]
  dsimp only [setReg, initRegsFor, List.drop, List.length_cons, List.length_nil, r2]
  rw [execTextBytes_decode_eq _ _ 16 (.mov64Imm32 ⟨0, by decide⟩ 42) r3 (by simp [decodeOne, decodeInt32LE, r3])]
  dsimp only [List.drop, List.length_cons, List.length_nil, r3]
  rw [execTextBytes_decode_eq _ _ 15 .ret r4 (by simp [decodeOne, r4])]
  rfl

theorem branchSkip_eval_trap :
    execTextBytes (compileProg (.branchSkipOverflow 42))
      { regs := initRegsFor (.branchSkipOverflow 42) [0] } 20 = .trapUd2Overflow := by
  rw [branchSkip_bytes]
  let r0 : List UInt8 := [0x4C, 0x39, 0xC7, 0x74, 0x08, 0x48, 0xC7, 0xC0, 0x2A, 0x00, 0x00, 0x00, 0xC3,
             0x48, 0xC7, 0xC0, 0xFF, 0x00, 0x00, 0x00, 0x48, 0xC7, 0xC1, 0x01, 0x00, 0x00, 0x00,
             0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B]
  let r1 : List UInt8 := [0x74, 0x08, 0x48, 0xC7, 0xC0, 0x2A, 0x00, 0x00, 0x00, 0xC3,
             0x48, 0xC7, 0xC0, 0xFF, 0x00, 0x00, 0x00, 0x48, 0xC7, 0xC1, 0x01, 0x00, 0x00, 0x00,
             0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B]
  let r2 : List UInt8 := [0x48, 0xC7, 0xC0, 0x2A, 0x00, 0x00, 0x00, 0xC3,
             0x48, 0xC7, 0xC0, 0xFF, 0x00, 0x00, 0x00, 0x48, 0xC7, 0xC1, 0x01, 0x00, 0x00, 0x00,
             0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B]
  let t0 : List UInt8 := [0x48, 0xC7, 0xC1, 0x01, 0x00, 0x00, 0x00, 0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B]
  let t1 : List UInt8 := [0x00, 0xC8, 0x72, 0x01, 0xC3, 0x0F, 0x0B]
  let t2 : List UInt8 := [0x72, 0x01, 0xC3, 0x0F, 0x0B]
  let t3 : List UInt8 := [0xC3, 0x0F, 0x0B]
  rw [execTextBytes_decode_eq _ _ 19 (.mov64Imm32 ⟨8, by decide⟩ 0) r0 (by simp [decodeOne, decodeInt32LE, r0])]
  dsimp only [List.drop, List.length_cons, List.length_nil, r0]
  rw [execTextBytes_decode_eq _ _ 18 (.cmp64RR ⟨7, by decide⟩ ⟨8, by decide⟩) r1 (by simp [decodeOne, r1])]
  dsimp only [List.drop, List.length_cons, List.length_nil, r1]
  rw [execTextBytes_decode_eq _ _ 17 (.jzRel8 8) r2 (by simp [decodeOne, decodeInt8, r2])]
  have h78 : ((⟨7, by decide⟩ : Fin 16) == (⟨8, by decide⟩ : Fin 16)) = false := rfl
  have h88 : ((⟨8, by decide⟩ : Fin 16) == (⟨8, by decide⟩ : Fin 16)) = true := rfl
  have hj20 : jumpTarget 10 2 8 = some 20 := rfl
  simp only [setReg, initRegsFor, List.drop, List.length_cons, List.length_nil, r2,
             h78, h88, beq_self_eq_true, Bool.false_eq_true, ite_true, ite_false, Nat.zero_add, hj20]
  rw [show decide ((((0 : Int) - 0 == 0) = true)) = true from rfl]
  simp only [ite_true]
  rw [execTextBytes_decode_eq _ _ 16 (.mov64Imm32 ⟨0, by decide⟩ 255) t0 (by simp [decodeOne, decodeInt32LE, t0])]
  dsimp only [List.drop, List.length_cons, List.length_nil, t0]
  rw [execTextBytes_decode_eq _ _ 15 (.mov64Imm32 ⟨1, by decide⟩ 1) t1 (by simp [decodeOne, decodeInt32LE, t1])]
  dsimp only [List.drop, List.length_cons, List.length_nil, t1]
  rw [execTextBytes_decode_eq _ _ 14 (.add8RR ⟨0, by decide⟩ ⟨1, by decide⟩) t2 (by simp [decodeOne, t2])]
  dsimp only [setReg, fin16OfFin4, List.drop, List.length_cons, List.length_nil, t2]
  rw [execTextBytes_decode_eq _ _ 13 (.jcRel8 1) t3 (by simp [decodeOne, decodeInt8, t3])]
  have h10 : ((⟨1, by decide⟩ : Fin 16) == (⟨0, by decide⟩ : Fin 16)) = false := rfl
  have h01 : ((⟨0, by decide⟩ : Fin 16) == (⟨1, by decide⟩ : Fin 16)) = false := rfl
  have h00 : ((⟨0, by decide⟩ : Fin 16) == (⟨0, by decide⟩ : Fin 16)) = true := rfl
  have hj39 : jumpTarget 36 2 1 = some 39 := rfl
  simp only [setReg, List.drop, List.length_cons, List.length_nil, t3,
             h10, h01, h00, beq_self_eq_true, Bool.false_eq_true, ite_true, ite_false, hj39]
  rw [show decide (((255 : Int) % 256 + (1 : Int) % 256) ≥ 256) = true from rfl]
  simp only [ite_true]
  rw [execTextBytes_decode_eq _ _ 12 .ud2 [] (by simp [decodeOne])]

theorem witness_branch_skip_overflow_safe :
    execLoadedElf branchSkipEvidence.elfBytes branchSkipEvidence.entryAddr branchSkipEvidence.phdrs
      branchSkipEvidence.textBytes.length (initRegsFor (.branchSkipOverflow 42) [1]) 20 =
    evalSource (.branchSkipOverflow 42) [1] ∧
    evalSource (.branchSkipOverflow 42) [1] = .normalVal 42 := by
  constructor
  · have hent : entryFileOffsetAndEnd branchSkipEvidence.entryAddr branchSkipEvidence.phdrs =
        .ok (0, branchSkipEvidence.textBytes.length) := by
      simp [branchSkipEvidence, branchSkip_bytes, mkValidPhdr, entryFileOffsetAndEnd,
            Phdr.isLoad, Phdr.isExec, PT_LOAD, PF_X]
    unfold execLoadedElf
    rw [hent]
    dsimp only [branchSkipEvidence]
    rw [List.drop_zero, List.take_length]
    exact branchSkip_eval_safe
  · rfl

theorem witness_branch_skip_overflow_taken_trap :
    execLoadedElf branchSkipEvidence.elfBytes branchSkipEvidence.entryAddr branchSkipEvidence.phdrs
      branchSkipEvidence.textBytes.length (initRegsFor (.branchSkipOverflow 42) [0]) 20 =
    evalSource (.branchSkipOverflow 42) [0] ∧
    evalSource (.branchSkipOverflow 42) [0] = .trapUd2Overflow := by
  constructor
  · have hent : entryFileOffsetAndEnd branchSkipEvidence.entryAddr branchSkipEvidence.phdrs =
        .ok (0, branchSkipEvidence.textBytes.length) := by
      simp [branchSkipEvidence, branchSkip_bytes, mkValidPhdr, entryFileOffsetAndEnd,
            Phdr.isLoad, Phdr.isExec, PT_LOAD, PF_X]
    unfold execLoadedElf
    rw [hent]
    dsimp only [branchSkipEvidence]
    rw [List.drop_zero, List.take_length]
    exact branchSkip_eval_trap
  · rfl

/-- Witness 4: Bounded loop `sum_{i=1..10} i = 55` (distinct 35-byte artifact!). -/
def loopSumEvidence : ConnectedEvidence :=
  let t := compileProg .boundedLoopSum
  { targetName := "baseline64", eType := 2, eMachine := 62,
    sourceDigest := "digest_loop_sum", cert := loopSumCert,
    textBytes := t, elfBytes := t, entryAddr := 0x401000, phdrs := [mkValidPhdr t] }

theorem witness_bounded_loop_sum_10 :
    execLoadedElf loopSumEvidence.elfBytes loopSumEvidence.entryAddr loopSumEvidence.phdrs
      loopSumEvidence.textBytes.length (initRegsFor .boundedLoopSum [10]) 80 =
    evalSource .boundedLoopSum [10] ∧
    evalSource .boundedLoopSum [10] = .normalVal 55 := by
  constructor <;> rfl

/-- Proof that the three witness artifacts are genuinely distinct byte sequences. -/
theorem distinct_witness_artifacts :
    addU8Evidence.textBytes ≠ branchSkipEvidence.textBytes ∧
    addU8Evidence.textBytes ≠ loopSumEvidence.textBytes ∧
    branchSkipEvidence.textBytes ≠ loopSumEvidence.textBytes := by
  decide

/-! ### Negative Controls -/

theorem cross_paired_source_elf_rejected :
    ¬ checkActualChain .checkedAddU8 { addU8Evidence with sourceDigest := "other_program_digest" } := by
  intro h
  have hd : "digest_add_u8" = "other_program_digest" := h.1
  exact (by decide : "digest_add_u8" ≠ "other_program_digest") hd

/-- A1 (Reaudit 70de17e): Pairing a complete internally valid cert for Q (`branchSkipCert`)
with program P (`.checkedAddU8`) and P's valid ELF MUST be rejected! -/
theorem cross_paired_cert_Q_with_P_rejected :
    ¬ checkActualChain .checkedAddU8
      { addU8Evidence with sourceDigest := "digest_branch_skip", cert := branchSkipCert } := by
  intro h
  have hbind := h.2.1
  exact (by decide :
    branchSkipCert.astFns.map (fun a => (a.sig.name, orderedCoreOps a.ops)) ≠
    expectedAstSummary .checkedAddU8) hbind

/-- A1 (Reaudit 70de17e): Reversed cross-pairing (valid cert for `.checkedAddU8` with `.branchSkipOverflow 42`). -/
theorem cross_paired_cert_P_with_Q_rejected :
    ¬ checkActualChain (.branchSkipOverflow 42)
      { branchSkipEvidence with sourceDigest := "digest_add_u8", cert := validCert } := by
  intro h
  have hbind := h.2.1
  exact (by decide :
    validCert.astFns.map (fun a => (a.sig.name, orderedCoreOps a.ops)) ≠
    expectedAstSummary (.branchSkipOverflow 42)) hbind

theorem wrong_target_rejected :
    ¬ profileSupported "riscv64Target" 2 62 := by
  intro h
  have ht : "riscv64Target" = "baseline64" := h.1
  exact (by decide : "riscv64Target" ≠ "baseline64") ht

theorem swapped_middle_stage_rejected :
    ¬ checkActualChain .checkedAddU8
      { addU8Evidence with
        cert := { validCert with
                  mirFns := [{ sig := sampleAddSig, sourceDigest := "digest_add_u8", ops := sampleMulOps }] } } := by
  intro h
  have hc := h.2.2.1
  rw [swapped_ir_rejected] at hc
  cases hc

theorem ud2_ne_int3_trap_site : encodeOne .ud2 ≠ encodeOne .int3 :=
  Encode.ud2_ne_int3_bytes

theorem int3_cannot_impersonate_ud2_outcome :
    DerivedOutcome.trapInt3Legacy ≠ DerivedOutcome.trapUd2Overflow := by
  intro h; cases h

theorem tampered_loaded_elf_rejected :
    ¬ checkActualChain .checkedAddU8
      { addU8Evidence with elfBytes := [0x00, 0xC8, 0x70, 0x01, 0xC3, 0x0F, 0x0B] } := by
  intro h
  have hv := h.2.2.2.2.1
  simp [addU8Evidence, mkEvidence, compile_checkedAddU8_bytes, mkValidPhdr,
        validateArtifact, validatePhdrs, Phdr.isForbiddenSeg, Phdr.isLoad, Phdr.isWX,
        Phdr.isWrite, Phdr.isExec, isPowerOfTwo, checkPageOverlap,
        entryFileOffsetAndEnd, sliceEq, PT_LOAD, PT_DYNAMIC, PT_INTERP, PT_TLS, PF_X, PF_W,
        PAGE_SIZE] at hv

end Compose.Connected
