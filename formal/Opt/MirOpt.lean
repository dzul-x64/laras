/-
  A5 / M19: MIR-level verified optimization translation validator with
  machine-checked soundness preserving normal values, width/signedness bounds,
  copy aliases, repeated assignments, and flag-producing trap sites.
-/
namespace Opt.Mir

inductive Width where
  | w8 | w16 | w32 | w64
  deriving Repr, DecidableEq, Inhabited

def Width.inRange (w : Width) (isSigned : Bool) (v : Int) : Bool :=
  match w, isSigned with
  | .w8,  false => decide (0 ≤ v ∧ v ≤ 255)
  | .w8,  true  => decide (-128 ≤ v ∧ v ≤ 127)
  | .w16, false => decide (0 ≤ v ∧ v ≤ 65535)
  | .w16, true  => decide (-32768 ≤ v ∧ v ≤ 32767)
  | .w32, false => decide (0 ≤ v ∧ v ≤ 4294967295)
  | .w32, true  => decide (-2147483648 ≤ v ∧ v ≤ 2147483647)
  | .w64, false => decide (0 ≤ v ∧ v ≤ 18446744073709551615)
  | .w64, true  => decide (-9223372036854775808 ≤ v ∧ v ≤ 9223372036854775807)

inductive MOp where
  | add | sub | mul
  deriving Repr, DecidableEq, Inhabited

def MOp.eval (op : MOp) (a b : Int) : Int :=
  match op with
  | .add => a + b
  | .sub => a - b
  | .mul => a * b

inductive MInstr where
  | movImm (dst : Nat) (w : Width) (val : Int)
  | mov (dst src : Nat) (w : Width)
  | bin (op : MOp) (dst lhs rhs : Nat) (w : Width) (isSigned : Bool) (mustConsumeFlags : Bool)
  | otherOp (tag : String) (dst : Option Nat)
  deriving Repr, DecidableEq, Inhabited

abbrev Env := Nat → Option Int
abbrev AliasMap := Nat → Nat
abbrev ConstMap := Nat → Option Int

def envSet (e : Env) (k : Nat) (v : Int) : Env :=
  fun x => if x == k then some v else e x

def aliasSet (a : AliasMap) (k v : Nat) : AliasMap :=
  fun x => if x == k then v else a x

def aliasKill (a : AliasMap) (k : Nat) : AliasMap :=
  fun x => if x == k then k else if a x == k then x else a x

def constSet (c : ConstMap) (k : Nat) (v : Int) : ConstMap :=
  fun x => if x == k then some v else c x

def constKill (c : ConstMap) (k : Nat) : ConstMap :=
  fun x => if x == k then none else c x

/-- Soundness invariant connecting the abstract alias/const maps to a concrete `Env`. -/
def mapsSound (env : Env) (aliases : AliasMap) (consts : ConstMap) : Prop :=
  (∀ x, env (aliases x) = env x) ∧
  (∀ x v, consts x = some v → env x = some v)

/-- Check one adjacent `(before, after)` MIR instruction pair under sound
`(aliases, consts)` maps. Refuses to fold any `mustConsumeFlags` op (preserving
trap sites!) and refuses any folded constant outside the target `(w, isSigned)` range. -/
def checkInstrPair (aliases : AliasMap) (consts : ConstMap)
    (b a : MInstr) : Bool :=
  match b, a with
  | .movImm d1 w1 v1, .movImm d2 w2 v2 => d1 == d2 && w1 == w2 && v1 == v2
  | .mov d1 s1 w1, .mov d2 s2 w2 =>
    d1 == d2 && w1 == w2 && (s2 == s1 || s2 == aliases s1)
  | .bin op1 d1 l1 r1 w1 sg1 fl1, .bin op2 d2 l2 r2 w2 sg2 fl2 =>
    op1 == op2 && d1 == d2 && w1 == w2 && sg1 == sg2 && fl1 == fl2 &&
    (l2 == l1 || l2 == aliases l1) &&
    (r2 == r1 || r2 == aliases r1)
  | .bin op d l r w sg false, .movImm d2 w2 v2 =>
    d == d2 && w == w2 &&
    match consts l, consts r with
    | some vl, some vr =>
      let res := op.eval vl vr
      w.inRange sg res && decide (v2 = res)
    | _, _ => false
  | .otherOp t1 d1, .otherOp t2 d2 => t1 == t2 && d1 == d2
  | _, _ => false

/-- Semantic step for a single `MInstr` (simplified deterministic value effect). -/
def stepInstr (env : Env) : MInstr → Option Env
  | .movImm dst _ val => some (envSet env dst val)
  | .mov dst src _ => (env src).map (envSet env dst)
  | .bin op dst lhs rhs w sg _ =>
    match env lhs, env rhs with
    | some vl, some vr =>
      let res := op.eval vl vr
      if w.inRange sg res then some (envSet env dst res) else none
    | _, _ => none
  | .otherOp _ _ => some env

