/-
  M03 / PO-03: SIR CFG validator checking unique block IDs, valid entry,
  valid successor targets, declared slot types, bool branch conditions,
  and predecessor-join definite initialization across reachable blocks.
-/
import Sir.Ir

namespace Sir

open Source Semantic

inductive SirValError where
  | badEntry (bb : BlockId)
  | dupBlock (bb : BlockId)
  | badTarget (fromBb toBb : BlockId)
  | undefSlot (bb : BlockId) (slot : SlotId)
  | uninitUse (bb : BlockId) (slot : SlotId)
  | typeMismatch (bb : BlockId) (msg : String)
  deriving Repr, DecidableEq, Inhabited

def SirValError.toStr : SirValError → String
  | .badEntry bb => s!"BAD_ENTRY bb{bb}"
  | .dupBlock bb => s!"DUP_BLOCK bb{bb}"
  | .badTarget fr to => s!"BAD_TARGET bb{fr}->bb{to}"
  | .undefSlot bb s => s!"UNDEF_SLOT bb{bb} %{s}"
  | .uninitUse bb s => s!"UNINIT_USE bb{bb} %{s}"
  | .typeMismatch bb m => s!"TYPE_MISMATCH bb{bb}: {m}"

def instrUses : SirInstr → List SlotId
  | .constInt .. => []
  | .constBool .. => []
  | .copy _ s _ => [s]
  | .bitNot _ s _ _ => [s]
  | .logNot _ s _ => [s]
  | .wrapBin _ _ l r _ _ => [l, r]
  | .pureBin _ _ l r _ _ => [l, r]
  | .call _ _ args _ => args

def instrDef : SirInstr → Option SlotId
  | .constInt d _ _ _ => some d
  | .constBool d _ _ => some d
  | .copy d _ _ => some d
  | .bitNot d _ _ _ => some d
  | .logNot d _ _ => some d
  | .wrapBin d _ _ _ _ _ => some d
  | .pureBin d _ _ _ _ _ => some d
  | .call d _ _ _ => d

def termUses : SirTerm → List SlotId
  | .goto _ _ => []
  | .branch c _ _ _ => [c]
  | .checkedBin _ _ l r _ _ _ _ => [l, r]
  | .checkedNeg _ s _ _ _ _ => [s]
  | .checkedCast _ s _ _ _ _ => [s]
  | .ret (some v) _ => [v]
  | .ret none _ => []
  | .trap _ _ => []

def termDef : SirTerm → Option SlotId
  | .checkedBin d _ _ _ _ _ _ _ => some d
  | .checkedNeg d _ _ _ _ _ => some d
  | .checkedCast d _ _ _ _ _ => some d
  | _ => none

def checkDupBlocks (seen : List BlockId) : List SirBlock → Except SirValError Unit
  | [] => .ok ()
  | b :: rest =>
    if seen.contains b.id then .error (.dupBlock b.id)
    else checkDupBlocks (b.id :: seen) rest

def checkTargets (f : SirFn) (b : SirBlock) : List BlockId → Except SirValError Unit
  | [] => .ok ()
  | t :: rest =>
    match f.findBlock? t with
    | none => .error (.badTarget b.id t)
    | some _ => checkTargets f b rest

def checkSlotDefined (f : SirFn) (bb : BlockId) (s : SlotId) : Except SirValError ScalarType :=
  match f.slotType? s with
  | none => .error (.undefSlot bb s)
  | some ty => .ok ty

def checkInstrValid (f : SirFn) (bb : BlockId) (init : List SlotId) (i : SirInstr) :
    Except SirValError (List SlotId) := do
  for u in instrUses i do
    let _ ← checkSlotDefined f bb u
    if !(init.contains u) then
      throw (.uninitUse bb u)
  match i with
  | .logNot _ s _ =>
    let ty ← checkSlotDefined f bb s
    if ty != .bool then throw (.typeMismatch bb "lognot requires bool")
  | _ => pure ()
  match instrDef i with
  | none => pure init
  | some d =>
    let _ ← checkSlotDefined f bb d
    pure (if init.contains d then init else d :: init)

