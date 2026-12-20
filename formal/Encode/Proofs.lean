/-
  M06 / PO-07–08: Machine-checked theorems for decode-after-encode round-trip,
  boundary displacement rejection, and distinct trap (`ud2`) vs breakpoint (`int3`).
-/
import Encode.X64

namespace Encode

theorem decode_encode_nop :
    (encodeOne .nop).toOption.bind decodeOne = some (.nop, []) := rfl

theorem decode_encode_ret :
    (encodeOne .ret).toOption.bind decodeOne = some (.ret, []) := rfl

theorem decode_encode_ud2 :
    (encodeOne .ud2).toOption.bind decodeOne = some (.ud2, []) := rfl

theorem decode_encode_int3 :
    (encodeOne .int3).toOption.bind decodeOne = some (.int3, []) := rfl

theorem ud2_ne_int3_bytes : encodeOne .ud2 ≠ encodeOne .int3 := by
  intro h; cases h

theorem decode_encode_add8_all (dst src : Fin 4) :
    (encodeOne (.add8RR dst src)).toOption.bind decodeOne = some (.add8RR dst src, []) := by
  have hd : dst.val < 4 := dst.isLt
  have hs : src.val < 4 := src.isLt
  unfold encodeOne Except.toOption Option.bind decodeOne modrmRegReg
  dsimp only
  have hm : (UInt8.ofNat (0xC0 + (src.val % 8) * 8 + (dst.val % 8))).toNat =
      0xC0 + src.val * 8 + dst.val := by
    simp [UInt8.toNat_ofNat]; omega
  have hge : (UInt8.ofNat (0xC0 + (src.val % 8) * 8 + (dst.val % 8))).toNat ≥ 0xC0 := by omega
  have hreg : ((UInt8.ofNat (0xC0 + (src.val % 8) * 8 + (dst.val % 8))).toNat - 0xC0) / 8 = src.val := by omega
  have hrm : ((UInt8.ofNat (0xC0 + (src.val % 8) * 8 + (dst.val % 8))).toNat - 0xC0) % 8 = dst.val := by omega
  simp only [hge, hreg, hrm, hd, hs, ite_true, dite_true]

theorem decode_encode_add64_witness_r15_r8 :
    (encodeOne (.add64RR ⟨15, by decide⟩ ⟨8, by decide⟩)).toOption.bind decodeOne =
      some (.add64RR ⟨15, by decide⟩ ⟨8, by decide⟩, []) := by
  simp [encodeOne, Except.toOption, Option.bind, decodeOne, rexW, modrmRegReg]

theorem decode_encode_add64_witness_rax_rdi :
    (encodeOne (.add64RR ⟨0, by decide⟩ ⟨7, by decide⟩)).toOption.bind decodeOne =
      some (.add64RR ⟨0, by decide⟩ ⟨7, by decide⟩, []) := by
  simp [encodeOne, Except.toOption, Option.bind, decodeOne, rexW, modrmRegReg]

theorem decode_encode_mov64_imm32_witness :
    (encodeOne (.mov64Imm32 ⟨0, by decide⟩ 42)).toOption.bind decodeOne =
      some (.mov64Imm32 ⟨0, by decide⟩ 42, []) := by
  simp [encodeOne, Except.toOption, Option.bind, decodeOne, isInt32, rexW, modrmRegReg,
        encodeInt32LE, decodeInt32LE]

theorem decode_encode_mov64_imm32_neg :
    (encodeOne (.mov64Imm32 ⟨15, by decide⟩ (-123456))).toOption.bind decodeOne =
      some (.mov64Imm32 ⟨15, by decide⟩ (-123456), []) := by
  simp [encodeOne, Except.toOption, Option.bind, decodeOne, isInt32, rexW, modrmRegReg,
        encodeInt32LE, decodeInt32LE]

theorem rel8_min_ok :
    (encodeOne (.jmpRel8 (-128))).toOption.bind decodeOne = some (.jmpRel8 (-128), []) := rfl

theorem rel8_max_ok :
    (encodeOne (.jmpRel8 127)).toOption.bind decodeOne = some (.jmpRel8 127, []) := rfl

