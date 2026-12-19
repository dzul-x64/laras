/-
  M04 / PO-05: MIR validator enforcing feature gating, valid CFG targets,
  flag liveness (no stale flag consumption), and no-clobber discipline.
-/
import Mir.Ir

namespace Mir

open Sir

inductive MirValError where
  | badEntry (bb : BlockId)
  | badTarget (fromBb toBb : BlockId)
  | unsupportedFeature (bb : BlockId) (feat : IsaFeature)
  | flagClobber (bb : BlockId)
  | staleFlag (bb : BlockId)
  deriving Repr, DecidableEq, Inhabited

def MirValError.toStr : MirValError → String
  | .badEntry bb => s!"BAD_ENTRY bb{bb}"
  | .badTarget fr to => s!"BAD_TARGET bb{fr}->bb{to}"
  | .unsupportedFeature bb ft => s!"UNSUPPORTED_FEATURE bb{bb} {ft.toStr}"
  | .flagClobber bb => s!"FLAG_CLOBBER bb{bb}"
  | .staleFlag bb => s!"STALE_FLAG bb{bb}"

def checkBlockInstrs (profile : FeatureProfile) (bb : BlockId)
    (flagLive mustConsume : Bool) : List MirInstr → Except MirValError (Bool × Bool)
  | [] => .ok (flagLive, mustConsume)
  | i :: rest =>
    if !(profile.contains i.reqFeature) then
      .error (.unsupportedFeature bb i.reqFeature)
    else if i.readsFlags && !flagLive then
      .error (.staleFlag bb)
    else if i.writesFlags && mustConsume then
      .error (.flagClobber bb)
    else
      let (fl', mc') :=
        if i.writesFlags then (true, i.mustConsume)
        else if i.readsFlags then (false, false)
        else (flagLive, mustConsume)
      checkBlockInstrs profile bb fl' mc' rest

def validateMirFn (profile : FeatureProfile) (f : MirFn) : Except MirValError Unit := do
  match f.findBlock? f.entry with
  | none => throw (.badEntry f.entry)
  | some _ => pure ()
  for b in f.blocks do
    for t in b.term.succs do
      match f.findBlock? t with
      | none => throw (.badTarget b.id t)
      | some _ => pure ()
    let (flagLive, _) ← checkBlockInstrs profile b.id false false b.instrs
    if b.term.readsFlags && !flagLive then
      throw (.staleFlag b.id)
  pure ()

def validateMirModule (profile : FeatureProfile) (m : MirModule) : Except MirValError Unit := do
  for f in m.fns do
    validateMirFn profile f

end Mir
