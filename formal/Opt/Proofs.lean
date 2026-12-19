import Opt.ConstFold

namespace Opt

/-- Universal soundness: `foldConst` preserves both normal values and overflow traps. -/
theorem foldConst_sound (e : Expr) : eval (foldConst e) = eval e := by
  cases e with
  | constU8 v => rfl
  | copy _ => rfl
  | checkedAddU8 a b exact =>
    cases a with
    | constU8 x =>
      cases b with
      | constU8 y =>
        cases exact with
        | true => rfl
        | false =>
          dsimp [foldConst]
          by_cases h : x % 256 + y % 256 < 256
          · simp [h, eval]; omega
          · simp [h, eval]
      | _ => rfl
    | _ => rfl
  | wrapAddU8 a b =>
    cases a with
    | constU8 x =>
      cases b with
      | constU8 y => simp [foldConst, eval]
      | _ => rfl
    | _ => rfl

/-- Exact-marked instructions are never folded away. -/
theorem exact_never_folded (x y : Nat) :
    foldConst (.checkedAddU8 (.constU8 x) (.constU8 y) true) =
      .checkedAddU8 (.constU8 x) (.constU8 y) true := rfl

/-- Universal soundness of `propCopy`: removing `.copy` wrappers preserves
both normal values and overflow traps. -/
theorem propCopy_sound (e : Expr) : eval (propCopy e) = eval e := by
  induction e with
  | constU8 _ => rfl
  | copy inner ih => simp [propCopy, eval, ih]
  | checkedAddU8 a b exact iha ihb => simp [propCopy, eval, iha, ihb]
  | wrapAddU8 a b iha ihb => simp [propCopy, eval, iha, ihb]

end Opt
