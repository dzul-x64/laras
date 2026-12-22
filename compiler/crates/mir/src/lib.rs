//! Human-Oriented Verified Assembly — M04 Machine IR (`no_std` + `alloc`).
//! Zero external dependencies (SES LSS-09).
#![no_std]

extern crate alloc;

pub mod eval;
pub mod ir;
pub mod isa;
pub mod lower;
pub mod validate;

pub use eval::eval_mir_fn;
pub use ir::{format_mir_module, MirBlock, MirFn, MirInstr, MirModule, MirTerm};
pub use isa::{is_legal_view, views_overlap, CondCode, Flags, IsaFeature, PhysReg, RegView, RegWidth, BASELINE64};
pub use lower::{lower_sir_fn_to_mir, lower_sir_module_to_mir};
pub use validate::{validate_mir_fn, validate_mir_module, MirValError};

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;
    use alloc::vec;
    use laras_frontend::{parse_source, ScalarType};
    use laras_semantic::{check_module, TrapReason, Val};
    use laras_sir::{lower_module, validate_sir_module, SirOutcome};

    #[test]
    fn exhaustive_u8_mir_vs_source_65536_pairs() {
        let src = "\
pub fn checked_add_u8(a: u8, b: u8) -> u8:
    return a + b

pub fn wrap_add_u8(a: u8, b: u8) -> u8:
    return wrapping.add(a, b)
";
        let ast = parse_source(src).expect("parse");
        let tm = check_module(&ast).expect("check");
        let sm = lower_module(&tm);
        validate_sir_module(&sm).expect("validate sir");
        let mm = lower_sir_module_to_mir(&sm).expect("lower mir");
        validate_mir_module(BASELINE64, &mm).expect("validate mir");

        let mut ok = 0u64;
        let mut traps = 0u64;
        for a in 0i128..=255 {
            for b in 0i128..=255 {
                match eval_mir_fn(&mm, "checked_add_u8", &[a, b], 16) {
                    SirOutcome::Val(Val::Int(_, v)) => {
                        assert_eq!(v, a + b);
                        ok += 1;
                    }
                    SirOutcome::Trap(TrapReason::Overflow) => {
                        assert!(a + b >= 256);
                        traps += 1;
                    }
                    other => panic!("unexpected: {:?}", other),
                }
                assert_eq!(
                    eval_mir_fn(&mm, "wrap_add_u8", &[a, b], 16),
                    SirOutcome::Val(Val::Int(ScalarType::I64, (a + b) % 256))
                );
            }
        }
        assert_eq!(ok, 32_896);
        assert_eq!(traps, 32_640);
    }

    #[test]
    fn negative_mir_validator_and_view_rules() {
        assert!(!is_legal_view(PhysReg::Rax, RegView::High8, true));
        assert!(!is_legal_view(PhysReg::R8, RegView::High8, false));
        assert!(is_legal_view(PhysReg::Rax, RegView::High8, false));
        assert!(views_overlap(PhysReg::Rax, RegView::Low32, PhysReg::Rax, RegView::High8));

        let avx2 = MirFn {
            name: String::from("avx2"),
            params: vec![],
            ret_width: RegWidth::W64,
            ret_is_bool: false,
            ret_signed: false,
            stack_objs: vec![],
            entry: 0,
            blocks: vec![MirBlock {
                id: 0,
                instrs: vec![MirInstr::Avx2Vadd {
                    dst: 0,
                    lhs: 1,
                    rhs: 2,
                    orig: 1,
                }],
                term: MirTerm::Ret {
                    src: None,
                    w: RegWidth::W64,
                    orig: 2,
                },
            }],
        };
        assert_eq!(
            validate_mir_fn(BASELINE64, &avx2),
            Err(MirValError::UnsupportedFeature(0, IsaFeature::Avx2))
        );

        let stale = MirFn {
            name: String::from("stale"),
            params: vec![],
            ret_width: RegWidth::W64,
            ret_is_bool: false,
            ret_signed: false,
            stack_objs: vec![],
            entry: 0,
            blocks: vec![
                MirBlock {
                    id: 0,
                    instrs: vec![],
                    term: MirTerm::Jcc {
                        cc: CondCode::Carry,
                        then_bb: 1,
                        else_bb: 1,
                        orig: 1,
                    },
                },
                MirBlock {
                    id: 1,
                    instrs: vec![],
                    term: MirTerm::Ret {
                        src: None,
                        w: RegWidth::W64,
                        orig: 2,
                    },
                },
            ],
        };
        assert_eq!(validate_mir_fn(BASELINE64, &stale), Err(MirValError::StaleFlag(0)));

        let clobber = MirFn {
            name: String::from("clobber"),
            params: vec![(0, RegWidth::W8, false), (1, RegWidth::W8, false)],
            ret_width: RegWidth::W8,
            ret_is_bool: false,
            ret_signed: false,
            stack_objs: vec![],
            entry: 0,
            blocks: vec![
                MirBlock {
                    id: 0,
                    instrs: vec![
                        MirInstr::Add {
                            dst: 2,
                            lhs: 0,
                            rhs: 1,
                            w: RegWidth::W8,
                            is_signed: false,
                            must_consume_flags: true,
                            orig: 1,
                        },
                        MirInstr::Add {
                            dst: 3,
                            lhs: 0,
                            rhs: 1,
                            w: RegWidth::W8,
                            is_signed: false,
                            must_consume_flags: false,
                            orig: 2,
                        },
                    ],
                    term: MirTerm::Jcc {
                        cc: CondCode::Carry,
                        then_bb: 1,
                        else_bb: 1,
                        orig: 3,
                    },
                },
                MirBlock {
                    id: 1,
                    instrs: vec![],
                    term: MirTerm::Ret {
                        src: None,
                        w: RegWidth::W8,
                        orig: 4,
                    },
                },
            ],
        };
        assert_eq!(validate_mir_fn(BASELINE64, &clobber), Err(MirValError::FlagClobber(0)));
    }

    #[test]
    fn a3_exhaustive_u8_and_i8_all_65536_pairs() {
        use crate::isa::{eval_add_flags, eval_imul_flags, eval_sub_flags, wrap_s};
        // Exhaustive u8 (65,536 pairs each): checked add, sub, mul, wrapping add.
        for a in 0u16..=255 {
            for b in 0u16..=255 {
                let (add_r, add_fl) = eval_add_flags(RegWidth::W8, a as i128, b as i128);
                let math_add = (a as i128) + (b as i128);
                assert_eq!(add_r, math_add.rem_euclid(256));
                assert_eq!(add_fl.cf, math_add > 255);

                let (sub_r, sub_fl) = eval_sub_flags(RegWidth::W8, a as i128, b as i128);
                let math_sub = (a as i128) - (b as i128);
                assert_eq!(sub_r, math_sub.rem_euclid(256));
                assert_eq!(sub_fl.cf, math_sub < 0);

                let (mul_r, mul_fl) = eval_imul_flags(RegWidth::W8, a as i128, b as i128, false);
                let math_mul = (a as i128) * (b as i128);
                assert_eq!(mul_r, math_mul.rem_euclid(256));
                assert_eq!(mul_fl.cf, math_mul > 255);
                assert_eq!(mul_fl.of, math_mul > 255);
            }
        }
        // Exhaustive i8 (65,536 pairs each): checked add, sub, mul.
        for a in -128i16..=127 {
            for b in -128i16..=127 {
                let (add_r, add_fl) = eval_add_flags(RegWidth::W8, a as i128, b as i128);
                let math_add = (a as i128) + (b as i128);
                assert_eq!(wrap_s(RegWidth::W8, add_r), wrap_s(RegWidth::W8, math_add));
                assert_eq!(add_fl.of, !(-128..=127).contains(&math_add));

                let (sub_r, sub_fl) = eval_sub_flags(RegWidth::W8, a as i128, b as i128);
                let math_sub = (a as i128) - (b as i128);
                assert_eq!(wrap_s(RegWidth::W8, sub_r), wrap_s(RegWidth::W8, math_sub));
                assert_eq!(sub_fl.of, !(-128..=127).contains(&math_sub));

                let (mul_r, mul_fl) = eval_imul_flags(RegWidth::W8, a as i128, b as i128, true);
                let math_mul = (a as i128) * (b as i128);
                assert_eq!(wrap_s(RegWidth::W8, mul_r), wrap_s(RegWidth::W8, math_mul));
                assert_eq!(mul_fl.of, !(-128..=127).contains(&math_mul));
                assert_eq!(mul_fl.cf, !(-128..=127).contains(&math_mul));
            }
        }
    }
}
