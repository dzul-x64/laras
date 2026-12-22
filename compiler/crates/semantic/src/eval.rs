use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use laras_frontend::{AssignOp, BinOp, ScalarType, UnOp};

use crate::check::{BindingId, TypedExpr, TypedModule, TypedStmt};
use crate::types::{
    bit_width, eval_cast, eval_checked_bin, eval_shift, eval_wrapping_bin, in_range, wrap_int,
    TrapReason, Val,
};

type Env = Vec<(BindingId, Val)>;

fn env_get(env: &Env, id: BindingId) -> Option<Val> {
    env.iter().rev().find(|(k, _)| *k == id).map(|(_, v)| *v)
}

fn env_set(env: &mut Env, id: BindingId, v: Val) {
    if let Some((_, slot)) = env.iter_mut().rev().find(|(k, _)| *k == id) {
        *slot = v;
    } else {
        env.push((id, v));
    }
}

fn widen_val(dst: ScalarType, v: Val) -> Val {
    match v {
        Val::Int(_, n) => Val::Int(dst, n),
        other => other,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvalResult {
    Val(Val),
    Trap(TrapReason),
    Err(String),
}

impl EvalResult {
    pub fn to_out_str(&self) -> String {
        match self {
            Self::Val(v) => v.to_out_str(),
            Self::Trap(r) => format!("TRAP {}", r.as_str()),
            Self::Err(m) => format!("ERROR {}", m),
        }
    }
}

enum Flow {
    Next,
    Break,
    Continue,
    Return(Val),
    Jump(String),
}

fn assign_op_to_bin(op: AssignOp) -> Option<BinOp> {
    match op {
        AssignOp::AddAssign => Some(BinOp::Add),
        AssignOp::SubAssign => Some(BinOp::Sub),
        AssignOp::MulAssign => Some(BinOp::Mul),
        AssignOp::DivAssign => Some(BinOp::Div),
        AssignOp::RemAssign => Some(BinOp::Rem),
        AssignOp::BitAndAssign => Some(BinOp::BitAnd),
        AssignOp::BitOrAssign => Some(BinOp::BitOr),
        AssignOp::BitXorAssign => Some(BinOp::BitXor),
        AssignOp::ShlAssign => Some(BinOp::Shl),
        AssignOp::ShrAssign => Some(BinOp::Shr),
        AssignOp::Assign => None,
    }
}

fn skip_to_label<'a>(target: &str, body: &'a [TypedStmt]) -> Option<&'a [TypedStmt]> {
    for (i, s) in body.iter().enumerate() {
        if let TypedStmt::Label(n) = s {
            if n == target {
                return Some(&body[i + 1..]);
            }
        }
    }
    None
}

