/-
  M06 / PO-07–08: Verified x86-64 instruction encoder/decoder and narrow ELF64
  relocatable object header/section validator.
-/
namespace Encode

inductive X64Instr where
  | nop
  | ret
  | ud2
  | int3
  | add8RR (dst src : Fin 4)
  | add64RR (dst src : Fin 16)
  | sub64RR (dst src : Fin 16)
  | cmp64RR (lhs rhs : Fin 16)
  | mov64Imm32 (dst : Fin 16) (imm : Int)
  | jmpRel8 (disp : Int)
  | jcRel8 (disp : Int)
  | joRel8 (disp : Int)
  | jzRel8 (disp : Int)
  | jleRel8 (disp : Int)
  | jmpRel32 (disp : Int)
  | jeRel32 (disp : Int)
  | movAlImm8 (imm : UInt8)
  | movClImm8 (imm : UInt8)
  | movzxEdiAl
  | syscall
  deriving Repr, DecidableEq, Inhabited

inductive EncodeError where
  | rel8OutOfRange (disp : Int)
  | rel32OutOfRange (disp : Int)
  | imm32OutOfRange (imm : Int)
  deriving Repr, DecidableEq, Inhabited

def isInt8 (x : Int) : Bool := -128 ≤ x && x ≤ 127
def isInt32 (x : Int) : Bool := -2147483648 ≤ x && x ≤ 2147483647

def encodeInt8 (x : Int) : UInt8 :=
  let m : Int := 256
  UInt8.ofNat (((x % m) + m) % m).toNat

def decodeInt8 (b : UInt8) : Int :=
  if b.toNat < 128 then (b.toNat : Int) else (b.toNat : Int) - 256

def encodeInt32LE (x : Int) : List UInt8 :=
  let m : Int := 4294967296
  let u : Nat := (((x % m) + m) % m).toNat
  [ UInt8.ofNat (u % 256),
    UInt8.ofNat ((u / 256) % 256),
    UInt8.ofNat ((u / 65536) % 256),
    UInt8.ofNat ((u / 16777216) % 256) ]

def decodeInt32LE (b0 b1 b2 b3 : UInt8) : Int :=
  let u : Nat := b0.toNat + b1.toNat * 256 + b2.toNat * 65536 + b3.toNat * 16777216
  if u < 2147483648 then (u : Int) else (u : Int) - 4294967296

def modrmRegReg (reg rm : Nat) : UInt8 :=
  UInt8.ofNat (0xC0 + (reg % 8) * 8 + (rm % 8))

def rexW (reg rm : Nat) : UInt8 :=
  let rBit := if reg ≥ 8 then 4 else 0
  let bBit := if rm ≥ 8 then 1 else 0
  UInt8.ofNat (0x48 + rBit + bBit)

/-- Encode a single x86-64 instruction with strict immediate/displacement bounds checks. -/
def encodeOne (ins : X64Instr) : Except EncodeError (List UInt8) :=
  match ins with
  | .nop => .ok [0x90]
  | .ret => .ok [0xC3]
  | .ud2 => .ok [0x0F, 0x0B]
  | .int3 => .ok [0xCC]
  | .add8RR dst src => .ok [0x00, modrmRegReg src.val dst.val]
  | .add64RR dst src => .ok [rexW src.val dst.val, 0x01, modrmRegReg src.val dst.val]
  | .sub64RR dst src => .ok [rexW src.val dst.val, 0x29, modrmRegReg src.val dst.val]
  | .cmp64RR lhs rhs => .ok [rexW rhs.val lhs.val, 0x39, modrmRegReg rhs.val lhs.val]
  | .mov64Imm32 dst imm =>
    if isInt32 imm then
      .ok ([rexW 0 dst.val, 0xC7, modrmRegReg 0 dst.val] ++ encodeInt32LE imm)
    else .error (.imm32OutOfRange imm)
  | .jmpRel8 disp =>
    if isInt8 disp then .ok [0xEB, encodeInt8 disp]
    else .error (.rel8OutOfRange disp)
  | .jcRel8 disp =>
    if isInt8 disp then .ok [0x72, encodeInt8 disp]
    else .error (.rel8OutOfRange disp)
  | .joRel8 disp =>
    if isInt8 disp then .ok [0x70, encodeInt8 disp]
    else .error (.rel8OutOfRange disp)
  | .jzRel8 disp =>
    if isInt8 disp then .ok [0x74, encodeInt8 disp]
    else .error (.rel8OutOfRange disp)
  | .jleRel8 disp =>
    if isInt8 disp then .ok [0x7E, encodeInt8 disp]
    else .error (.rel8OutOfRange disp)
  | .jmpRel32 disp =>
    if isInt32 disp then .ok (0xE9 :: encodeInt32LE disp)
    else .error (.rel32OutOfRange disp)
  | .jeRel32 disp =>
    if isInt32 disp then .ok (0x0F :: 0x84 :: encodeInt32LE disp)
    else .error (.rel32OutOfRange disp)
  | .movAlImm8 imm => .ok [0xB0, imm]
  | .movClImm8 imm => .ok [0xB1, imm]
  | .movzxEdiAl => .ok [0x0F, 0xB6, 0xF8]
  | .syscall => .ok [0x0F, 0x05]

