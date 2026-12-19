/-
  M02 / PO-02: Scalar type ranges, lossless widening, common lossless type,
  runtime values, traps, checked/wrapping arithmetic, truncating div/rem,
  checked shifts, and checked casts.
-/
import Source.Syntax

namespace Semantic

open Source

def isIntType : ScalarType → Bool
  | .i8 | .i16 | .i32 | .i64 | .u8 | .u16 | .u32 | .u64 => true
  | _ => false

def isSigned : ScalarType → Bool
  | .i8 | .i16 | .i32 | .i64 => true
  | _ => false

def bitWidth : ScalarType → Nat
  | .i8 | .u8 => 8
  | .i16 | .u16 => 16
  | .i32 | .u32 => 32
  | .i64 | .u64 => 64
  | _ => 0

def modulus (ty : ScalarType) : Nat :=
  2 ^ bitWidth ty

def minVal : ScalarType → Int
  | .i8 => -128
  | .i16 => -32768
  | .i32 => -2147483648
  | .i64 => -9223372036854775808
  | _ => 0

def maxVal : ScalarType → Int
  | .i8 => 127
  | .i16 => 32767
  | .i32 => 2147483647
  | .i64 => 9223372036854775807
  | .u8 => 255
  | .u16 => 65535
  | .u32 => 4294967295
  | .u64 => 18446744073709551615
  | _ => 0

def inRange (ty : ScalarType) (v : Int) : Bool :=
  isIntType ty && decide (minVal ty ≤ v ∧ v ≤ maxVal ty)

/-- Lossless implicit widening: every value of `src` fits exactly in `dst`. -/
def canWiden (src dst : ScalarType) : Bool :=
  if src == dst then true
  else
    isIntType src && isIntType dst &&
    decide (minVal dst ≤ minVal src ∧ maxVal src ≤ maxVal dst)

/-- Unique smallest common lossless integer type for two integer types.
Returns `none` for incompatible pairs such as `(i64, u64)`. -/
def commonType (a b : ScalarType) : Option ScalarType :=
  if !(isIntType a && isIntType b) then none
  else if a == b then some a
  else if canWiden a b then some b
  else if canWiden b a then some a
  else
    -- Mixed signedness where neither widens into the other: only a strictly
    -- wider signed type can losslessly hold both domains.
    let signedCandidates : List ScalarType := [.i16, .i32, .i64]
    (signedCandidates.filter (fun t => canWiden a t && canWiden b t)).head?

/-- Runtime trap reasons. -/
inductive TrapReason where
  | overflow
  | divByZero
  | shiftOutOfRange
  | convOverflow
  | fuelExhausted
  deriving Repr, DecidableEq, Inhabited

def TrapReason.toStr : TrapReason → String
  | .overflow => "OVERFLOW"
  | .divByZero => "DIV_BY_ZERO"
  | .shiftOutOfRange => "SHIFT_OOB"
  | .convOverflow => "CONV_OVERFLOW"
  | .fuelExhausted => "FUEL_EXHAUSTED"

/-- Typed runtime values. -/
inductive Val where
  | intVal (ty : ScalarType) (v : Int)
  | boolVal (b : Bool)
  | voidVal
  deriving Repr, DecidableEq, Inhabited

def Val.toOutStr : Val → String
  | .intVal _ v => s!"VAL {v}"
  | .boolVal true => "VAL true"
  | .boolVal false => "VAL false"
  | .voidVal => "VAL void"

/-- Wrap a mathematical integer modulo `2^width` into the signed or unsigned
representation range of `ty`. -/
def wrapInt (ty : ScalarType) (v : Int) : Int :=
  let m : Int := (modulus ty : Int)
  let u := ((v % m) + m) % m
  if isSigned ty then
    let half : Int := (2 ^ (bitWidth ty - 1) : Int)
    if u ≥ half then u - m else u
  else u

/-- Checked arithmetic result fitting in `ty`, else `TrapReason.overflow`. -/
def checkRange (ty : ScalarType) (v : Int) : Except TrapReason Val :=
  if inRange ty v then .ok (.intVal ty v) else .error .overflow

/-- Checked binary integer operation on operands already widened to `ty`. -/
def evalCheckedBin (ty : ScalarType) (op : BinOp) (a b : Int) : Except TrapReason Val :=
  match op with
  | .add => checkRange ty (a + b)
  | .sub => checkRange ty (a - b)
  | .mul => checkRange ty (a * b)
  | .div =>
    if b == 0 then .error .divByZero
    else if isSigned ty && a == minVal ty && b == -1 then .error .overflow
    else checkRange ty (Int.tdiv a b)
  | .rem =>
    if b == 0 then .error .divByZero
    else if isSigned ty && a == minVal ty && b == -1 then .error .overflow
    else checkRange ty (Int.tmod a b)
  | .bitAnd => .ok (.intVal ty (Int.ofNat (Nat.land (wrapInt (.u64) a).toNat (wrapInt (.u64) b).toNat) |> wrapInt ty))
  | .bitOr => .ok (.intVal ty (Int.ofNat (Nat.lor (wrapInt (.u64) a).toNat (wrapInt (.u64) b).toNat) |> wrapInt ty))
  | .bitXor => .ok (.intVal ty (Int.ofNat (Nat.xor (wrapInt (.u64) a).toNat (wrapInt (.u64) b).toNat) |> wrapInt ty))
  | .eq => .ok (.boolVal (a == b))
  | .ne => .ok (.boolVal (a != b))
  | .lt => .ok (.boolVal (a < b))
  | .le => .ok (.boolVal (a ≤ b))
  | .gt => .ok (.boolVal (a > b))
  | .ge => .ok (.boolVal (a ≥ b))
  | _ => .error .overflow

/-- Wrapping binary operation (`wrapping.add`, `wrapping.sub`, `wrapping.mul`). -/
def evalWrappingBin (ty : ScalarType) (name : String) (a b : Int) : Except TrapReason Val :=
  match name with
  | "add" => .ok (.intVal ty (wrapInt ty (a + b)))
  | "sub" => .ok (.intVal ty (wrapInt ty (a - b)))
  | "mul" => .ok (.intVal ty (wrapInt ty (a * b)))
  | _ => .error .overflow

/-- Checked shift operation: count must satisfy `0 ≤ k < bitWidth ty`. -/
def evalShift (ty : ScalarType) (isLeft : Bool) (a k : Int) : Except TrapReason Val :=
  let w := bitWidth ty
  if k < 0 || k ≥ (w : Int) then .error .shiftOutOfRange
  else
    let sh := k.toNat
    if isLeft then
      .ok (.intVal ty (wrapInt ty (a * (2 ^ sh : Int))))
    else if isSigned ty then
      -- Arithmetic right shift: floor division by 2^sh
      .ok (.intVal ty (Int.fdiv a (2 ^ sh : Int)))
    else
      .ok (.intVal ty (Int.ofNat (a.toNat >>> sh)))

/-- Checked exact conversion `val as dst`: traps `convOverflow` when the
value is not representable in `dst`. -/
def evalCast (dst : ScalarType) (v : Val) : Except TrapReason Val :=
  match v with
  | .intVal _ n =>
    if isIntType dst then
      if inRange dst n then .ok (.intVal dst n) else .error .convOverflow
    else .error .convOverflow
  | .boolVal b =>
    if dst == .bool then .ok (.boolVal b) else .error .convOverflow
  | .voidVal => .error .convOverflow

end Semantic