fn eval_expr(
    m: &TypedModule,
    fuel: usize,
    env: &Env,
    expr: &TypedExpr,
) -> Result<Val, TrapReason> {
    if fuel == 0 {
        return Err(TrapReason::FuelExhausted);
    }
    let f = fuel - 1;
    match expr {
        TypedExpr::IntLit(ty, v) => Ok(Val::Int(*ty, *v)),
        TypedExpr::BoolLit(b) => Ok(Val::Bool(*b)),
        TypedExpr::Var(id, _) => env_get(env, *id).ok_or(TrapReason::Overflow),
        TypedExpr::UnOp(UnOp::Neg, arg, ty) => match eval_expr(m, f, env, arg)? {
            Val::Int(_, n) => {
                let v = n.checked_neg().ok_or(TrapReason::Overflow)?;
                if in_range(*ty, v) {
                    Ok(Val::Int(*ty, v))
                } else {
                    Err(TrapReason::Overflow)
                }
            }
            _ => Err(TrapReason::Overflow),
        },
        TypedExpr::UnOp(UnOp::BitNot, arg, ty) => match eval_expr(m, f, env, arg)? {
            Val::Int(_, n) => {
                let w = bit_width(*ty);
                let mod_v: i128 = 1i128 << w;
                let u = wrap_int(*ty, n).rem_euclid(mod_v);
                Ok(Val::Int(*ty, wrap_int(*ty, (mod_v - 1) - u)))
            }
            _ => Err(TrapReason::Overflow),
        },
        TypedExpr::UnOp(UnOp::LogNot, arg, _) => match eval_expr(m, f, env, arg)? {
            Val::Bool(b) => Ok(Val::Bool(!b)),
            _ => Err(TrapReason::Overflow),
        },
        TypedExpr::BinOp(BinOp::And, lhs, rhs, _, _) => match eval_expr(m, f, env, lhs)? {
            Val::Bool(false) => Ok(Val::Bool(false)),
            Val::Bool(true) => eval_expr(m, f, env, rhs),
            _ => Err(TrapReason::Overflow),
        },
        TypedExpr::BinOp(BinOp::Or, lhs, rhs, _, _) => match eval_expr(m, f, env, lhs)? {
            Val::Bool(true) => Ok(Val::Bool(true)),
            Val::Bool(false) => eval_expr(m, f, env, rhs),
            _ => Err(TrapReason::Overflow),
        },
        TypedExpr::BinOp(BinOp::Shl, lhs, rhs, op_ty, _) => {
            let a = match eval_expr(m, f, env, lhs)? {
                Val::Int(_, v) => v,
                _ => return Err(TrapReason::Overflow),
            };
            let k = match eval_expr(m, f, env, rhs)? {
                Val::Int(_, v) => v,
                _ => return Err(TrapReason::Overflow),
            };
            eval_shift(*op_ty, true, a, k)
        }
        TypedExpr::BinOp(BinOp::Shr, lhs, rhs, op_ty, _) => {
            let a = match eval_expr(m, f, env, lhs)? {
                Val::Int(_, v) => v,
                _ => return Err(TrapReason::Overflow),
            };
            let k = match eval_expr(m, f, env, rhs)? {
                Val::Int(_, v) => v,
                _ => return Err(TrapReason::Overflow),
            };
            eval_shift(*op_ty, false, a, k)
        }
        TypedExpr::BinOp(op, lhs, rhs, op_ty, _) => {
            let a = match eval_expr(m, f, env, lhs)? {
                Val::Int(_, v) => v,
                _ => return Err(TrapReason::Overflow),
            };
            let b = match eval_expr(m, f, env, rhs)? {
                Val::Int(_, v) => v,
                _ => return Err(TrapReason::Overflow),
            };
            eval_checked_bin(*op_ty, *op, a, b)
        }
        TypedExpr::Cast(arg, dst) => {
            let v = eval_expr(m, f, env, arg)?;
            eval_cast(*dst, v)
        }
        TypedExpr::WrapCall(name, lhs, rhs, ty) => {
            let a = match eval_expr(m, f, env, lhs)? {
                Val::Int(_, v) => v,
                _ => return Err(TrapReason::Overflow),
            };
            let b = match eval_expr(m, f, env, rhs)? {
                Val::Int(_, v) => v,
                _ => return Err(TrapReason::Overflow),
            };
            eval_wrapping_bin(*ty, name, a, b)
        }
        TypedExpr::Call(callee, args, _) => {
            let mut vals = Vec::with_capacity(args.len());
            for a in args {
                vals.push(eval_expr(m, f, env, a)?);
            }
            let fn_decl = m
                .fns
                .iter()
                .find(|fn_d| fn_d.name == *callee)
                .ok_or(TrapReason::Overflow)?;
            let mut env0 = Vec::with_capacity(fn_decl.params.len());
            for ((id, ty), v) in fn_decl.params.iter().zip(vals.into_iter()) {
                env0.push((*id, widen_val(*ty, v)));
            }
            match exec_fn_body(m, f, &mut env0, &fn_decl.body, &fn_decl.body)? {
                Flow::Return(v) => Ok(v),
                _ => Ok(Val::Void),
            }
        }
    }
}

