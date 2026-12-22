use alloc::format;
use alloc::vec::Vec;

use laras_frontend::ScalarType;
use laras_semantic::{TrapReason, Val};
use laras_sir::SirOutcome;

use crate::ir::{MirInstr, MirModule, MirTerm, VReg};
use crate::isa::{eval_add_flags, eval_cond, eval_imul_flags, eval_sub_flags, wrap_s, wrap_u, Flags};

type VRegEnv = Vec<(VReg, i128)>;

fn get_reg(env: &VRegEnv, r: VReg) -> Option<i128> {
    env.iter().rev().find(|(k, _)| *k == r).map(|(_, v)| *v)
}

fn set_reg(env: &mut VRegEnv, r: VReg, val: i128) {
    if let Some((_, slot)) = env.iter_mut().rev().find(|(k, _)| *k == r) {
        *slot = val;
    } else {
        env.push((r, val));
    }
}

pub fn eval_mir_fn(m: &MirModule, fn_name: &str, args: &[i128], fuel: usize) -> SirOutcome {
    let Some(f) = m.fns.iter().find(|f| f.name == fn_name) else {
        return SirOutcome::Fault(format!("unknown mir fn '{}'", fn_name));
    };
    if f.params.len() != args.len() {
        return SirOutcome::Fault(format!("arity mismatch"));
    }
    let mut regs = Vec::with_capacity(args.len());
    for ((v, w, _), a) in f.params.iter().zip(args.iter()) {
        regs.push((*v, wrap_u(*w, *a)));
    }
    let mut flags = Flags::default();
    let mut bb = f.entry;
    let mut pc = 0usize;

    for _ in 0..fuel {
        let Some(blk) = f.find_block(bb) else {
            return SirOutcome::Fault(format!("missing bb{}", bb));
        };
        if pc < blk.instrs.len() {
            let instr = &blk.instrs[pc];
            pc += 1;
            match instr {
                MirInstr::MovImm { dst, w, val, .. } => {
                    set_reg(&mut regs, *dst, wrap_u(*w, *val));
                }
                MirInstr::Mov { dst, src, w, .. } => {
                    let Some(v) = get_reg(&regs, *src) else {
                        return SirOutcome::Fault(format!("undef v{}", src));
                    };
                    set_reg(&mut regs, *dst, wrap_u(*w, v));
                }
                MirInstr::Add {
                    dst, lhs, rhs, w, ..
                } => match (get_reg(&regs, *lhs), get_reg(&regs, *rhs)) {
                    (Some(a), Some(b)) => {
                        let (res, fl) = eval_add_flags(*w, a, b);
                        set_reg(&mut regs, *dst, res);
                        flags = fl;
                    }
                    _ => return SirOutcome::Fault(format!("undef add operand")),
                },
                MirInstr::Sub {
                    dst, lhs, rhs, w, ..
                } => match (get_reg(&regs, *lhs), get_reg(&regs, *rhs)) {
                    (Some(a), Some(b)) => {
                        let (res, fl) = eval_sub_flags(*w, a, b);
                        set_reg(&mut regs, *dst, res);
                        flags = fl;
                    }
                    _ => return SirOutcome::Fault(format!("undef sub operand")),
                },
                MirInstr::Imul {
                    dst,
                    lhs,
                    rhs,
                    w,
                    is_signed,
                    ..
                } => match (get_reg(&regs, *lhs), get_reg(&regs, *rhs)) {
                    (Some(a), Some(b)) => {
                        let (res, fl) = eval_imul_flags(*w, a, b, *is_signed);
                        set_reg(&mut regs, *dst, res);
                        flags = fl;
                    }
                    _ => return SirOutcome::Fault(format!("undef imul operand")),
                },
                MirInstr::Rem {
                    dst,
                    lhs,
                    rhs,
                    w,
                    is_signed,
                    ..
                } => match (get_reg(&regs, *lhs), get_reg(&regs, *rhs)) {
                    (Some(a), Some(b)) => {
                        let min_s = -(1i128 << (w.bits() - 1));
                        let trap = if *is_signed {
                            let sa = wrap_s(*w, a);
                            let sb = wrap_s(*w, b);
                            sb == 0 || (sa == min_s && sb == -1)
                        } else {
                            wrap_u(*w, b) == 0
                        };
                        if trap {
                            flags.cf = true;
                        } else {
                            let res = if *is_signed {
                                wrap_s(*w, a) % wrap_s(*w, b)
                            } else {
                                wrap_u(*w, a) % wrap_u(*w, b)
                            };
                            set_reg(&mut regs, *dst, wrap_u(*w, res));
                            flags.cf = false;
                        }
                    }
                    _ => return SirOutcome::Fault(format!("undef rem operand")),
                },
                MirInstr::Div {
                    dst,
                    lhs,
                    rhs,
                    w,
                    is_signed,
                    ..
                } => match (get_reg(&regs, *lhs), get_reg(&regs, *rhs)) {
                    (Some(a), Some(b)) => {
                        let min_s = -(1i128 << (w.bits() - 1));
                        let trap = if *is_signed {
                            let sa = wrap_s(*w, a);
                            let sb = wrap_s(*w, b);
                            sb == 0 || (sa == min_s && sb == -1)
                        } else {
                            wrap_u(*w, b) == 0
                        };
                        if trap {
                            flags.cf = true;
                        } else {
                            let res = if *is_signed {
                                wrap_s(*w, a) / wrap_s(*w, b)
                            } else {
                                wrap_u(*w, a) / wrap_u(*w, b)
                            };
                            set_reg(&mut regs, *dst, wrap_u(*w, res));
                            flags.cf = false;
                        }
                    }
                    _ => return SirOutcome::Fault(format!("undef div operand")),
                },
                MirInstr::BitAnd { dst, lhs, rhs, w, .. } => match (get_reg(&regs, *lhs), get_reg(&regs, *rhs)) {
                    (Some(a), Some(b)) => {
                        set_reg(&mut regs, *dst, wrap_u(*w, wrap_u(*w, a) & wrap_u(*w, b)));
                        flags.cf = false;
                        flags.of = false;
                    }
                    _ => return SirOutcome::Fault(format!("undef bitand operand")),
                },
                MirInstr::BitOr { dst, lhs, rhs, w, .. } => match (get_reg(&regs, *lhs), get_reg(&regs, *rhs)) {
                    (Some(a), Some(b)) => {
                        set_reg(&mut regs, *dst, wrap_u(*w, wrap_u(*w, a) | wrap_u(*w, b)));
                        flags.cf = false;
                        flags.of = false;
                    }
                    _ => return SirOutcome::Fault(format!("undef bitor operand")),
                },
                MirInstr::BitXor { dst, lhs, rhs, w, .. } => match (get_reg(&regs, *lhs), get_reg(&regs, *rhs)) {
                    (Some(a), Some(b)) => {
                        set_reg(&mut regs, *dst, wrap_u(*w, wrap_u(*w, a) ^ wrap_u(*w, b)));
                        flags.cf = false;
                        flags.of = false;
                    }
                    _ => return SirOutcome::Fault(format!("undef bitxor operand")),
                },
                MirInstr::BitNot { dst, src, w, .. } => match get_reg(&regs, *src) {
                    Some(a) => {
                        set_reg(&mut regs, *dst, wrap_u(*w, !wrap_u(*w, a)));
                    }
                    None => return SirOutcome::Fault(format!("undef bitnot operand")),
                },
                MirInstr::LogNot { dst, src, .. } => match get_reg(&regs, *src) {
                    Some(a) => {
                        set_reg(&mut regs, *dst, if a == 0 { 1 } else { 0 });
                    }
                    None => return SirOutcome::Fault(format!("undef lognot operand")),
                },
                MirInstr::Neg { dst, src, w, .. } => match get_reg(&regs, *src) {
                    Some(a) => {
                        let (res, fl) = eval_sub_flags(*w, 0, a);
                        set_reg(&mut regs, *dst, res);
                        flags = fl;
                    }
                    None => return SirOutcome::Fault(format!("undef neg operand")),
                },
                MirInstr::Shl { dst, lhs, rhs, w, rhs_w, rhs_signed, .. } => match (get_reg(&regs, *lhs), get_reg(&regs, *rhs)) {
                    (Some(a), Some(b)) => {
                        let cnt = if *rhs_signed { wrap_s(*rhs_w, b) } else { wrap_u(*rhs_w, b) };
                        let bits = w.bits() as i128;
                        if cnt < 0 || cnt >= bits {
                            flags.cf = true;
                        } else {
                            set_reg(&mut regs, *dst, wrap_u(*w, wrap_u(*w, a) << (cnt as u32)));
                            flags.cf = false;
                        }
                    }
                    _ => return SirOutcome::Fault(format!("undef shl operand")),
                },
                MirInstr::Shr { dst, lhs, rhs, w, is_signed, rhs_w, rhs_signed, .. } => match (get_reg(&regs, *lhs), get_reg(&regs, *rhs)) {
                    (Some(a), Some(b)) => {
                        let cnt = if *rhs_signed { wrap_s(*rhs_w, b) } else { wrap_u(*rhs_w, b) };
                        let bits = w.bits() as i128;
                        if cnt < 0 || cnt >= bits {
                            flags.cf = true;
                        } else {
                            let res = if *is_signed {
                                wrap_s(*w, a) >> (cnt as u32)
                            } else {
                                wrap_u(*w, a) >> (cnt as u32)
                            };
                            set_reg(&mut regs, *dst, wrap_u(*w, res));
                            flags.cf = false;
                        }
                    }
                    _ => return SirOutcome::Fault(format!("undef shr operand")),
                },
                MirInstr::Cast { dst, src, src_w, src_signed, dst_w, dst_signed, .. } => match get_reg(&regs, *src) {
                    Some(a) => {
                        let sv = if *src_signed { wrap_s(*src_w, a) } else { wrap_u(*src_w, a) };
                        let db = dst_w.bits();
                        let ok = if *dst_signed {
                            let lo = -(1i128 << (db - 1));
                            let hi = (1i128 << (db - 1)) - 1;
                            sv >= lo && sv <= hi
                        } else {
                            let hi = if db == 64 { u64::MAX as i128 } else { (1i128 << db) - 1 };
                            sv >= 0 && sv <= hi
                        };
                        if ok {
                            set_reg(&mut regs, *dst, wrap_u(*dst_w, sv));
                            flags.cf = false;
                        } else {
                            flags.cf = true;
                        }
                    }
                    None => return SirOutcome::Fault(format!("undef cast operand")),
                },
                MirInstr::Call {
                    dst,
                    callee,
                    args,
                    ..
                } => {
                    if fuel == 0 {
                        return SirOutcome::Trap(TrapReason::FuelExhausted);
                    }
                    let mut arg_vals = Vec::with_capacity(args.len());
                    for a in args {
                        let Some(v) = get_reg(&regs, *a) else {
                            return SirOutcome::Fault(format!("undef call arg v{}", a));
                        };
                        arg_vals.push(v);
                    }
                    match eval_mir_fn(m, callee, &arg_vals, fuel - 1) {
                        SirOutcome::Val(Val::Int(_, n)) => {
                            if let Some(d) = dst {
                                set_reg(&mut regs, *d, n);
                            }
                        }
                        SirOutcome::Val(Val::Bool(b)) => {
                            if let Some(d) = dst {
                                set_reg(&mut regs, *d, if b { 1 } else { 0 });
                            }
                        }
                        SirOutcome::Val(Val::Void) => {
                            if let Some(d) = dst {
                                set_reg(&mut regs, *d, 0);
                            }
                        }
                        other => return other,
                    }
                }
                MirInstr::Cmp { lhs, rhs, w, .. } => {
                    match (get_reg(&regs, *lhs), get_reg(&regs, *rhs)) {
                        (Some(a), Some(b)) => {
                            let (_, fl) = eval_sub_flags(*w, a, b);
                            flags = fl;
                        }
                        _ => return SirOutcome::Fault(format!("undef cmp operand")),
                    }
                }
                MirInstr::Test { src, w, .. } => match get_reg(&regs, *src) {
                    Some(a) => {
                        let ua = wrap_u(*w, a);
                        let half: i128 = 1i128 << (w.bits() - 1);
                        flags = Flags {
                            cf: false,
                            of: false,
                            zf: ua == 0,
                            sf: ua >= half,
                        };
                    }
                    None => return SirOutcome::Fault(format!("undef test operand")),
                },
                MirInstr::Setcc { dst, cc, .. } => {
                    set_reg(&mut regs, *dst, if eval_cond(*cc, flags) { 1 } else { 0 });
                }
                MirInstr::Avx2Vadd { .. } => {
                    return SirOutcome::Fault(format!("avx2 execution not modeled"));
                }
                MirInstr::AddrOfLocal { .. }
                | MirInstr::AddrOfGlobal { .. }
                | MirInstr::LoadMem { .. }
                | MirInstr::StoreMem { .. }
                | MirInstr::Syscall { .. } => {
                    return SirOutcome::Fault(format!("memory op requires native ELF execution"));
                }
            }
        } else {
            match &blk.term {
                MirTerm::Jmp { target, .. } => {
                    bb = *target;
                    pc = 0;
                }
                MirTerm::Jcc {
                    cc,
                    then_bb,
                    else_bb,
                    ..
                } => {
                    bb = if eval_cond(*cc, flags) {
                        *then_bb
                    } else {
                        *else_bb
                    };
                    pc = 0;
                }
                MirTerm::Ret { src: None, .. } => return SirOutcome::Val(Val::Void),
                MirTerm::Ret {
                    src: Some(src), w, ..
                } => {
                    let Some(v) = get_reg(&regs, *src) else {
                        return SirOutcome::Fault(format!("undef ret v{}", src));
                    };
                    if f.ret_is_bool {
                        return SirOutcome::Val(Val::Bool(v != 0));
                    } else {
                        let out_v = if f.ret_signed {
                            wrap_s(*w, v)
                        } else {
                            wrap_u(*w, v)
                        };
                        return SirOutcome::Val(Val::Int(ScalarType::I64, out_v));
                    }
                }
                MirTerm::Trap { reason, .. } => return SirOutcome::Trap(*reason),
                MirTerm::RawExit { .. } => {
                    return SirOutcome::Fault(format!("raw_exit requires native ELF execution"));
                }
            }
        }
    }
    SirOutcome::Trap(TrapReason::FuelExhausted)
}