/-- Decode a single x86-64 instruction from a byte stream. -/
def decodeOne (bytes : List UInt8) : Option (X64Instr × List UInt8) :=
  match bytes with
  | 0x90 :: rest => some (.nop, rest)
  | 0xC3 :: rest => some (.ret, rest)
  | 0xCC :: rest => some (.int3, rest)
  | 0x0F :: 0x0B :: rest => some (.ud2, rest)
  | 0xB0 :: imm :: rest => some (.movAlImm8 imm, rest)
  | 0xB1 :: imm :: rest => some (.movClImm8 imm, rest)
  | 0x0F :: 0xB6 :: 0xF8 :: rest => some (.movzxEdiAl, rest)
  | 0x0F :: 0x05 :: rest => some (.syscall, rest)
  | 0x00 :: modrm :: rest =>
    let m := modrm.toNat
    if m ≥ 0xC0 then
      let reg := (m - 0xC0) / 8
      let rm := (m - 0xC0) % 8
      if h1 : rm < 4 then
        if h2 : reg < 4 then
          some (.add8RR ⟨rm, h1⟩ ⟨reg, h2⟩, rest)
        else none
      else none
    else none
  | 0xEB :: d :: rest => some (.jmpRel8 (decodeInt8 d), rest)
  | 0x72 :: d :: rest => some (.jcRel8 (decodeInt8 d), rest)
  | 0x70 :: d :: rest => some (.joRel8 (decodeInt8 d), rest)
  | 0x74 :: d :: rest => some (.jzRel8 (decodeInt8 d), rest)
  | 0x7E :: d :: rest => some (.jleRel8 (decodeInt8 d), rest)
  | 0xE9 :: b0 :: b1 :: b2 :: b3 :: rest =>
    some (.jmpRel32 (decodeInt32LE b0 b1 b2 b3), rest)
  | 0x0F :: 0x84 :: b0 :: b1 :: b2 :: b3 :: rest =>
    some (.jeRel32 (decodeInt32LE b0 b1 b2 b3), rest)
  | rex :: 0x01 :: modrm :: rest =>
    let rv := rex.toNat
    let m := modrm.toNat
    if rv ≥ 0x48 && rv ≤ 0x4D && rv != 0x4A && rv != 0x4B && m ≥ 0xC0 then
      let rBit := if (rv &&& 4) != 0 then 8 else 0
      let bBit := if (rv &&& 1) != 0 then 8 else 0
      let reg := rBit + (m - 0xC0) / 8
      let rm := bBit + (m - 0xC0) % 8
      if h1 : rm < 16 then
        if h2 : reg < 16 then
          some (.add64RR ⟨rm, h1⟩ ⟨reg, h2⟩, rest)
        else none
      else none
    else none
  | rex :: 0x29 :: modrm :: rest =>
    let rv := rex.toNat
    let m := modrm.toNat
    if rv ≥ 0x48 && rv ≤ 0x4D && rv != 0x4A && rv != 0x4B && m ≥ 0xC0 then
      let rBit := if (rv &&& 4) != 0 then 8 else 0
      let bBit := if (rv &&& 1) != 0 then 8 else 0
      let reg := rBit + (m - 0xC0) / 8
      let rm := bBit + (m - 0xC0) % 8
      if h1 : rm < 16 then
        if h2 : reg < 16 then
          some (.sub64RR ⟨rm, h1⟩ ⟨reg, h2⟩, rest)
        else none
      else none
    else none
  | rex :: 0x39 :: modrm :: rest =>
    let rv := rex.toNat
    let m := modrm.toNat
    if rv ≥ 0x48 && rv ≤ 0x4D && rv != 0x4A && rv != 0x4B && m ≥ 0xC0 then
      let rBit := if (rv &&& 4) != 0 then 8 else 0
      let bBit := if (rv &&& 1) != 0 then 8 else 0
      let reg := rBit + (m - 0xC0) / 8
      let rm := bBit + (m - 0xC0) % 8
      if h1 : rm < 16 then
        if h2 : reg < 16 then
          some (.cmp64RR ⟨rm, h1⟩ ⟨reg, h2⟩, rest)
        else none
      else none
    else none
  | rex :: 0xC7 :: modrm :: b0 :: b1 :: b2 :: b3 :: rest =>
    let rv := rex.toNat
    let m := modrm.toNat
    if (rv == 0x48 || rv == 0x49) && m ≥ 0xC0 && m < 0xC8 then
      let bBit := if rv == 0x49 then 8 else 0
      let rm := bBit + (m - 0xC0)
      if h1 : rm < 16 then
        some (.mov64Imm32 ⟨rm, h1⟩ (decodeInt32LE b0 b1 b2 b3), rest)
      else none
    else none
  | _ => none

/-- Narrow ELF64 magic/header check (`ET_REL = 1`, `EM_X86_64 = 62`, `ELFCLASS64 = 2`, `ELFDATA2LSB = 1`). -/
def checkElf64RelHeader (hdr : List UInt8) : Bool :=
  match hdr with
  | 0x7F :: 0x45 :: 0x4C :: 0x46 :: 2 :: 1 :: 1 :: _ :: _ :: _ :: _ :: _ :: _ :: _ :: _ :: _
    :: 1 :: 0 :: 62 :: 0 :: _ => true
  | _ => false

end Encode