theorem rel8_below_min_rejected :
    encodeOne (.jmpRel8 (-129)) = .error (.rel8OutOfRange (-129)) := rfl

theorem rel8_above_max_rejected :
    encodeOne (.jmpRel8 128) = .error (.rel8OutOfRange 128) := rfl

theorem rel32_min_ok :
    (encodeOne (.jeRel32 (-2147483648))).toOption.bind decodeOne =
      some (.jeRel32 (-2147483648), []) := by
  simp [encodeOne, Except.toOption, Option.bind, decodeOne, isInt32, encodeInt32LE, decodeInt32LE]

theorem rel32_max_ok :
    (encodeOne (.jeRel32 2147483647)).toOption.bind decodeOne =
      some (.jeRel32 2147483647, []) := by
  simp [encodeOne, Except.toOption, Option.bind, decodeOne, isInt32, encodeInt32LE, decodeInt32LE]

theorem rel32_above_max_rejected :
    encodeOne (.jmpRel32 2147483648) = .error (.rel32OutOfRange 2147483648) := rfl

theorem imm32_above_max_rejected :
    encodeOne (.mov64Imm32 ⟨0, by decide⟩ 2147483648) =
      .error (.imm32OutOfRange 2147483648) := rfl

theorem rel32_below_min_rejected :
    encodeOne (.jmpRel32 (-2147483649)) = .error (.rel32OutOfRange (-2147483649)) := rfl

theorem imm32_below_min_rejected :
    encodeOne (.mov64Imm32 ⟨0, by decide⟩ (-2147483649)) =
      .error (.imm32OutOfRange (-2147483649)) := rfl

theorem decode_encode_movAlImm8 (imm : UInt8) :
    (encodeOne (.movAlImm8 imm)).toOption.bind decodeOne = some (.movAlImm8 imm, []) := rfl

theorem decode_encode_movClImm8 (imm : UInt8) :
    (encodeOne (.movClImm8 imm)).toOption.bind decodeOne = some (.movClImm8 imm, []) := rfl

theorem decode_encode_movzxEdiAl :
    (encodeOne .movzxEdiAl).toOption.bind decodeOne = some (.movzxEdiAl, []) := rfl

theorem decode_encode_syscall :
    (encodeOne .syscall).toOption.bind decodeOne = some (.syscall, []) := rfl

/-- Universal decode-after-encode theorem for all 256 `add64RR` register pairs. -/
theorem decode_encode_add64_all (dst src : Fin 16) :
    (encodeOne (.add64RR dst src)).toOption.bind decodeOne = some (.add64RR dst src, []) := by
  have hd : dst.val < 16 := dst.isLt
  have hs : src.val < 16 := src.isLt
  have hm : (modrmRegReg src.val dst.val).toNat = 0xC0 + (src.val % 8) * 8 + (dst.val % 8) := by
    unfold modrmRegReg
    simp [UInt8.toNat_ofNat]
    omega
  by_cases hs8 : src.val ≥ 8 <;> by_cases hd8 : dst.val ≥ 8
  · have hrex : rexW src.val dst.val = 0x4D := by
      simp [rexW, hs8, hd8]
    unfold encodeOne
    dsimp only
    rw [hrex]
    simp only [Except.toOption, Option.bind, decodeOne]
    have hge : (modrmRegReg src.val dst.val).toNat ≥ 0xC0 := by omega
    have h1 : 8 + ((modrmRegReg src.val dst.val).toNat - 0xC0) % 8 = dst.val := by omega
    have h2 : 8 + ((modrmRegReg src.val dst.val).toNat - 0xC0) / 8 = src.val := by omega
    simp [show (0x4D : UInt8).toNat = 0x4D from rfl, hge, h1, h2, hd, hs]
  · have hrex : rexW src.val dst.val = 0x4C := by
      simp [rexW, hs8, hd8]
    unfold encodeOne
    dsimp only
    rw [hrex]
    simp only [Except.toOption, Option.bind, decodeOne]
    have hge : (modrmRegReg src.val dst.val).toNat ≥ 0xC0 := by omega
    have h1 : 0 + ((modrmRegReg src.val dst.val).toNat - 0xC0) % 8 = dst.val := by omega
    have h2 : 8 + ((modrmRegReg src.val dst.val).toNat - 0xC0) / 8 = src.val := by omega
    simp [show (0x4C : UInt8).toNat = 0x4C from rfl, hge, h1, h2, hd, hs]
  · have hrex : rexW src.val dst.val = 0x49 := by
      simp [rexW, hs8, hd8]
    unfold encodeOne
    dsimp only
    rw [hrex]
    simp only [Except.toOption, Option.bind, decodeOne]
    have hge : (modrmRegReg src.val dst.val).toNat ≥ 0xC0 := by omega
    have h1 : 8 + ((modrmRegReg src.val dst.val).toNat - 0xC0) % 8 = dst.val := by omega
    have h2 : 0 + ((modrmRegReg src.val dst.val).toNat - 0xC0) / 8 = src.val := by omega
    simp [show (0x49 : UInt8).toNat = 0x49 from rfl, hge, h1, h2, hd, hs]
  · have hrex : rexW src.val dst.val = 0x48 := by
      simp [rexW, hs8, hd8]
    unfold encodeOne
    dsimp only
    rw [hrex]
    simp only [Except.toOption, Option.bind, decodeOne]
    have hge : (modrmRegReg src.val dst.val).toNat ≥ 0xC0 := by omega
    have h1 : 0 + ((modrmRegReg src.val dst.val).toNat - 0xC0) % 8 = dst.val := by omega
    have h2 : 0 + ((modrmRegReg src.val dst.val).toNat - 0xC0) / 8 = src.val := by omega
    simp [show (0x48 : UInt8).toNat = 0x48 from rfl, hge, h1, h2, hd, hs]

