#![no_std]
extern crate alloc;

pub mod elf;
pub mod target;
pub mod x64;

#[cfg(test)]
mod tests {
    use super::elf::*;
    use super::x64::*;
    use alloc::vec;

    #[test]
    fn exhaustive_add8_and_add64_roundtrip() {
        for dst in 0..4u8 {
            for src in 0..4u8 {
                let ins = X64Instr::Add8RR { dst, src };
                let bytes = encode_one(ins).expect("valid add8");
                assert_eq!(decode_one(&bytes), Some((ins, &[][..])));
            }
        }
        for dst in 0..16u8 {
            for src in 0..16u8 {
                let ins = X64Instr::Add64RR { dst, src };
                let bytes = encode_one(ins).expect("valid add64");
                assert_eq!(decode_one(&bytes), Some((ins, &[][..])));
            }
        }
    }

    #[test]
    fn boundary_displacements_and_trap_vs_int3() {
        assert_eq!(encode_one(X64Instr::Ud2).unwrap(), vec![0x0F, 0x0B]);
        assert_eq!(encode_one(X64Instr::Int3).unwrap(), vec![0xCC]);
        assert_ne!(encode_one(X64Instr::Ud2).unwrap(), encode_one(X64Instr::Int3).unwrap());

        for d in [-128i64, -1, 0, 1, 127] {
            let ins = X64Instr::JcRel8(d);
            let bytes = encode_one(ins).unwrap();
            assert_eq!(decode_one(&bytes), Some((ins, &[][..])));
        }
        assert_eq!(encode_one(X64Instr::JmpRel8(-129)), Err(EncodeError::Rel8OutOfRange(-129)));
        assert_eq!(encode_one(X64Instr::JmpRel8(128)), Err(EncodeError::Rel8OutOfRange(128)));

        for d in [-2147483648i64, -123456, 0, 42, 2147483647] {
            let ins = X64Instr::JeRel32(d);
            let bytes = encode_one(ins).unwrap();
            assert_eq!(decode_one(&bytes), Some((ins, &[][..])));
        }
        assert_eq!(
            encode_one(X64Instr::JmpRel32(2147483648)),
            Err(EncodeError::Rel32OutOfRange(2147483648))
        );
        assert_eq!(
            encode_one(X64Instr::Mov64Imm32 { dst: 0, imm: 2147483648 }),
            Err(EncodeError::Imm32OutOfRange(2147483648))
        );
    }

    #[test]
    fn elf64_rel_emit_validate_and_reject_corrupt_machine() {
        let seq = [
            X64Instr::Add8RR { dst: 0, src: 1 }, // add al, cl
            X64Instr::JcRel8(1),                 // jc +1 (skip ret)
            X64Instr::Ret,                       // ret
            X64Instr::Ud2,                       // ud2
        ];
        let text = encode_seq(&seq).unwrap();
        assert_eq!(decode_seq(&text), Some(seq.to_vec()));

        let obj = emit_elf64_rel(&text, "checked_add_u8");
        validate_elf64_rel(&obj).expect("emitted ELF64 .o must validate");

        let mut bad = obj.clone();
        bad[18] = 3; // EM_386 instead of EM_X86_64
        assert_eq!(validate_elf64_rel(&bad), Err(ElfError::BadMachine(3)));
    }

    #[test]
    fn runnable_wrapper_instrs_roundtrip() {
        let seq = [
            X64Instr::MovAlImm8(120),
            X64Instr::MovClImm8(5),
            X64Instr::Add8RR { dst: 0, src: 1 },
            X64Instr::JcRel8(12),
            X64Instr::MovzxEdiAl,
            X64Instr::Mov64Imm32 { dst: 0, imm: 60 },
            X64Instr::Syscall,
            X64Instr::Ud2,
        ];
        let bytes = encode_seq(&seq).unwrap();
        assert_eq!(decode_seq(&bytes), Some(seq.to_vec()));
    }

    #[test]
    fn a3_width_signedness_instrs_roundtrip() {
        let seq = [
            X64Instr::Movsx64Al,
            X64Instr::Movzx64Ax,
            X64Instr::Movsx64Ax,
            X64Instr::Mov32Eax,
            X64Instr::Movsxd64Eax,
            X64Instr::Add16AxCx,
            X64Instr::Sub16AxCx,
            X64Instr::Add32EaxEcx,
            X64Instr::Sub32EaxEcx,
            X64Instr::Mul8Cl,
            X64Instr::Imul8Cl,
            X64Instr::Mul16Cx,
            X64Instr::Imul16Cx,
            X64Instr::Mul32Ecx,
            X64Instr::Imul32Ecx,
            X64Instr::Mul64Rcx,
            X64Instr::Imul64Rcx,
        ];
        for ins in seq {
            let bytes = encode_one(ins).unwrap();
            assert_eq!(decode_one(&bytes), Some((ins, &[][..])), "roundtrip failed for {:?}", ins);
        }
        let all = encode_seq(&seq).unwrap();
        assert_eq!(decode_seq(&all), Some(seq.to_vec()));
    }
}
