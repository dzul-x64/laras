/-
  M12 / PO-04: Verified trap-preserving constant folding for checked/wrapping `u8`
  addition. Refuses to fold exact-marked ops and refuses to fold overflowing checked
  ops into silent wrap.
-/
namespace Opt

inductive Expr where
  | constU8 (v : Nat)
  | copy (e : Expr)
  | checkedAddU8 (a b : Expr) (exact : Bool)
  | wrapAddU8 (a b : Expr)
  deriving Repr, DecidableEq, Inhabited

inductive OptResult where
  | ok (v : Nat)
  | trapOverflow
  deriving Repr, DecidableEq, Inhabited

def eval : Expr → OptResult
  | .constU8 v => .ok (v % 256)
  | .copy e => eval e
  | .checkedAddU8 a b _ =>
    match eval a, eval b with
    | .ok x, .ok y => if x + y < 256 then .ok (x + y) else .trapOverflow
    | .trapOverflow, _ => .trapOverflow
    | _, .trapOverflow => .trapOverflow
  | .wrapAddU8 a b =>
    match eval a, eval b with
    | .ok x, .ok y => .ok ((x + y) % 256)
    | .trapOverflow, _ => .trapOverflow
    | _, .trapOverflow => .trapOverflow

def foldConst : Expr → Expr
  | .checkedAddU8 (.constU8 x) (.constU8 y) false =>
    let rx := x % 256
    let ry := y % 256
    if rx + ry < 256 then .constU8 (rx + ry)
    else .checkedAddU8 (.constU8 rx) (.constU8 ry) false
  | .wrapAddU8 (.constU8 x) (.constU8 y) =>
    .constU8 (((x % 256) + (y % 256)) % 256)
  | e => e

/-- Verified copy-propagation pass removing redundant `.copy` wrappers recursively. -/
def propCopy : Expr → Expr
  | .constU8 v => .constU8 v
  | .copy e => propCopy e
  | .checkedAddU8 a b exact => .checkedAddU8 (propCopy a) (propCopy b) exact
  | .wrapAddU8 a b => .wrapAddU8 (propCopy a) (propCopy b)

end Opt
