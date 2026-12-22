#![no_std]
extern crate alloc;

pub mod linear;

#[cfg(test)]
mod tests {
    use super::linear::*;
    use alloc::vec;
    use laras_mir::ir::{MirBlock, MirFn, MirInstr, MirTerm};
    use laras_mir::isa::{PhysReg, RegWidth};

    fn high_pressure_fn() -> MirFn {
        MirFn {
            name: alloc::string::String::from("high_pressure"),
            params: vec![(0, RegWidth::W64, false), (1, RegWidth::W64, false)],
            ret_width: RegWidth::W64,
            ret_signed: false,
            ret_is_bool: false,
            stack_objs: vec![],
            entry: 0,
            blocks: vec![MirBlock {
                id: 0,
                instrs: vec![
                    MirInstr::Add {
                        dst: 2,
                        lhs: 0,
                        rhs: 1,
                        w: RegWidth::W64,
                        is_signed: true,
                        must_consume_flags: false,
                        orig: 1,
                    },
                    MirInstr::Add {
                        dst: 3,
                        lhs: 2,
                        rhs: 0,
                        w: RegWidth::W64,
                        is_signed: true,
                        must_consume_flags: false,
                        orig: 2,
                    },
                    MirInstr::Add {
                        dst: 4,
                        lhs: 3,
                        rhs: 1,
                        w: RegWidth::W64,
                        is_signed: true,
                        must_consume_flags: false,
                        orig: 3,
                    },
                ],
                term: MirTerm::Ret {
                    src: Some(4),
                    w: RegWidth::W64,
                    orig: 4,
                },
            }],
        }
    }

    #[test]
    fn high_pressure_spills_and_rejects_no_spill() {
        let f = high_pressure_fn();
        let cfg_spill = AllocConfig {
            pool: vec![PhysReg::Rdi, PhysReg::Rsi],
            allow_spill: true,
            require_fixed_abi: true,
        };
        let res = alloc_fn(&cfg_spill, &f).expect("spill allocation should succeed");
        assert!(res.spill_slots > 0);
        assert!(res.spill_traffic > 0);
        assert_eq!(res.frame_size % 16, 0);
        validate_alloc(&cfg_spill, &f, &res).expect("spilled alloc must validate");

        let cfg_no_spill = AllocConfig {
            pool: vec![PhysReg::Rdi, PhysReg::Rsi],
            allow_spill: false,
            require_fixed_abi: true,
        };
        let err = alloc_fn(&cfg_no_spill, &f).expect_err("no-spill must reject pressure");
        assert!(matches!(err, RegallocError::SpillForbidden(_)));
    }

    #[test]
    fn frame_alignment_and_low32_zero_extend() {
        for slots in 0..=32 {
            assert_eq!(align_frame_16(slots) % 16, 0);
        }
        assert_eq!(write_low32(0xFFFF_FFFF_1234_5678, 0x0000_002A), 0x2A);
        assert_eq!(write_low32(0xFFFF_FFFF_FFFF_FFFF, 0x1_0000_0005), 0x5);
    }

    #[test]
    fn high8_and_call_boundary_and_conflict_checks() {
        assert_eq!(
            check_high8_alloc(0, PhysReg::Rax, true),
            Err(RegallocError::IllegalHigh8(0, PhysReg::Rax, true))
        );
        assert_eq!(
            check_high8_alloc(0, PhysReg::R8, false),
            Err(RegallocError::IllegalHigh8(0, PhysReg::R8, false))
        );
        assert_eq!(check_high8_alloc(0, PhysReg::Rax, false), Ok(()));

        assert_eq!(
            check_call_boundary(&[0], &[(0, Loc::Phys(PhysReg::Rax))]),
            Err(RegallocError::CallBoundaryClobber(0, PhysReg::Rax))
        );
        assert_eq!(
            check_call_boundary(&[0], &[(0, Loc::Phys(PhysReg::Rbx))]),
            Ok(())
        );
        assert_eq!(check_call_boundary(&[0], &[(0, Loc::Spill(0))]), Ok(()));

        let bad = AllocResult {
            assignments: vec![(0, Loc::Phys(PhysReg::Rdi)), (1, Loc::Phys(PhysReg::Rdi))],
            live_ranges: vec![
                LiveRange {
                    vreg: 0,
                    start: 0,
                    finish: 2,
                },
                LiveRange {
                    vreg: 1,
                    start: 1,
                    finish: 3,
                },
            ],
            spill_slots: 0,
            frame_size: 0,
            spill_traffic: 0,
            abi_traffic: 0,
        };
        assert_eq!(
            validate_alloc(&AllocConfig::default(), &high_pressure_fn(), &bad),
            Err(RegallocError::Conflict(0, 1, PhysReg::Rdi))
        );
    }

