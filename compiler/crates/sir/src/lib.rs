//! Human-Oriented Verified Assembly — M03 Typed Semantic CFG IR (`no_std` + `alloc`).
//! Zero external dependencies (SES LSS-09).
#![no_std]

extern crate alloc;

pub mod eval;
pub mod ir;
pub mod lower;
pub mod v3_lower;
pub mod validate;

pub use eval::{eval_sir_fn, SirOutcome};
pub use ir::{format_sir_module, SirBlock, SirFn, SirInstr, SirModule, SirTerm};
pub use lower::{lower_fn, lower_module};
pub use validate::{validate_sir_fn, validate_sir_module, SirValError};

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::string::String;
    use alloc::vec;
    use laras_frontend::{parse_source, ScalarType};
    use laras_semantic::{check_module, TrapReason, Val};

    #[test]
    fn exhaustive_u8_sir_vs_source_65536_pairs() {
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
        let mut ok = 0u64;
        let mut traps = 0u64;
        for a in 0u16..=255 {
            for b in 0u16..=255 {
                let args = [
                    Val::Int(ScalarType::U8, a as i128),
                    Val::Int(ScalarType::U8, b as i128),
                ];
                match eval_sir_fn(&sm, "checked_add_u8", &args, 16) {
                    SirOutcome::Val(Val::Int(ScalarType::U8, v)) => {
                        assert_eq!(v, (a + b) as i128);
                        ok += 1;
                    }
                    SirOutcome::Trap(TrapReason::Overflow) => {
                        assert!(a + b >= 256);
                        traps += 1;
                    }
                    other => panic!("unexpected: {:?}", other),
                }
                assert_eq!(
                    eval_sir_fn(&sm, "wrap_add_u8", &args, 16),
                    SirOutcome::Val(Val::Int(ScalarType::U8, ((a + b) % 256) as i128))
                );
            }
        }
        assert_eq!(ok, 32_896);
        assert_eq!(traps, 32_640);
    }

    #[test]
    fn negative_cfg_validator_cases() {
        let bad_entry = SirFn {
            name: String::from("e"),
            params: vec![],
            ret_ty: ScalarType::Void,
            slot_types: vec![],
            stack_objs: vec![],
            entry: 9,
            blocks: vec![SirBlock {
                id: 0,
                instrs: vec![],
                term: SirTerm::Ret { val: None, orig: 1 },
            }],
        };
        assert_eq!(validate_sir_fn(&bad_entry), Err(SirValError::BadEntry(9)));

        let bad_target = SirFn {
            name: String::from("t"),
            params: vec![],
            ret_ty: ScalarType::Void,
            slot_types: vec![],
            stack_objs: vec![],
            entry: 0,
            blocks: vec![SirBlock {
                id: 0,
                instrs: vec![],
                term: SirTerm::Goto { target: 99, orig: 1 },
            }],
        };
        assert_eq!(
            validate_sir_fn(&bad_target),
            Err(SirValError::BadTarget(0, 99))
        );

        let uninit_join = SirFn {
            name: String::from("u"),
            params: vec![(0, ScalarType::Bool)],
            ret_ty: ScalarType::U8,
            slot_types: vec![(0, ScalarType::Bool), (1, ScalarType::U8)],
            stack_objs: vec![],
            entry: 0,
            blocks: vec![
                SirBlock {
                    id: 0,
                    instrs: vec![],
                    term: SirTerm::Branch {
                        cond: 0,
                        then_bb: 1,
                        else_bb: 2,
                        orig: 1,
                    },
                },
                SirBlock {
                    id: 1,
                    instrs: vec![SirInstr::ConstInt {
                        dst: 1,
                        ty: ScalarType::U8,
                        val: 42,
                        orig: 2,
                    }],
                    term: SirTerm::Goto { target: 2, orig: 3 },
                },
                SirBlock {
                    id: 2,
                    instrs: vec![],
                    term: SirTerm::Ret {
                        val: Some(1),
                        orig: 4,
                    },
                },
            ],
        };
        assert_eq!(
            validate_sir_fn(&uninit_join),
            Err(SirValError::UninitUse(2, 1))
        );

        let non_bool = SirFn {
            name: String::from("nb"),
            params: vec![(0, ScalarType::U8)],
            ret_ty: ScalarType::Void,
            slot_types: vec![(0, ScalarType::U8)],
            stack_objs: vec![],
            entry: 0,
            blocks: vec![
                SirBlock {
                    id: 0,
                    instrs: vec![],
                    term: SirTerm::Branch {
                        cond: 0,
                        then_bb: 1,
                        else_bb: 1,
                        orig: 1,
                    },
                },
                SirBlock {
                    id: 1,
                    instrs: vec![],
                    term: SirTerm::Ret { val: None, orig: 2 },
                },
            ],
        };
        assert!(matches!(
            validate_sir_fn(&non_bool),
            Err(SirValError::TypeMismatch(0, _))
        ));
    }
}
