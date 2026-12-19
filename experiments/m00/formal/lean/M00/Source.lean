/-
  G1: small-step source semantics, a typed evaluator and terminal
  observations for the frozen contract.

  The machine is a CK machine over the tiny typed AST.  A configuration is
  either an expression under evaluation with a continuation, or a terminal
  halt carrying the observed outcome.  The evaluator is a separate
  structurally recursive function; the agreement theorem is proved, not
  assumed.
-/
import M00.Basic

namespace M00

/-- Tiny typed AST: a `u8` literal or one binary operation. -/
inductive Expr where
  | lit (v : U8)
  | bin (op : Op) (l r : Expr)
  deriving Repr, DecidableEq

/-- One pending operand of an enclosing binary operation. -/
inductive Frame where
  | lhs (op : Op) (r : Expr)
  | rhs (op : Op) (l : U8)
  deriving Repr, DecidableEq

/-- Machine configurations. -/
inductive Config where
  | eval (e : Expr) (k : List Frame)
  | halt (o : Outcome)
  deriving Repr, DecidableEq

/-- One small step. -/
inductive Step : Config → Config → Prop where
  | bin (op : Op) (l r : Expr) (k : List Frame) :
      Step (.eval (.bin op l r) k) (.eval l (.lhs op r :: k))
  | litL (v : U8) (op : Op) (r : Expr) (k : List Frame) :
      Step (.eval (.lit v) (.lhs op r :: k)) (.eval r (.rhs op v :: k))
  | litR (v : U8) (op : Op) (l : U8) (k : List Frame) (v' : U8)
      (h : applyOp op l v = .value v') :
      Step (.eval (.lit v) (.rhs op l :: k)) (.eval (.lit v') k)
  | litTrap (v : U8) (op : Op) (l : U8) (k : List Frame) (t : TrapReason)
      (h : applyOp op l v = .trap t) :
      Step (.eval (.lit v) (.rhs op l :: k)) (.halt (.trap t))
  | done (v : U8) : Step (.eval (.lit v) []) (.halt (.value v))

/-- Reflexive-transitive closure of `Step`. -/
inductive StepStar : Config → Config → Prop where
  | refl (c : Config) : StepStar c c
  | step (h : Step c d) (hs : StepStar d e) : StepStar c e

theorem StepStar.trans (h1 : StepStar c d) (h2 : StepStar d e) : StepStar c e := by
  induction h1 with
  | refl => exact h2
  | step h _ ih => exact StepStar.step h (ih h2)

/-- A terminal observation: the machine has halted with an outcome. -/
def Terminal (c : Config) : Prop := ∃ o, c = .halt o

/-- The machine is deterministic. -/
theorem Step.deterministic (h1 : Step c d1) (h2 : Step c d2) : d1 = d2 := by
  cases h1 <;> cases h2 <;> simp_all

/-- Every configuration either is terminal or can step. -/
theorem progress (c : Config) : Terminal c ∨ ∃ d, Step c d := by
  cases c with
  | halt o => exact Or.inl ⟨o, rfl⟩
  | eval e k =>
    cases e with
    | lit v =>
      cases k with
      | nil => exact Or.inr ⟨_, Step.done v⟩
      | cons f k =>
        cases f with
        | lhs op r => exact Or.inr ⟨_, Step.litL v op r k⟩
        | rhs op l =>
          cases h : applyOp op l v with
          | value v' => exact Or.inr ⟨_, Step.litR v op l k v' h⟩
          | trap t => exact Or.inr ⟨_, Step.litTrap v op l k t h⟩
    | bin op l r => exact Or.inr ⟨_, Step.bin op l r k⟩

/-- Direct evaluator: left operand first, a trap stops evaluation. -/
def evalExpr : Expr → Outcome
  | .lit v => .value v
  | .bin op l r =>
    match evalExpr l with
    | .trap t => .trap t
    | .value lv =>
      match evalExpr r with
      | .trap t => .trap t
      | .value rv => applyOp op lv rv

/-- The evaluator on the canonical fixture is exactly the contract. -/
theorem evalExpr_fixture (op : Op) (a b : U8) :
    evalExpr (.bin op (.lit a) (.lit b)) = applyOp op a b := rfl

/-- The machine runs the canonical fixture to a terminal observation that
agrees with the evaluator, for every operation and every input pair. -/
theorem fixture_reaches_evaluator (op : Op) (a b : U8) :
    StepStar (.eval (.bin op (.lit a) (.lit b)) [])
      (.halt (evalExpr (.bin op (.lit a) (.lit b)))) := by
  have h1 : Step (.eval (.bin op (.lit a) (.lit b)) [])
      (.eval (.lit a) [.lhs op (.lit b)]) := Step.bin op (.lit a) (.lit b) []
  have h2 : Step (.eval (.lit a) [.lhs op (.lit b)])
      (.eval (.lit b) [.rhs op a]) := Step.litL a op (.lit b) []
  cases h : applyOp op a b with
  | value v =>
    have h3 : Step (.eval (.lit b) [.rhs op a]) (.eval (.lit v) []) :=
      Step.litR b op a [] v h
    have h4 : Step (.eval (.lit v) []) (.halt (.value v)) := Step.done v
    have he : evalExpr (.bin op (.lit a) (.lit b)) = .value v := by
      simp [evalExpr, h]
    rw [he]
    exact StepStar.step h1 (StepStar.step h2 (StepStar.step h3 (StepStar.step h4 (StepStar.refl _))))
  | trap t =>
    have h3 : Step (.eval (.lit b) [.rhs op a]) (.halt (.trap t)) :=
      Step.litTrap b op a [] t h
    have he : evalExpr (.bin op (.lit a) (.lit b)) = .trap t := by
      simp [evalExpr, h]
    rw [he]
    exact StepStar.step h1 (StepStar.step h2 (StepStar.step h3 (StepStar.refl _)))
