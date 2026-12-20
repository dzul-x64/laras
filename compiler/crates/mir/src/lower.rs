use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use hova_frontend::{BinOp, ScalarType};
use hova_semantic::types::is_signed;
use hova_sir::ir::{SirBlock, SirFn, SirInstr, SirModule, SirTerm};

use crate::ir::{MirBlock, MirFn, MirInstr, MirModule, MirTerm};
use crate::isa::{CondCode, RegWidth};

fn cmp_op_to_cond(op: BinOp, signed: bool) -> Option<CondCode> {
    match op {
        BinOp::Eq => Some(CondCode::Eq),
        BinOp::Ne => Some(CondCode::Ne),
        BinOp::Lt => Some(if signed { CondCode::LtS } else { CondCode::LtU }),
        BinOp::Le => Some(if signed { CondCode::LeS } else { CondCode::LeU }),
        BinOp::Gt => Some(if signed { CondCode::GtS } else { CondCode::GtU }),
        BinOp::Ge => Some(if signed { CondCode::GeS } else { CondCode::GeU }),
        _ => None,
    }
}

fn lower_sir_instr(f: &SirFn, i: &SirInstr, out: &mut Vec<MirInstr>) -> Result<(), String> {
    match i {
        SirInstr::ConstInt { dst, ty, val, orig } => {
            out.push(MirInstr::MovImm {
                dst: *dst,
                w: RegWidth::of_scalar(*ty),
                val: *val,
                orig: *orig,
            });
            Ok(())
        }
        SirInstr::ConstBool { dst, val, orig } => {
            out.push(MirInstr::MovImm {
                dst: *dst,
                w: RegWidth::W8,
                val: if *val { 1 } else { 0 },
                orig: *orig,
            });
            Ok(())
        }
        SirInstr::Copy { dst, src, orig } => {
            let w = RegWidth::of_scalar(f.slot_type(*dst).unwrap_or(ScalarType::I64));
            out.push(MirInstr::Mov {
                dst: *dst,
                src: *src,
                w,
                orig: *orig,
            });
            Ok(())
        }
        SirInstr::WrapBin {
            dst,
            op_name,
            lhs,
            rhs,
            ty,
            orig,
        } => {
            let w = RegWidth::of_scalar(*ty);
            let signed = is_signed(*ty);
            match op_name.as_str() {
                "add" => out.push(MirInstr::Add {
                    dst: *dst,
                    lhs: *lhs,
                    rhs: *rhs,
                    w,
                    is_signed: signed,
                    must_consume_flags: false,
                    orig: *orig,
                }),
                "sub" => out.push(MirInstr::Sub {
                    dst: *dst,
                    lhs: *lhs,
                    rhs: *rhs,
                    w,
                    is_signed: signed,
                    must_consume_flags: false,
                    orig: *orig,
                }),
                "mul" => out.push(MirInstr::Imul {
                    dst: *dst,
                    lhs: *lhs,
                    rhs: *rhs,
                    w,
                    is_signed: signed,
                    must_consume_flags: false,
                    orig: *orig,
                }),
                other => return Err(format!("unsupported wrap op '{}' in M04", other)),
            }
            Ok(())
        }
        SirInstr::BitNot { dst, src, ty, orig } => {
            out.push(MirInstr::BitNot {
                dst: *dst,
                src: *src,
                w: RegWidth::of_scalar(*ty),
                is_signed: is_signed(*ty),
                orig: *orig,
            });
            Ok(())
        }
        SirInstr::LogNot { dst, src, orig } => {
            out.push(MirInstr::LogNot {
                dst: *dst,
                src: *src,
                orig: *orig,
            });
            Ok(())
        }
        SirInstr::PureBin {
            dst,
            op,
            lhs,
            rhs,
            op_ty,
            orig,
        } => {
            let w = RegWidth::of_scalar(*op_ty);
            let signed = is_signed(*op_ty);
            match op {
                BinOp::BitAnd => {
                    out.push(MirInstr::BitAnd {
                        dst: *dst,
                        lhs: *lhs,
                        rhs: *rhs,
                        w,
                        is_signed: signed,
                        orig: *orig,
                    });
                    return Ok(());
                }
                BinOp::BitOr => {
                    out.push(MirInstr::BitOr {
                        dst: *dst,
                        lhs: *lhs,
                        rhs: *rhs,
                        w,
                        is_signed: signed,
                        orig: *orig,
                    });
                    return Ok(());
                }
                BinOp::BitXor => {
                    out.push(MirInstr::BitXor {
                        dst: *dst,
                        lhs: *lhs,
                        rhs: *rhs,
                        w,
                        is_signed: signed,
                        orig: *orig,
                    });
                    return Ok(());
                }
                _ => {}
            }
            let Some(cc) = cmp_op_to_cond(*op, signed) else {
                return Err(format!("unsupported pureBin op '{}' in M04 baseline", op.as_str()));
            };
            out.push(MirInstr::Cmp {
                lhs: *lhs,
                rhs: *rhs,
                w,
                orig: *orig,
            });
            out.push(MirInstr::Setcc {
                dst: *dst,
                cc,
                orig: *orig,
            });
            Ok(())
        }
        SirInstr::Call {
            dst,
            callee,
            args,
            orig,
        } => {
            out.push(MirInstr::Call {
                dst: *dst,
                callee: callee.clone(),
                args: args.clone(),
                orig: *orig,
            });
            Ok(())
        }
        other => Err(format!("unsupported SIR instr in M04 baseline: {:?}", other)),
    }
}