fn exec_stmt(
    m: &TypedModule,
    fuel: usize,
    env: &mut Env,
    stmt: &TypedStmt,
) -> Result<Flow, TrapReason> {
    if fuel == 0 {
        return Err(TrapReason::FuelExhausted);
    }
    let f = fuel - 1;
    match stmt {
        TypedStmt::Decl { init: None, .. } => Ok(Flow::Next),
        TypedStmt::Decl {
            id,
            ty,
            init: Some(init),
            ..
        } => {
            let v = eval_expr(m, f, env, init)?;
            env_set(env, *id, widen_val(*ty, v));
            Ok(Flow::Next)
        }
        TypedStmt::Assign {
            id,
            op: AssignOp::Assign,
            val,
            ty,
        } => {
            let v = eval_expr(m, f, env, val)?;
            env_set(env, *id, widen_val(*ty, v));
            Ok(Flow::Next)
        }
        TypedStmt::Assign { id, op, val, ty } => {
            let a = match env_get(env, *id) {
                Some(Val::Int(_, v)) => v,
                _ => return Err(TrapReason::Overflow),
            };
            let b = match eval_expr(m, f, env, val)? {
                Val::Int(_, v) => v,
                _ => return Err(TrapReason::Overflow),
            };
            let nv = match op {
                AssignOp::ShlAssign => eval_shift(*ty, true, a, b)?,
                AssignOp::ShrAssign => eval_shift(*ty, false, a, b)?,
                _ => {
                    let bop = assign_op_to_bin(*op).ok_or(TrapReason::Overflow)?;
                    eval_checked_bin(*ty, bop, a, b)?
                }
            };
            env_set(env, *id, widen_val(*ty, nv));
            Ok(Flow::Next)
        }
        TypedStmt::If {
            branches,
            else_body,
        } => {
            for (c, b) in branches {
                match eval_expr(m, f, env, c)? {
                    Val::Bool(true) => return exec_stmts(m, f, env, b),
                    Val::Bool(false) => continue,
                    _ => return Err(TrapReason::Overflow),
                }
            }
            if let Some(eb) = else_body {
                exec_stmts(m, f, env, eb)
            } else {
                Ok(Flow::Next)
            }
        }
        TypedStmt::While { cond, body } => {
            let mut rem = f;
            let mut prev_measure: Option<i128> = None;
            loop {
                if rem == 0 {
                    return Err(TrapReason::FuelExhausted);
                }
                rem -= 1;
                // Check loop invariants on entry and after every iteration.
                for bs in body {
                    if let TypedStmt::Invariant(inv) = bs {
                        match eval_expr(m, rem, env, inv)? {
                            Val::Bool(true) => {}
                            Val::Bool(false) => return Err(TrapReason::ContractViolation),
                            _ => return Err(TrapReason::ContractViolation),
                        }
                    }
                }
                match eval_expr(m, rem, env, cond)? {
                    Val::Bool(false) => return Ok(Flow::Next),
                    Val::Bool(true) => {
                        for bs in body {
                            if let TypedStmt::Decreases(dec) = bs {
                                match eval_expr(m, rem, env, dec)? {
                                    Val::Int(_, v) => {
                                        if v < 0 {
                                            return Err(TrapReason::ContractViolation);
                                        }
                                        if let Some(prev) = prev_measure {
                                            if v >= prev {
                                                return Err(TrapReason::ContractViolation);
                                            }
                                        }
                                        prev_measure = Some(v);
                                    }
                                    _ => return Err(TrapReason::ContractViolation),
                                }
                            }
                        }
                        match exec_stmts(m, rem, env, body)? {
                            Flow::Next | Flow::Continue => continue,
                            Flow::Break => return Ok(Flow::Next),
                            other => return Ok(other),
                        }
                    }
                    _ => return Err(TrapReason::Overflow),
                }
            }
        }
        TypedStmt::Requires(e) => {
            match eval_expr(m, f, env, e)? {
                Val::Bool(true) => Ok(Flow::Next),
                _ => Err(TrapReason::ContractViolation),
            }
        }
        TypedStmt::Ensures(_) | TypedStmt::Invariant(_) | TypedStmt::Decreases(_) => Ok(Flow::Next),
        TypedStmt::GhostDecl { id, ty, init, .. } => {
            let v = eval_expr(m, f, env, init)?;
            env_set(env, *id, widen_val(*ty, v));
            Ok(Flow::Next)
        }
        TypedStmt::Break => Ok(Flow::Break),
        TypedStmt::Continue => Ok(Flow::Continue),
        TypedStmt::Return(None) => Ok(Flow::Return(Val::Void)),
        TypedStmt::Return(Some(e)) => Ok(Flow::Return(eval_expr(m, f, env, e)?)),
        TypedStmt::Label(_) => Ok(Flow::Next),
        TypedStmt::Jump(t) => Ok(Flow::Jump(t.clone())),
        TypedStmt::CallStmt { callee, args } => {
            let mut vals = Vec::with_capacity(args.len());
            for a in args {
                vals.push(eval_expr(m, f, env, a)?);
            }
            if let Some(fn_decl) = m.fns.iter().find(|fn_d| fn_d.name == *callee) {
                let mut env0 = Vec::with_capacity(fn_decl.params.len());
                for ((id, ty), v) in fn_decl.params.iter().zip(vals.into_iter()) {
                    env0.push((*id, widen_val(*ty, v)));
                }
                let _ = exec_fn_body(m, f, &mut env0, &fn_decl.body, &fn_decl.body)?;
            }
            Ok(Flow::Next)
        }
    }
}