def checkTermValid (f : SirFn) (bb : BlockId) (init : List SlotId) (t : SirTerm) :
    Except SirValError (List SlotId) := do
  for u in termUses t do
    let _ ← checkSlotDefined f bb u
    if !(init.contains u) then
      throw (.uninitUse bb u)
  match t with
  | .branch c _ _ _ =>
    let ty ← checkSlotDefined f bb c
    if ty != .bool then throw (.typeMismatch bb "branch condition must be bool")
  | _ => pure ()
  match termDef t with
  | none => pure init
  | some d =>
    let _ ← checkSlotDefined f bb d
    pure (if init.contains d then init else d :: init)

def listIntersect (a b : List SlotId) : List SlotId :=
  a.filter (fun x => b.contains x)

def computeBlockOut (b : SirBlock) (entryInit : List SlotId) : List SlotId :=
  let afterInstrs := b.instrs.foldl (fun acc i =>
    match instrDef i with
    | none => acc
    | some d => if acc.contains d then acc else d :: acc) entryInit
  match termDef b.term with
  | none => afterInstrs
  | some d => if afterInstrs.contains d then afterInstrs else d :: afterInstrs

def mergeMap (m : List (BlockId × List SlotId)) (bb : BlockId) (incoming : List SlotId) :
    List (BlockId × List SlotId) × Bool :=
  match m.find? (fun p => p.1 == bb) with
  | none => (m ++ [(bb, incoming)], true)
  | some (_, cur) =>
    let next := listIntersect cur incoming
    if next.length == cur.length then (m, false)
    else (m.map (fun (k, v) => if k == bb then (k, next) else (k, v)), true)

def runDataflow (f : SirFn) : Nat → List (BlockId × List SlotId) → List (BlockId × List SlotId)
  | 0, inMap => inMap
  | fuel + 1, inMap =>
    let step := f.blocks.foldl (fun (accMap, changed) b =>
      match accMap.find? (fun p => p.1 == b.id) with
      | none => (accMap, changed)
      | some (_, bIn) =>
        let outSet := computeBlockOut b bIn
        -- Only `okNext` for trapping terminators defines the result slot!
        let succPairs : List (BlockId × List SlotId) :=
          match b.term with
          | .checkedBin _ _ _ _ _ ok tr _ => [(ok, outSet), (tr, bIn)]
          | .checkedNeg _ _ _ ok tr _ => [(ok, outSet), (tr, bIn)]
          | .checkedCast _ _ _ ok tr _ => [(ok, outSet), (tr, bIn)]
          | other => other.succs.map (fun s => (s, outSet))
        succPairs.foldl (fun (m', ch') (s, sets) =>
          let (m'', c) := mergeMap m' s sets
          (m'', ch' || c)) (accMap, changed)) (inMap, false)
    if step.2 then runDataflow f fuel step.1 else step.1

/-- Validate a single `SirFn` CFG: entry, uniqueness, targets, types, and
predecessor-join definite initialization across all reachable blocks. -/
def validateSirFn (f : SirFn) : Except SirValError Unit := do
  match f.findBlock? f.entry with
  | none => throw (.badEntry f.entry)
  | some _ => pure ()
  checkDupBlocks [] f.blocks
  for b in f.blocks do
    checkTargets f b b.term.succs
  let paramInit := f.params.map (·.1)
  let inMap := runDataflow f (f.blocks.length * 4 + 8) [(f.entry, paramInit)]
  for b in f.blocks do
    match inMap.find? (fun p => p.1 == b.id) with
    | none => pure () -- unreachable block
    | some (_, bIn) =>
      let mut cur := bIn
      for i in b.instrs do
        cur ← checkInstrValid f b.id cur i
      let _ ← checkTermValid f b.id cur b.term
  pure ()

def validateSirModule (m : SirModule) : Except SirValError Unit := do
  for f in m.fns do
    validateSirFn f

end Sir