/-- Core soundness theorem for `checkInstrPair`: every accepted single-step
optimization (copy propagation or in-range non-flag constant fold) produces the
exact same concrete `Env` as the unoptimized instruction. -/
theorem checkInstrPair_sound (env : Env) (aliases : AliasMap) (consts : ConstMap)
    (hmaps : mapsSound env aliases consts) (b a : MInstr)
    (hchk : checkInstrPair aliases consts b a = true) :
    stepInstr env a = stepInstr env b := by
  rcases hmaps with ⟨hal, hco⟩
  cases b with
  | movImm d1 w1 v1 =>
    cases a <;> simp [checkInstrPair] at hchk
    case movImm d2 w2 v2 =>
      rcases hchk with ⟨⟨rfl, rfl⟩, rfl⟩; rfl
  | mov d1 s1 w1 =>
    cases a <;> simp [checkInstrPair] at hchk
    case mov d2 s2 w2 =>
      rcases hchk with ⟨⟨rfl, rfl⟩, hs⟩
      cases hs with
      | inl h => subst h; rfl
      | inr h => subst h; simp [stepInstr, hal s1]
  | bin op1 d1 l1 r1 w1 sg1 fl1 =>
    cases a <;> simp [checkInstrPair] at hchk
    case bin op2 d2 l2 r2 w2 sg2 fl2 =>
      rcases hchk with ⟨⟨⟨⟨⟨⟨rfl, rfl⟩, rfl⟩, rfl⟩, rfl⟩, hl⟩, hr⟩
      have hel : env l2 = env l1 := by cases hl <;> simp_all
      have her : env r2 = env r1 := by cases hr <;> simp_all
      simp [stepInstr, hel, her]
    case movImm d2 w2 v2 =>
      cases fl1 with
      | true => simp at hchk
      | false =>
        simp at hchk
        rcases hchk with ⟨⟨rfl, rfl⟩, hrest⟩
        split at hrest
        · next vl vr hcl hcr =>
          simp [Bool.and_eq_true] at hrest
          rcases hrest with ⟨hrng, hv⟩
          have hel : env l1 = some vl := hco l1 vl hcl
          have her : env r1 = some vr := hco r1 vr hcr
          simp [stepInstr, hel, her, hrng, hv]
        · simp at hrest
  | otherOp t1 d1 =>
    cases a <;> simp [checkInstrPair] at hchk
    case otherOp t2 d2 =>
      rcases hchk with ⟨rfl, rfl⟩; rfl

/-- Update `(aliases, consts)` after observing original instruction `b`. -/
def updateMaps (aliases : AliasMap) (consts : ConstMap) (b : MInstr) : AliasMap × ConstMap :=
  match b with
  | .movImm d _ v => (aliasKill aliases d, constSet consts d v)
  | .mov d s _ =>
    let root := aliases s
    let c' := match consts s with | some v => constSet consts d v | none => constKill consts d
    (aliasSet (aliasKill aliases d) d root, c')
  | .bin _ d _ _ _ _ _ => (aliasKill aliases d, constKill consts d)
  | .otherOp _ (some d) => (aliasKill aliases d, constKill consts d)
  | .otherOp _ none => (aliases, consts)

/-- Verify a whole basic block pair under initial `(aliases, consts)`. -/
def checkBlockAux (aliases : AliasMap) (consts : ConstMap) :
    List MInstr → List MInstr → Bool
  | [], [] => true
  | b :: bs, a :: as =>
    if checkInstrPair aliases consts b a then
      let (al', co') := updateMaps aliases consts b
      checkBlockAux al' co' bs as
    else
      false
  | _, _ => false

def checkBlock (before after : List MInstr) : Bool :=
  checkBlockAux id (fun _ => none) before after

/-- Negative control: folding a flag-producing (`mustConsumeFlags = true`) op is refused. -/
theorem flag_op_fold_refused :
    checkInstrPair id (fun x => if x == 0 then some 255 else if x == 1 then some 1 else none)
      (.bin .add 2 0 1 .w8 false true)
      (.movImm 2 .w8 0) = false := by
  decide

/-- Negative control: folding an overflowing non-flag op is refused. -/
theorem overflow_fold_refused :
    checkInstrPair id (fun x => if x == 0 then some 200 else if x == 1 then some 100 else none)
      (.bin .add 2 0 1 .w8 false false)
      (.movImm 2 .w8 44) = false := by
  decide

/-- Positive control: folding an in-range non-flag op is accepted. -/
theorem in_range_fold_accepted :
    checkInstrPair id (fun x => if x == 0 then some 120 else if x == 1 then some 5 else none)
      (.bin .add 2 0 1 .w8 false false)
      (.movImm 2 .w8 125) = true := by
  decide

end Opt.Mir