fn exec_stmts(
    m: &TypedModule,
    fuel: usize,
    env: &mut Env,
    stmts: &[TypedStmt],
) -> Result<Flow, TrapReason> {
    for s in stmts {
        match exec_stmt(m, fuel, env, s)? {
            Flow::Next => continue,
            other => return Ok(other),
        }
    }
    Ok(Flow::Next)
}

fn exec_fn_body(
    m: &TypedModule,
    fuel: usize,
    env: &mut Env,
    full_body: &[TypedStmt],
    start: &[TypedStmt],
) -> Result<Flow, TrapReason> {
    let mut rem = fuel;
    let mut cur = start;
    loop {
        if rem == 0 {
            return Err(TrapReason::FuelExhausted);
        }
        rem -= 1;
        let Some((head, tail)) = cur.split_first() else {
            return Ok(Flow::Next);
        };
        match exec_stmt(m, rem, env, head)? {
            Flow::Next => cur = tail,
            Flow::Jump(target) => {
                cur = skip_to_label(&target, full_body).ok_or(TrapReason::Overflow)?;
            }
            other => return Ok(other),
        }
    }
}

pub fn eval_fn(m: &TypedModule, fn_name: &str, args: &[Val], fuel: usize) -> EvalResult {
    let Some(fn_decl) = m.fns.iter().find(|f| f.name == fn_name) else {
        return EvalResult::Err(format!("unknown function '{}'", fn_name));
    };
    if fn_decl.params.len() != args.len() {
        return EvalResult::Err(format!("arity mismatch calling '{}'", fn_name));
    }
    let mut env0 = Vec::with_capacity(fn_decl.params.len());
    for ((id, ty), v) in fn_decl.params.iter().zip(args.iter()) {
        env0.push((*id, widen_val(*ty, *v)));
    }
    match exec_fn_body(m, fuel, &mut env0, &fn_decl.body, &fn_decl.body) {
        Err(t) => EvalResult::Trap(t),
        Ok(Flow::Return(v)) => {
            env_set(&mut env0, fn_decl.result_id, v);
            for s in &fn_decl.body {
                if let TypedStmt::Ensures(post) = s {
                    match eval_expr(m, fuel, &env0, post) {
                        Ok(Val::Bool(true)) => {}
                        _ => return EvalResult::Trap(TrapReason::ContractViolation),
                    }
                }
            }
            EvalResult::Val(v)
        }
        Ok(_) => EvalResult::Val(Val::Void),
    }
}

/// Evaluate a function after erasing all contracts and ghost declarations.
pub fn eval_fn_erased(m: &TypedModule, fn_name: &str, args: &[Val], fuel: usize) -> EvalResult {
    let erased = crate::check::erase_contracts_and_ghost(m);
    eval_fn(&erased, fn_name, args, fuel)
}