    #[test]
    fn validator_rejects_spill_when_forbidden() {
        let f = high_pressure_fn();
        let cfg_spill = AllocConfig {
            pool: vec![PhysReg::Rdi, PhysReg::Rsi],
            allow_spill: true,
            require_fixed_abi: true,
        };
        let res = alloc_fn(&cfg_spill, &f).unwrap();
        let cfg_no_spill = AllocConfig {
            pool: vec![PhysReg::Rdi, PhysReg::Rsi],
            allow_spill: false,
            require_fixed_abi: true,
        };
        assert!(matches!(
            validate_alloc(&cfg_no_spill, &f, &res),
            Err(RegallocError::SpillForbidden(_))
        ));
    }

    #[test]
    fn fixed_abi_param_enforcement() {
        let f = high_pressure_fn();
        let cfg_on = AllocConfig {
            require_fixed_abi: true,
            ..AllocConfig::default()
        };
        assert_eq!(
            check_fixed_abi(&cfg_on, &f, &[(0, Loc::Phys(PhysReg::Rdi)), (1, Loc::Phys(PhysReg::Rsi))]),
            Ok(())
        );
        assert_eq!(
            check_fixed_abi(&cfg_on, &f, &[(0, Loc::Phys(PhysReg::Rax)), (1, Loc::Phys(PhysReg::Rsi))]),
            Err(RegallocError::BadAbiParam(0, PhysReg::Rdi, Loc::Phys(PhysReg::Rax)))
        );
        // F03: validate_alloc must reject bad ABI param directly.
        let mut bad_abi_res = alloc_fn(&cfg_on, &f).unwrap();
        if let Some(entry) = bad_abi_res.assignments.iter_mut().find(|(v, _)| *v == 0) {
            entry.1 = Loc::Phys(PhysReg::Rax);
        }
        assert_eq!(
            validate_alloc(&cfg_on, &f, &bad_abi_res),
            Err(RegallocError::BadAbiParam(0, PhysReg::Rdi, Loc::Phys(PhysReg::Rax)))
        );
        // F03: >6 params must fail explicitly instead of silently truncating via zip.
        let mut f7 = f.clone();
        f7.params = (0..7).map(|i| (i, laras_mir::isa::RegWidth::W64, false)).collect();
        let assigns7: alloc::vec::Vec<_> = (0..7).map(|i| (i, Loc::Phys(PhysReg::Rdi))).collect();
        assert!(matches!(
            check_fixed_abi(&cfg_on, &f7, &assigns7),
            Err(RegallocError::BadAbiParam(_, _, _)) | Err(RegallocError::UnsupportedExtraParam(6, 6))
        ));
        let assigns7_ok6 = vec![
            (0, Loc::Phys(PhysReg::Rdi)),
            (1, Loc::Phys(PhysReg::Rsi)),
            (2, Loc::Phys(PhysReg::Rdx)),
            (3, Loc::Phys(PhysReg::Rcx)),
            (4, Loc::Phys(PhysReg::R8)),
            (5, Loc::Phys(PhysReg::R9)),
            (6, Loc::Spill(0)),
        ];
        assert_eq!(
            check_fixed_abi(&cfg_on, &f7, &assigns7_ok6),
            Err(RegallocError::UnsupportedExtraParam(6, 6))
        );
        let cfg_off = AllocConfig {
            require_fixed_abi: false,
            ..AllocConfig::default()
        };
        assert_eq!(
            check_fixed_abi(&cfg_off, &f, &[(0, Loc::Phys(PhysReg::Rax)), (1, Loc::Phys(PhysReg::Rsi))]),
            Ok(())
        );
    }
}