fn lower_sir_term(f: &SirFn, t: &SirTerm, out: &mut Vec<MirInstr>) -> Result<MirTerm, String> {
    match t {
        SirTerm::Goto { target, orig } => Ok(MirTerm::Jmp {
            target: *target,
            orig: *orig,
        }),
        SirTerm::Branch {
            cond,
            then_bb,
            else_bb,
            orig,
        } => {
            out.push(MirInstr::Test {
                src: *cond,
                w: RegWidth::W8,
                orig: *orig,
            });
            Ok(MirTerm::Jcc {
                cc: CondCode::Ne,
                then_bb: *then_bb,
                else_bb: *else_bb,
                orig: *orig,
            })
        }
        SirTerm::CheckedBin {
            dst,
            op,
            lhs,
            rhs,
            op_ty,
            ok_next,
            trap_bb,
            orig,
        } => {
            let w = RegWidth::of_scalar(*op_ty);
            let signed = is_signed(*op_ty);
            let cc = if matches!(op, BinOp::Rem | BinOp::Div | BinOp::Shl | BinOp::Shr) {
                CondCode::Carry
            } else if signed {
                CondCode::Overflow
            } else {
                CondCode::Carry
            };
            match op {
                BinOp::Add => out.push(MirInstr::Add {
                    dst: *dst,
                    lhs: *lhs,
                    rhs: *rhs,
                    w,
                    is_signed: signed,
                    must_consume_flags: true,
                    orig: *orig,
                }),
                BinOp::Sub => out.push(MirInstr::Sub {
                    dst: *dst,
                    lhs: *lhs,
                    rhs: *rhs,
                    w,
                    is_signed: signed,
                    must_consume_flags: true,
                    orig: *orig,
                }),
                BinOp::Mul => out.push(MirInstr::Imul {
                    dst: *dst,
                    lhs: *lhs,
                    rhs: *rhs,
                    w,
                    is_signed: signed,
                    must_consume_flags: true,
                    orig: *orig,
                }),
                BinOp::Rem => out.push(MirInstr::Rem {
                    dst: *dst,
                    lhs: *lhs,
                    rhs: *rhs,
                    w,
                    is_signed: signed,
                    must_consume_flags: true,
                    orig: *orig,
                }),
                BinOp::Div => out.push(MirInstr::Div {
                    dst: *dst,
                    lhs: *lhs,
                    rhs: *rhs,
                    w,
                    is_signed: signed,
                    must_consume_flags: true,
                    orig: *orig,
                }),
                BinOp::Shl => {
                    let rhs_ty = f.slot_type(*rhs).unwrap_or(*op_ty);
                    out.push(MirInstr::Shl {
                        dst: *dst,
                        lhs: *lhs,
                        rhs: *rhs,
                        w,
                        is_signed: signed,
                        rhs_w: RegWidth::of_scalar(rhs_ty),
                        rhs_signed: is_signed(rhs_ty),
                        must_consume_flags: true,
                        orig: *orig,
                    });
                }
                BinOp::Shr => {
                    let rhs_ty = f.slot_type(*rhs).unwrap_or(*op_ty);
                    out.push(MirInstr::Shr {
                        dst: *dst,
                        lhs: *lhs,
                        rhs: *rhs,
                        w,
                        is_signed: signed,
                        rhs_w: RegWidth::of_scalar(rhs_ty),
                        rhs_signed: is_signed(rhs_ty),
                        must_consume_flags: true,
                        orig: *orig,
                    });
                }
                other => {
                    return Err(format!(
                        "unsupported checkedBin op '{}' in M04 baseline",
                        other.as_str()
                    ));
                }
            }
            Ok(MirTerm::Jcc {
                cc,
                then_bb: *trap_bb,
                else_bb: *ok_next,
                orig: *orig,
            })
        }
        SirTerm::CheckedNeg {
            dst,
            src,
            ty,
            ok_next,
            trap_bb,
            orig,
        } => {
            out.push(MirInstr::Neg {
                dst: *dst,
                src: *src,
                w: RegWidth::of_scalar(*ty),
                is_signed: is_signed(*ty),
                must_consume_flags: true,
                orig: *orig,
            });
            Ok(MirTerm::Jcc {
                cc: CondCode::Overflow,
                then_bb: *trap_bb,
                else_bb: *ok_next,
                orig: *orig,
            })
        }
        SirTerm::Ret { val, orig } => Ok(MirTerm::Ret {
            src: *val,
            w: RegWidth::of_scalar(f.ret_ty),
            orig: *orig,
        }),
        SirTerm::Trap { reason, orig } => Ok(MirTerm::Trap {
            reason: *reason,
            orig: *orig,
        }),
        SirTerm::CheckedCast {
            dst,
            src,
            dst_ty,
            ok_next,
            trap_bb,
            orig,
        } => {
            let src_ty = f.slot_type(*src).unwrap_or(*dst_ty);
            let lossless_widen = src_ty == *dst_ty
                || matches!(
                    (src_ty, *dst_ty),
                    (ScalarType::U8, ScalarType::U16 | ScalarType::U32 | ScalarType::U64 | ScalarType::I16 | ScalarType::I32 | ScalarType::I64)
                        | (ScalarType::U16, ScalarType::U32 | ScalarType::U64 | ScalarType::I32 | ScalarType::I64)
                        | (ScalarType::U32, ScalarType::U64 | ScalarType::I64)
                        | (ScalarType::I8, ScalarType::I16 | ScalarType::I32 | ScalarType::I64)
                        | (ScalarType::I16, ScalarType::I32 | ScalarType::I64)
                        | (ScalarType::I32, ScalarType::I64)
                );
            if lossless_widen {
                out.push(MirInstr::Mov {
                    dst: *dst,
                    src: *src,
                    w: RegWidth::of_scalar(*dst_ty),
                    orig: *orig,
                });
                return Ok(MirTerm::Jmp {
                    target: *ok_next,
                    orig: *orig,
                });
            }
            out.push(MirInstr::Cast {
                dst: *dst,
                src: *src,
                src_w: RegWidth::of_scalar(src_ty),
                src_signed: is_signed(src_ty),
                dst_w: RegWidth::of_scalar(*dst_ty),
                dst_signed: is_signed(*dst_ty),
                must_consume_flags: true,
                orig: *orig,
            });
            Ok(MirTerm::Jcc {
                cc: CondCode::Carry,
                then_bb: *trap_bb,
                else_bb: *ok_next,
                orig: *orig,
            })
        }
        other => Err(format!("unsupported SIR term in M04 baseline: {:?}", other)),
    }
}