theorem elf64_rel_header_valid :
    checkElf64RelHeader
      [0x7F, 0x45, 0x4C, 0x46, 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 62, 0] = true := rfl

theorem elf64_rel_bad_machine_rejected :
    checkElf64RelHeader
      [0x7F, 0x45, 0x4C, 0x46, 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 3, 0] = false := rfl

theorem decodeInt8_encodeInt8_range (x : Int) (hlo : -128 ≤ x) (hhi : x ≤ 127) :
    decodeInt8 (encodeInt8 x) = x := by
  unfold decodeInt8 encodeInt8
  dsimp only
  by_cases hneg : x < 0
  · have hm : (((x % 256) + 256) % 256).toNat = (x + 256).toNat := by omega
    simp; omega
  · have hm : (((x % 256) + 256) % 256).toNat = x.toNat := by omega
    simp; omega

theorem decode_encode_jzRel8 (d : Int) (hlo : -128 ≤ d) (hhi : d ≤ 127) :
    (encodeOne (.jzRel8 d)).toOption.bind decodeOne = some (.jzRel8 d, []) := by
  have his : isInt8 d = true := by simp [isInt8, hlo, hhi]
  simp [encodeOne, his, Except.toOption, Option.bind, decodeOne, decodeInt8_encodeInt8_range d hlo hhi]

theorem decode_encode_jleRel8 (d : Int) (hlo : -128 ≤ d) (hhi : d ≤ 127) :
    (encodeOne (.jleRel8 d)).toOption.bind decodeOne = some (.jleRel8 d, []) := by
  have his : isInt8 d = true := by simp [isInt8, hlo, hhi]
  simp [encodeOne, his, Except.toOption, Option.bind, decodeOne, decodeInt8_encodeInt8_range d hlo hhi]

theorem decode_encode_sub64_witness :
    (encodeOne (.sub64RR ⟨0, by decide⟩ ⟨1, by decide⟩)).toOption.bind decodeOne =
      some (.sub64RR ⟨0, by decide⟩ ⟨1, by decide⟩, []) := by
  simp [encodeOne, Except.toOption, Option.bind, decodeOne, rexW, modrmRegReg]

theorem decode_encode_cmp64_witness :
    (encodeOne (.cmp64RR ⟨1, by decide⟩ ⟨7, by decide⟩)).toOption.bind decodeOne =
      some (.cmp64RR ⟨1, by decide⟩ ⟨7, by decide⟩, []) := by
  simp [encodeOne, Except.toOption, Option.bind, decodeOne, rexW, modrmRegReg]

end Encode
