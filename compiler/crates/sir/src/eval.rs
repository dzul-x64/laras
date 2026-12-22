use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use laras_frontend::BinOp;
use laras_semantic::types::{
    bit_width, eval_cast, eval_checked_bin, eval_shift, eval_wrapping_bin, wrap_int, TrapReason, Val,
};

use crate::ir::{BlockId, SirFn, SirInstr, SirModule, SirTerm, SlotId};

type Env = Vec<(SlotId, Val)>;

fn env_get(env: &Env, id: SlotId) -> Option<Val> {
    env.iter().rev().find(|(k, _)| *k == id).map(|(_, v)| *v)
}

fn env_set(env: &mut Env, id: SlotId, v: Val) {
    if let Some((_, slot)) = env.iter_mut().rev().find(|(k, _)| *k == id) {
        *slot = v;
    } else {
        env.push((id, v));
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SirOutcome {
    Val(Val),
    Trap(TrapReason),
    Fault(String),
}

impl SirOutcome {
    pub fn to_out_str(&self) -> String {
        match self {
            Self::Val(v) => v.to_out_str(),
            Self::Trap(r) => format!("TRAP {}", r.as_str()),
            Self::Fault(m) => format!("FAULT {}", m),
        }
    }
}

struct Frame<'a> {
    f: &'a SirFn,
    bb: BlockId,
    pc: usize,
    env: Env,
    ret_dst: Option<SlotId>,
}

pub fn eval_sir_fn(m: &SirModule, fn_name: &str, args: &[Val], fuel: usize) -> SirOutcome {
    let Some(entry_fn) = m.fns.iter().find(|f| f.name == fn_name) else {
        return SirOutcome::Fault(format!("unknown function '{}'", fn_name));
    };
    if entry_fn.params.len() != args.len() {
        return SirOutcome::Fault(format!("arity mismatch calling '{}'", fn_name));
    }
    let mut env0 = Vec::with_capacity(entry_fn.params.len());
    for ((id, ty), v) in entry_fn.params.iter().zip(args.iter()) {
        let coerced = match v {
            Val::Int(_, n) => Val::Int(*ty, *n),
            other => *other,
        };
        env0.push((*id, coerced));
    }
    let mut stack: Vec<Frame<'_>> = alloc::vec![Frame {
        f: entry_fn,
        bb: entry_fn.entry,
        pc: 0,
        env: env0,
        ret_dst: None,
    }];

    for _ in 0..fuel {
        let Some(cur) = stack.last_mut() else {
            return SirOutcome::Val(Val::Void);
        };
        let Some(blk) = cur.f.find_block(cur.bb) else {
            return SirOutcome::Fault(format!("missing block bb{}", cur.bb));
        };
        if cur.pc < blk.instrs.len() {
            let instr = &blk.instrs[cur.pc];
            cur.pc += 1;
            match instr {
                SirInstr::ConstInt { dst, ty, val, .. } => {
                    env_set(&mut cur.env, *dst, Val::Int(*ty, *val));
                }
                SirInstr::ConstBool { dst, val, .. } => {
                    env_set(&mut cur.env, *dst, Val::Bool(*val));
                }
                SirInstr::Copy { dst, src, .. } => {
                    let Some(v) = env_get(&cur.env, *src) else {
                        return SirOutcome::Fault(format!("undef slot %{}", src));
                    };
                    let v2 = match (cur.f.slot_type(*dst), v) {
                        (Some(dt), Val::Int(_, n)) => Val::Int(dt, n),
                        (_, other) => other,
                    };
                    env_set(&mut cur.env, *dst, v2);
                }
                SirInstr::BitNot { dst, src, ty, .. } => match env_get(&cur.env, *src) {
                    Some(Val::Int(_, n)) => {
                        let w = bit_width(*ty);
                        let mod_v: i128 = 1i128 << w;
                        let u = wrap_int(*ty, n).rem_euclid(mod_v);
                        env_set(&mut cur.env, *dst, Val::Int(*ty, wrap_int(*ty, (mod_v - 1) - u)));
                    }
                    _ => return SirOutcome::Fault(format!("bad bitnot slot %{}", src)),
                },
                SirInstr::LogNot { dst, src, .. } => match env_get(&cur.env, *src) {
                    Some(Val::Bool(b)) => env_set(&mut cur.env, *dst, Val::Bool(!b)),
                    _ => return SirOutcome::Fault(format!("bad lognot slot %{}", src)),
                },
                SirInstr::WrapBin {
                    dst,
                    op_name,
                    lhs,
                    rhs,
                    ty,
                    ..
                } => match (env_get(&cur.env, *lhs), env_get(&cur.env, *rhs)) {
                    (Some(Val::Int(_, a)), Some(Val::Int(_, b))) => {
                        match eval_wrapping_bin(*ty, op_name, a, b) {
                            Ok(v) => env_set(&mut cur.env, *dst, v),
                            Err(r) => return SirOutcome::Trap(r),
                        }
                    }
                    _ => return SirOutcome::Fault(format!("bad wrapBin operands")),
                },
                SirInstr::PureBin {
                    dst,
                    op,
                    lhs,
                    rhs,
                    op_ty,
                    ..
                } => match (env_get(&cur.env, *lhs), env_get(&cur.env, *rhs)) {
                    (Some(Val::Int(_, a)), Some(Val::Int(_, b))) => {
                        match eval_checked_bin(*op_ty, *op, a, b) {
                            Ok(v) => env_set(&mut cur.env, *dst, v),
                            Err(r) => return SirOutcome::Trap(r),
                        }
                    }
                    _ => return SirOutcome::Fault(format!("bad pureBin operands")),
                },
                SirInstr::Call {
                    dst, callee, args, ..
                } => {
                    let Some(target) = m.fns.iter().find(|f| f.name == *callee) else {
                        continue;
                    };
                    let mut callee_env = Vec::with_capacity(args.len());
                    for ((id, ty), a_slot) in target.params.iter().zip(args.iter()) {
                        let Some(v) = env_get(&cur.env, *a_slot) else {
                            return SirOutcome::Fault(format!("undef arg %{}", a_slot));
                        };
                        let v2 = match v {
                            Val::Int(_, n) => Val::Int(*ty, n),
                            other => other,
                        };
                        callee_env.push((*id, v2));
                    }
                    cur.ret_dst = *dst;
                    stack.push(Frame {
                        f: target,
                        bb: target.entry,
                        pc: 0,
                        env: callee_env,
                        ret_dst: None,
                    });
                }
                SirInstr::AddrOfLocal { .. }
                | SirInstr::AddrOfGlobal { .. }
                | SirInstr::LoadMem { .. }
                | SirInstr::StoreMem { .. }
                | SirInstr::Syscall { .. } => {
                    return SirOutcome::Fault(format!("memory op requires native ELF execution"));
                }
            }
        } else {
            match &blk.term {
                SirTerm::Goto { target, .. } => {
                    cur.bb = *target;
                    cur.pc = 0;
                }
                SirTerm::Branch {
                    cond,
                    then_bb,
                    else_bb,
                    ..
                } => match env_get(&cur.env, *cond) {
                    Some(Val::Bool(true)) => {
                        cur.bb = *then_bb;
                        cur.pc = 0;
                    }
                    Some(Val::Bool(false)) => {
                        cur.bb = *else_bb;
                        cur.pc = 0;
                    }
                    _ => return SirOutcome::Fault(format!("bad branch cond %{}", cond)),
                },
                SirTerm::CheckedBin {
                    dst,
                    op,
                    lhs,
                    rhs,
                    op_ty,
                    ok_next,
                    trap_bb: _,
                    ..
                } => match (env_get(&cur.env, *lhs), env_get(&cur.env, *rhs)) {
                    (Some(Val::Int(_, a)), Some(Val::Int(_, b))) => {
                        let res = match op {
                            BinOp::Shl => eval_shift(*op_ty, true, a, b),
                            BinOp::Shr => eval_shift(*op_ty, false, a, b),
                            _ => eval_checked_bin(*op_ty, *op, a, b),
                        };
                        match res {
                            Ok(v) => {
                                env_set(&mut cur.env, *dst, v);
                                cur.bb = *ok_next;
                                cur.pc = 0;
                            }
                            Err(r) => return SirOutcome::Trap(r),
                        }
                    }
                    _ => return SirOutcome::Fault(format!("bad checkedBin operands")),
                },
                SirTerm::CheckedNeg {
                    dst,
                    src,
                    ty,
                    ok_next,
                    trap_bb: _,
                    ..
                } => match env_get(&cur.env, *src) {
                    Some(Val::Int(_, n)) => match n.checked_neg() {
                        Some(neg) if laras_semantic::in_range(*ty, neg) => {
                            env_set(&mut cur.env, *dst, Val::Int(*ty, neg));
                            cur.bb = *ok_next;
                            cur.pc = 0;
                        }
                        _ => return SirOutcome::Trap(TrapReason::Overflow),
                    },
                    _ => return SirOutcome::Fault(format!("bad checkedNeg operand")),
                },
                SirTerm::CheckedCast {
                    dst,
                    src,
                    dst_ty,
                    ok_next,
                    trap_bb: _,
                    ..
                } => match env_get(&cur.env, *src) {
                    Some(v) => match eval_cast(*dst_ty, v) {
                        Ok(v2) => {
                            env_set(&mut cur.env, *dst, v2);
                            cur.bb = *ok_next;
                            cur.pc = 0;
                        }
                        Err(r) => return SirOutcome::Trap(r),
                    },
                    None => return SirOutcome::Fault(format!("bad checkedCast operand")),
                },
                SirTerm::Ret { val, .. } => {
                    let ret_val = match val {
                        None => Val::Void,
                        Some(id) => env_get(&cur.env, *id).unwrap_or(Val::Void),
                    };
                    stack.pop();
                    if let Some(caller) = stack.last_mut() {
                        if let Some(d) = caller.ret_dst.take() {
                            env_set(&mut caller.env, d, ret_val);
                        }
                    } else {
                        return SirOutcome::Val(ret_val);
                    }
                }
                SirTerm::Trap { reason, .. } => return SirOutcome::Trap(*reason),
                SirTerm::CheckedBounds { .. }
                | SirTerm::CheckedSlice { .. }
                | SirTerm::CheckedOrigin { .. }
                | SirTerm::RawExit { .. } => {
                    return SirOutcome::Fault(format!("memory check requires native ELF execution"));
                }
            }
        }
    }
    SirOutcome::Trap(TrapReason::FuelExhausted)
}