fn lower_sir_block(f: &SirFn, b: &SirBlock) -> Result<MirBlock, String> {
    let mut instrs = Vec::with_capacity(b.instrs.len() + 1);
    for i in &b.instrs {
        lower_sir_instr(f, i, &mut instrs)?;
    }
    let term = lower_sir_term(f, &b.term, &mut instrs)?;
    Ok(MirBlock {
        id: b.id,
        instrs,
        term,
    })
}

pub fn lower_sir_fn_to_mir(f: &SirFn) -> Result<MirFn, String> {
    let mut blocks = Vec::with_capacity(f.blocks.len());
    for b in &f.blocks {
        blocks.push(lower_sir_block(f, b)?);
    }
    let params = f
        .params
        .iter()
        .map(|(v, ty)| (*v, RegWidth::of_scalar(*ty), is_signed(*ty)))
        .collect();
    Ok(MirFn {
        name: f.name.clone(),
        params,
        ret_width: RegWidth::of_scalar(f.ret_ty),
        ret_is_bool: f.ret_ty == ScalarType::Bool,
        ret_signed: is_signed(f.ret_ty),
        entry: f.entry,
        blocks,
    })
}

pub fn lower_sir_module_to_mir(m: &SirModule) -> Result<MirModule, String> {
    let mut fns = Vec::with_capacity(m.fns.len());
    for f in &m.fns {
        fns.push(lower_sir_fn_to_mir(f)?);
    }
    Ok(MirModule { fns })
}
