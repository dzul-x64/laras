//! Human-Oriented Verified Assembly — M02 Static Checker & Evaluator (`no_std` + `alloc`).
//! Zero external dependencies (SES LSS-09).
#![no_std]

extern crate alloc;

pub mod borrow;
pub mod check;
pub mod eval;
pub mod types;
pub mod v3;
pub mod vcgen;

pub use check::{check_module, erase_contracts_and_ghost, SemError, SemErrorKind, TypedFn, TypedModule};
pub use eval::{eval_fn, eval_fn_erased, EvalResult};
pub use types::{in_range, FieldLayout, ResolvedType, StructLayout, TrapReason, TypeLayout, Val};
pub use vcgen::{generate_and_check_vcs, VcKind, VcObligation, VcReport, VcStatus};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{eval_checked_bin, eval_wrapping_bin};
    use laras_frontend::{BinOp, ScalarType};

    #[test]
    fn exhaustive_u8_checked_and_wrapping_65536_pairs() {
        let mut checked_ok = 0u64;
        let mut checked_traps = 0u64;
        for a in 0u16..=255 {
            for b in 0u16..=255 {
                let ai = a as i128;
                let bi = b as i128;

                // Checked add vs widened u16 oracle
                match eval_checked_bin(ScalarType::U8, BinOp::Add, ai, bi) {
                    Ok(Val::Int(ScalarType::U8, v)) => {
                        assert_eq!(v, (a + b) as i128);
                        checked_ok += 1;
                    }
                    Err(TrapReason::Overflow) => {
                        assert!(a + b >= 256);
                        checked_traps += 1;
                    }
                    other => panic!("unexpected add result: {:?}", other),
                }

                // Wrapping add/sub/mul
                assert_eq!(
                    eval_wrapping_bin(ScalarType::U8, "add", ai, bi),
                    Ok(Val::Int(ScalarType::U8, ((a + b) % 256) as i128))
                );
                assert_eq!(
                    eval_wrapping_bin(ScalarType::U8, "sub", ai, bi),
                    Ok(Val::Int(ScalarType::U8, ((a as i32 - b as i32).rem_euclid(256)) as i128))
                );
                assert_eq!(
                    eval_wrapping_bin(ScalarType::U8, "mul", ai, bi),
                    Ok(Val::Int(ScalarType::U8, (((a as u32) * (b as u32)) % 256) as i128))
                );
            }
        }
        assert_eq!(checked_ok, 32_896);
        assert_eq!(checked_traps, 32_640);
    }
}
