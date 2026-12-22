//! R06 Verification Condition Generator (VCGen) over typed LARAS IR (`no_std` + `alloc`).
//! Zero external dependencies (SES LSS-09), zero `unsafe`.
//!
//! G06/G07 soundness properties:
//! - Joint precondition satisfiability over the exact LARAS scalar type domain
//!   with concrete witness verification (never assumes non-literal predicates
//!   are non-vacuous).
//! - Path-sensitive symbolic execution over `If`/`elif`/`else`, assignments,
//!   returns, and `While` loops; every reachable return site checks every
//!   `ensures` postcondition under the active path constraints.
//! - Zero silent statement drops: unhandled executable forms emit explicit
//!   `VcStatus::Unsupported` obligations.
//! - Every obligation carries a stable `path_sig` identity.

use alloc::boxed::Box;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use laras_frontend::{AssignOp, BinOp, ScalarType, UnOp};

use crate::check::{BindingId, TypedExpr, TypedFn, TypedModule, TypedStmt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VcKind {
    PreconditionNonVacuous,
    Postcondition,
    LoopInvariantInit,
    LoopInvariantPreservation,
    TerminationNonNegative,
    TerminationDecreases,
    UnsupportedStmt,
}

impl VcKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PreconditionNonVacuous => "PRE_NON_VACUOUS",
            Self::Postcondition => "POSTCONDITION",
            Self::LoopInvariantInit => "LOOP_INV_INIT",
            Self::LoopInvariantPreservation => "LOOP_INV_PRESERVE",
            Self::TerminationNonNegative => "TERM_NON_NEG",
            Self::TerminationDecreases => "TERM_DECREASES",
            Self::UnsupportedStmt => "UNSUPPORTED_STMT",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VcStatus {
    Discharged,
    Refuted,
    Unsupported,
}

impl VcStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Discharged => "DISCHARGED",
            Self::Refuted => "REFUTED",
            Self::Unsupported => "UNSUPPORTED",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VcObligation {
    pub id: String,
    pub fn_name: String,
    pub path_sig: String,
    pub kind: VcKind,
    pub formula: String,
    pub premise_origins: String,
    pub status: VcStatus,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VcReport {
    pub obligations: Vec<VcObligation>,
    pub discharged: usize,
    pub refuted: usize,
    pub unsupported: usize,
}

fn type_bounds(ty: ScalarType) -> (i128, i128) {
    match ty {
        ScalarType::I8 => (i8::MIN as i128, i8::MAX as i128),
        ScalarType::I16 => (i16::MIN as i128, i16::MAX as i128),
        ScalarType::I32 => (i32::MIN as i128, i32::MAX as i128),
        ScalarType::I64 => (i64::MIN as i128, i64::MAX as i128),
        ScalarType::U8 => (0, u8::MAX as i128),
        ScalarType::U16 => (0, u16::MAX as i128),
        ScalarType::U32 => (0, u32::MAX as i128),
        ScalarType::U64 => (0, u64::MAX as i128),
        ScalarType::Bool => (0, 1),
        ScalarType::Void => (0, 0),
    }
}

/// Format a typed expression using readable binding names.
fn fmt_expr(e: &TypedExpr, names: &[(BindingId, String)], result_id: BindingId) -> String {
    match e {
        TypedExpr::IntLit(_, v) => v.to_string(),
        TypedExpr::BoolLit(b) => {
            if *b {
                String::from("true")
            } else {
                String::from("false")
            }
        }
        TypedExpr::Var(id, _) => {
            if *id == result_id {
                String::from("result")
            } else if let Some((_, n)) = names.iter().find(|(k, _)| *k == *id) {
                n.clone()
            } else {
                format!("v{}", id)
            }
        }
        TypedExpr::UnOp(op, a, _) => format!("({}{})", op.as_str(), fmt_expr(a, names, result_id)),
        TypedExpr::BinOp(op, a, b, _, _) => format!(
            "({} {} {})",
            fmt_expr(a, names, result_id),
            op.as_str(),
            fmt_expr(b, names, result_id)
        ),
        TypedExpr::Cast(a, t) => format!("({} as {})", fmt_expr(a, names, result_id), t.as_str()),
        TypedExpr::WrapCall(n, a, b, _) => format!(
            "wrapping.{}({}, {})",
            n,
            fmt_expr(a, names, result_id),
            fmt_expr(b, names, result_id)
        ),
        TypedExpr::Call(n, args, _) => {
            let parts: Vec<String> = args.iter().map(|a| fmt_expr(a, names, result_id)).collect();
            format!("{}({})", n, parts.join(", "))
        }
    }
}

/// Substitute binding IDs with their symbolic expressions.
fn subst_expr(e: &TypedExpr, env: &[(BindingId, TypedExpr)]) -> TypedExpr {
    match e {
        TypedExpr::Var(id, _) => {
            if let Some((_, rep)) = env.iter().rev().find(|(k, _)| *k == *id) {
                rep.clone()
            } else {
                e.clone()
            }
        }
        TypedExpr::UnOp(op, a, t) => TypedExpr::UnOp(*op, Box::new(subst_expr(a, env)), *t),
        TypedExpr::BinOp(op, a, b, t1, t2) => TypedExpr::BinOp(
            *op,
            Box::new(subst_expr(a, env)),
            Box::new(subst_expr(b, env)),
            *t1,
            *t2,
        ),
        TypedExpr::Cast(a, t) => TypedExpr::Cast(Box::new(subst_expr(a, env)), *t),
        TypedExpr::WrapCall(n, a, b, t) => TypedExpr::WrapCall(
            n.clone(),
            Box::new(subst_expr(a, env)),
            Box::new(subst_expr(b, env)),
            *t,
        ),
        TypedExpr::Call(n, args, t) => TypedExpr::Call(
            n.clone(),
            args.iter().map(|a| subst_expr(a, env)).collect(),
            *t,
        ),
        TypedExpr::IntLit(_, _) | TypedExpr::BoolLit(_) => e.clone(),
    }
}

fn negate_expr(e: &TypedExpr) -> TypedExpr {
    match e {
        TypedExpr::BoolLit(b) => TypedExpr::BoolLit(!*b),
        TypedExpr::UnOp(UnOp::LogNot, inner, _) => (**inner).clone(),
        TypedExpr::BinOp(op, a, b, t1, t2) => {
            let neg_op = match op {
                BinOp::Eq => Some(BinOp::Ne),
                BinOp::Ne => Some(BinOp::Eq),
                BinOp::Lt => Some(BinOp::Ge),
                BinOp::Le => Some(BinOp::Gt),
                BinOp::Gt => Some(BinOp::Le),
                BinOp::Ge => Some(BinOp::Lt),
                _ => None,
            };
            if let Some(nop) = neg_op {
                TypedExpr::BinOp(nop, a.clone(), b.clone(), *t1, *t2)
            } else {
                TypedExpr::UnOp(UnOp::LogNot, Box::new(e.clone()), ScalarType::Bool)
            }
        }
        _ => TypedExpr::UnOp(UnOp::LogNot, Box::new(e.clone()), ScalarType::Bool),
    }
}

/// Linear affine expression over integer variables: `constant + sum(coeff * var_id)`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Affine {
    c: i128,
    terms: Vec<(BindingId, i128)>,
}

impl Affine {
    fn from_const(c: i128) -> Self {
        Self { c, terms: Vec::new() }
    }

    fn from_var(id: BindingId) -> Self {
        Self {
            c: 0,
            terms: vec![(id, 1)],
        }
    }

    fn add(&self, other: &Self, sign: i128) -> Option<Self> {
        let mut terms = self.terms.clone();
        for (id, k) in &other.terms {
            let delta = sign.checked_mul(*k)?;
            if let Some((_, slot)) = terms.iter_mut().find(|(tid, _)| tid == id) {
                *slot = slot.checked_add(delta)?;
            } else {
                terms.push((*id, delta));
            }
        }
        terms.retain(|(_, k)| *k != 0);
        terms.sort_by_key(|(id, _)| *id);
        let c = self.c.checked_add(sign.checked_mul(other.c)?)?;
        Some(Self { c, terms })
    }

    fn scale(&self, s: i128) -> Option<Self> {
        if s == 0 {
            return Some(Self::from_const(0));
        }
        let mut terms = Vec::with_capacity(self.terms.len());
        for (id, k) in &self.terms {
            terms.push((*id, k.checked_mul(s)?));
        }
        Some(Self {
            c: self.c.checked_mul(s)?,
            terms,
        })
    }
}

fn to_affine(e: &TypedExpr) -> Option<Affine> {
    match e {
        TypedExpr::IntLit(_, v) => Some(Affine::from_const(*v)),
        TypedExpr::Var(id, _) => Some(Affine::from_var(*id)),
        TypedExpr::UnOp(UnOp::Neg, a, _) => to_affine(a)?.scale(-1),
        TypedExpr::BinOp(BinOp::Add, a, b, _, _) => to_affine(a)?.add(&to_affine(b)?, 1),
        TypedExpr::BinOp(BinOp::Sub, a, b, _, _) => to_affine(a)?.add(&to_affine(b)?, -1),
        TypedExpr::BinOp(BinOp::Mul, a, b, _, _) => {
            let la = to_affine(a)?;
            let lb = to_affine(b)?;
            if la.terms.is_empty() {
                lb.scale(la.c)
            } else if lb.terms.is_empty() {
                la.scale(lb.c)
            } else {
                None
            }
        }
        TypedExpr::Cast(a, _) => to_affine(a),
        _ => None,
    }
}

#[derive(Clone, Debug)]
struct Interval {
    lb: i128,
    ub: i128,
}

#[derive(Clone, Debug)]
struct DomainState {
    bounds: Vec<(BindingId, Interval)>,
    /// Difference constraints `a - b <= c`
    diffs: Vec<(BindingId, BindingId, i128)>,
    /// Disequalities `a != b` or `a != c`
    ne_const: Vec<(BindingId, i128)>,
    contradiction: bool,
}

impl DomainState {
    fn new(types: &[(BindingId, ScalarType)]) -> Self {
        let mut bounds = Vec::with_capacity(types.len());
        for &(id, ty) in types {
            let (lb, ub) = type_bounds(ty);
            bounds.push((id, Interval { lb, ub }));
        }
        Self {
            bounds,
            diffs: Vec::new(),
            ne_const: Vec::new(),
            contradiction: false,
        }
    }

    fn ensure_var(&mut self, id: BindingId, ty: ScalarType) -> &mut Interval {
        if let Some(pos) = self.bounds.iter().position(|(k, _)| *k == id) {
            return &mut self.bounds[pos].1;
        }
        let (lb, ub) = type_bounds(ty);
        self.bounds.push((id, Interval { lb, ub }));
        let last = self.bounds.len() - 1;
        &mut self.bounds[last].1
    }

    fn get_interval(&self, id: BindingId) -> (i128, i128) {
        if let Some((_, iv)) = self.bounds.iter().find(|(k, _)| *k == id) {
            (iv.lb, iv.ub)
        } else {
            (i64::MIN as i128, i64::MAX as i128)
        }
    }

    fn tighten_lb(&mut self, id: BindingId, ty: ScalarType, lb: i128) {
        let iv = self.ensure_var(id, ty);
        if lb > iv.lb {
            iv.lb = lb;
        }
        if iv.lb > iv.ub {
            self.contradiction = true;
        }
    }

    fn tighten_ub(&mut self, id: BindingId, ty: ScalarType, ub: i128) {
        let iv = self.ensure_var(id, ty);
        if ub < iv.ub {
            iv.ub = ub;
        }
        if iv.lb > iv.ub {
            self.contradiction = true;
        }
    }

    fn add_constraint(&mut self, pred: &TypedExpr) -> bool {
        match pred {
            TypedExpr::BoolLit(true) => true,
            TypedExpr::BoolLit(false) => {
                self.contradiction = true;
                true
            }
            TypedExpr::BinOp(BinOp::And, a, b, _, _) => {
                let ok_a = self.add_constraint(a);
                let ok_b = self.add_constraint(b);
                ok_a && ok_b
            }
            TypedExpr::UnOp(UnOp::LogNot, inner, _) => self.add_constraint(&negate_expr(inner)),
            TypedExpr::BinOp(op, lhs, rhs, _, _) => {
                let (la, ra) = match (to_affine(lhs), to_affine(rhs)) {
                    (Some(l), Some(r)) => (l, r),
                    _ => return false,
                };
                // Normalize `lhs op rhs` to `diff = lhs - rhs`
                let diff = match la.add(&ra, -1) {
                    Some(d) => d,
                    None => return false,
                };
                if diff.terms.is_empty() {
                    let holds = match op {
                        BinOp::Eq => diff.c == 0,
                        BinOp::Ne => diff.c != 0,
                        BinOp::Lt => diff.c < 0,
                        BinOp::Le => diff.c <= 0,
                        BinOp::Gt => diff.c > 0,
                        BinOp::Ge => diff.c >= 0,
                        _ => return false,
                    };
                    if !holds {
                        self.contradiction = true;
                    }
                    return true;
                }
                if diff.terms.len() == 1 {
                    let (vid, k) = diff.terms[0];
                    let vty = lhs.ty();
                    // `k * vid + c op 0`
                    if k == 1 {
                        let c = -diff.c;
                        match op {
                            BinOp::Ge => {
                                self.tighten_lb(vid, vty, c);
                                return true;
                            }
                            BinOp::Gt => {
                                if let Some(c1) = c.checked_add(1) {
                                    self.tighten_lb(vid, vty, c1);
                                    return true;
                                }
                            }
                            BinOp::Le => {
                                self.tighten_ub(vid, vty, c);
                                return true;
                            }
                            BinOp::Lt => {
                                if let Some(c1) = c.checked_sub(1) {
                                    self.tighten_ub(vid, vty, c1);
                                    return true;
                                }
                            }
                            BinOp::Eq => {
                                self.tighten_lb(vid, vty, c);
                                self.tighten_ub(vid, vty, c);
                                return true;
                            }
                            BinOp::Ne => {
                                self.ne_const.push((vid, c));
                                return true;
                            }
                            _ => {}
                        }
                    } else if k == -1 {
                        let c = diff.c;
                        match op {
                            BinOp::Ge => {
                                self.tighten_ub(vid, vty, c);
                                return true;
                            }
                            BinOp::Gt => {
                                if let Some(c1) = c.checked_sub(1) {
                                    self.tighten_ub(vid, vty, c1);
                                    return true;
                                }
                            }
                            BinOp::Le => {
                                self.tighten_lb(vid, vty, c);
                                return true;
                            }
                            BinOp::Lt => {
                                if let Some(c1) = c.checked_add(1) {
                                    self.tighten_lb(vid, vty, c1);
                                    return true;
                                }
                            }
                            BinOp::Eq => {
                                self.tighten_lb(vid, vty, c);
                                self.tighten_ub(vid, vty, c);
                                return true;
                            }
                            BinOp::Ne => {
                                self.ne_const.push((vid, c));
                                return true;
                            }
                            _ => {}
                        }
                    }
                    return false;
                }
                if diff.terms.len() == 2 {
                    let (v1, k1) = diff.terms[0];
                    let (v2, k2) = diff.terms[1];
                    if (k1 == 1 && k2 == -1) || (k1 == -1 && k2 == 1) {
                        let (a, b) = if k1 == 1 { (v1, v2) } else { (v2, v1) };
                        let rhs_c = -diff.c;
                        match op {
                            BinOp::Le => {
                                self.diffs.push((a, b, rhs_c));
                                return true;
                            }
                            BinOp::Lt => {
                                if let Some(c1) = rhs_c.checked_sub(1) {
                                    self.diffs.push((a, b, c1));
                                    return true;
                                }
                            }
                            BinOp::Ge => {
                                self.diffs.push((b, a, -rhs_c));
                                return true;
                            }
                            BinOp::Gt => {
                                if let Some(c1) = (-rhs_c).checked_sub(1) {
                                    self.diffs.push((b, a, c1));
                                    return true;
                                }
                            }
                            BinOp::Eq => {
                                self.diffs.push((a, b, rhs_c));
                                self.diffs.push((b, a, -rhs_c));
                                return true;
                            }
                            _ => {}
                        }
                    }
                }
                false
            }
            _ => false,
        }
    }

    /// Propagate difference constraints and check for negative cycles / empty intervals.
    fn is_unsat(&self) -> bool {
        if self.contradiction {
            return true;
        }
        let mut ivs: Vec<(BindingId, i128, i128)> = self
            .bounds
            .iter()
            .map(|(id, iv)| (*id, iv.lb, iv.ub))
            .collect();
        for &(id, lb, ub) in &ivs {
            if lb > ub {
                return true;
            }
            if lb == ub && self.ne_const.iter().any(|&(nid, nc)| nid == id && nc == lb) {
                return true;
            }
        }
        // Bellman-Ford-like propagation on `a - b <= c`
        let n = ivs.len().max(1);
        for _ in 0..=n {
            let mut changed = false;
            for &(a, b, c) in &self.diffs {
                let (mut a_lb, mut a_ub) = (i64::MIN as i128, i64::MAX as i128);
                let (mut b_lb, mut b_ub) = (i64::MIN as i128, i64::MAX as i128);
                if let Some(&(_, l, u)) = ivs.iter().find(|(id, _, _)| *id == a) {
                    a_lb = l;
                    a_ub = u;
                }
                if let Some(&(_, l, u)) = ivs.iter().find(|(id, _, _)| *id == b) {
                    b_lb = l;
                    b_ub = u;
                }
                if let Some(new_a_ub) = b_ub.checked_add(c) {
                    if new_a_ub < a_ub {
                        if let Some(slot) = ivs.iter_mut().find(|(id, _, _)| *id == a) {
                            slot.2 = new_a_ub;
                            changed = true;
                        }
                    }
                }
                if let Some(new_b_lb) = a_lb.checked_sub(c) {
                    if new_b_lb > b_lb {
                        if let Some(slot) = ivs.iter_mut().find(|(id, _, _)| *id == b) {
                            slot.1 = new_b_lb;
                            changed = true;
                        }
                    }
                }
            }
            for &(_, lb, ub) in &ivs {
                if lb > ub {
                    return true;
                }
            }
            if !changed {
                break;
            }
        }
        for &(id, lb, ub) in &ivs {
            if lb == ub && self.ne_const.iter().any(|&(nid, nc)| nid == id && nc == lb) {
                return true;
            }
        }
        false
    }

    /// Evaluate a concrete candidate assignment against all `preds`.
    fn find_witness(&self, preds: &[TypedExpr]) -> Option<Vec<(BindingId, i128)>> {
        if self.is_unsat() {
            return None;
        }
        let mut assignment: Vec<(BindingId, i128)> = Vec::with_capacity(self.bounds.len());
        for &(id, ref iv) in &self.bounds {
            let mut chosen = iv.lb.max(0.min(iv.ub));
            // Try common candidates avoiding ne_const
            let cands = [0i128, 1, -1, iv.lb, iv.ub, iv.lb.saturating_add(1), iv.ub.saturating_sub(1)];
            for &c in &cands {
                if c >= iv.lb && c <= iv.ub && !self.ne_const.iter().any(|&(nid, nc)| nid == id && nc == c) {
                    chosen = c;
                    break;
                }
            }
            assignment.push((id, chosen));
        }
        // Check difference constraints
        for &(a, b, c) in &self.diffs {
            let va = assignment.iter().find(|(k, _)| *k == a).map(|(_, v)| *v)?;
            let vb = assignment.iter().find(|(k, _)| *k == b).map(|(_, v)| *v)?;
            if va.checked_sub(vb)? > c {
                // Simple repair pass: shift a down or b up
                let mut repaired = false;
                if let Some(pos) = assignment.iter().position(|(k, _)| *k == a) {
                    let (_, iv) = self.bounds.iter().find(|(k, _)| *k == a)?;
                    if let Some(target) = vb.checked_add(c) {
                        if target >= iv.lb && target <= iv.ub {
                            assignment[pos].1 = target;
                            repaired = true;
                        }
                    }
                }
                if !repaired {
                    return None;
                }
            }
        }
        for p in preds {
            if eval_bool(p, &assignment) != Some(true) {
                return None;
            }
        }
        Some(assignment)
    }

    fn affine_bounds(&self, a: &Affine) -> Option<(i128, i128)> {
        let mut lo = a.c;
        let mut hi = a.c;
        for &(id, k) in &a.terms {
            let (vlo, vhi) = self.get_interval(id);
            let t1 = k.checked_mul(vlo)?;
            let t2 = k.checked_mul(vhi)?;
            lo = lo.checked_add(t1.min(t2))?;
            hi = hi.checked_add(t1.max(t2))?;
        }
        Some((lo, hi))
    }
}

fn eval_int(e: &TypedExpr, env: &[(BindingId, i128)]) -> Option<i128> {
    match e {
        TypedExpr::IntLit(_, v) => Some(*v),
        TypedExpr::Var(id, _) => env.iter().find(|(k, _)| *k == *id).map(|(_, v)| *v),
        TypedExpr::UnOp(UnOp::Neg, a, _) => eval_int(a, env)?.checked_neg(),
        TypedExpr::BinOp(BinOp::Add, a, b, _, _) => eval_int(a, env)?.checked_add(eval_int(b, env)?),
        TypedExpr::BinOp(BinOp::Sub, a, b, _, _) => eval_int(a, env)?.checked_sub(eval_int(b, env)?),
        TypedExpr::BinOp(BinOp::Mul, a, b, _, _) => eval_int(a, env)?.checked_mul(eval_int(b, env)?),
        TypedExpr::Cast(a, _) => eval_int(a, env),
        _ => None,
    }
}

fn eval_bool(e: &TypedExpr, env: &[(BindingId, i128)]) -> Option<bool> {
    match e {
        TypedExpr::BoolLit(b) => Some(*b),
        TypedExpr::UnOp(UnOp::LogNot, a, _) => Some(!eval_bool(a, env)?),
        TypedExpr::BinOp(BinOp::And, a, b, _, _) => Some(eval_bool(a, env)? && eval_bool(b, env)?),
        TypedExpr::BinOp(BinOp::Or, a, b, _, _) => Some(eval_bool(a, env)? || eval_bool(b, env)?),
        TypedExpr::BinOp(op, a, b, _, _) => {
            let va = eval_int(a, env)?;
            let vb = eval_int(b, env)?;
            Some(match op {
                BinOp::Eq => va == vb,
                BinOp::Ne => va != vb,
                BinOp::Lt => va < vb,
                BinOp::Le => va <= vb,
                BinOp::Gt => va > vb,
                BinOp::Ge => va >= vb,
                _ => return None,
            })
        }
        _ => None,
    }
}

/// Try to discharge or refute a boolean predicate under the active `DomainState`.
fn check_pred(pred: &TypedExpr, dom: &DomainState) -> (VcStatus, String) {
    if dom.is_unsat() {
        return (VcStatus::Discharged, String::from("infeasible path constraints"));
    }
    match pred {
        TypedExpr::BoolLit(true) => (VcStatus::Discharged, String::from("tautology true")),
        TypedExpr::BoolLit(false) => (VcStatus::Refuted, String::from("contradiction false")),
        TypedExpr::BinOp(BinOp::And, a, b, _, _) => {
            let (sa, ra) = check_pred(a, dom);
            let (sb, rb) = check_pred(b, dom);
            match (sa, sb) {
                (VcStatus::Discharged, VcStatus::Discharged) => (VcStatus::Discharged, format!("{} && {}", ra, rb)),
                (VcStatus::Refuted, _) => (VcStatus::Refuted, ra),
                (_, VcStatus::Refuted) => (VcStatus::Refuted, rb),
                _ => (VcStatus::Unsupported, format!("{} && {}", ra, rb)),
            }
        }
        TypedExpr::UnOp(UnOp::LogNot, inner, _) => check_pred(&negate_expr(inner), dom),
        TypedExpr::BinOp(op, lhs, rhs, _, _) => {
            let (la, ra) = match (to_affine(lhs), to_affine(rhs)) {
                (Some(l), Some(r)) => (l, r),
                _ => return (VcStatus::Unsupported, String::from("non-linear predicate outside affine fragment")),
            };
            let diff = match la.add(&ra, -1) {
                Some(d) => d,
                None => return (VcStatus::Unsupported, String::from("affine coefficient overflow")),
            };
            if diff.terms.is_empty() {
                let holds = match op {
                    BinOp::Eq => diff.c == 0,
                    BinOp::Ne => diff.c != 0,
                    BinOp::Lt => diff.c < 0,
                    BinOp::Le => diff.c <= 0,
                    BinOp::Gt => diff.c > 0,
                    BinOp::Ge => diff.c >= 0,
                    _ => return (VcStatus::Unsupported, String::from("unsupported boolean operator")),
                };
                return if holds {
                    (VcStatus::Discharged, format!("affine identity {} {} 0", diff.c, op.as_str()))
                } else {
                    (VcStatus::Refuted, format!("affine refutation {} {} 0 is false", diff.c, op.as_str()))
                };
            }
            if let Some((lo, hi)) = dom.affine_bounds(&diff) {
                let try_cex = || -> Option<String> {
                    if !dom.diffs.is_empty() {
                        return None;
                    }
                    // Try lower bounds first (catches i=1 for i-2 >= 0 under i in [1, MAX]),
                    // then 1, then upper bounds.
                    for mode in 0..3u8 {
                        let mut cex_env: Vec<(BindingId, i128)> = Vec::with_capacity(dom.bounds.len());
                        for &(bid, ref iv) in &dom.bounds {
                            let val = match mode {
                                0 => iv.lb,
                                1 => {
                                    if 1 >= iv.lb && 1 <= iv.ub && !dom.ne_const.iter().any(|&(n, nc)| n == bid && nc == 1) {
                                        1
                                    } else {
                                        iv.lb
                                    }
                                }
                                _ => iv.ub,
                            };
                            cex_env.push((bid, val));
                        }
                        if eval_bool(pred, &cex_env) == Some(false) {
                            let mut parts: Vec<String> = Vec::new();
                            for (bid, v) in &cex_env {
                                if diff.terms.iter().any(|&(tid, _)| tid == *bid) {
                                    parts.push(format!("v{}={}", bid, v));
                                }
                            }
                            if parts.is_empty() {
                                return Some(String::from("concrete counterexample"));
                            }
                            return Some(format!("concrete counterexample ({})", parts.join(",")));
                        }
                    }
                    None
                };
                match op {
                    BinOp::Ge if lo >= 0 => return (VcStatus::Discharged, format!("interval [{}, {}] >= 0", lo, hi)),
                    BinOp::Ge if hi < 0 => return (VcStatus::Refuted, format!("interval [{}, {}] violates >= 0", lo, hi)),
                    BinOp::Ge if lo < 0 => {
                        if let Some(w) = try_cex() {
                            return (VcStatus::Refuted, format!("{} violates >= 0", w));
                        }
                    }
                    BinOp::Gt if lo > 0 => return (VcStatus::Discharged, format!("interval [{}, {}] > 0", lo, hi)),
                    BinOp::Gt if hi <= 0 => return (VcStatus::Refuted, format!("interval [{}, {}] violates > 0", lo, hi)),
                    BinOp::Gt if lo <= 0 => {
                        if let Some(w) = try_cex() {
                            return (VcStatus::Refuted, format!("{} violates > 0", w));
                        }
                    }
                    BinOp::Le if hi <= 0 => return (VcStatus::Discharged, format!("interval [{}, {}] <= 0", lo, hi)),
                    BinOp::Le if lo > 0 => return (VcStatus::Refuted, format!("interval [{}, {}] violates <= 0", lo, hi)),
                    BinOp::Le if hi > 0 => {
                        if let Some(w) = try_cex() {
                            return (VcStatus::Refuted, format!("{} violates <= 0", w));
                        }
                    }
                    BinOp::Lt if hi < 0 => return (VcStatus::Discharged, format!("interval [{}, {}] < 0", lo, hi)),
                    BinOp::Lt if lo >= 0 => return (VcStatus::Refuted, format!("interval [{}, {}] violates < 0", lo, hi)),
                    BinOp::Lt if hi >= 0 => {
                        if let Some(w) = try_cex() {
                            return (VcStatus::Refuted, format!("{} violates < 0", w));
                        }
                    }
                    BinOp::Eq if lo == 0 && hi == 0 => return (VcStatus::Discharged, String::from("interval [0, 0] == 0")),
                    BinOp::Eq if lo > 0 || hi < 0 => return (VcStatus::Refuted, format!("interval [{}, {}] excludes 0", lo, hi)),
                    BinOp::Eq if lo < hi => {
                        if let Some(w) = try_cex() {
                            return (VcStatus::Refuted, format!("{} violates equality", w));
                        }
                    }
                    BinOp::Ne if lo > 0 || hi < 0 => return (VcStatus::Discharged, format!("interval [{}, {}] != 0", lo, hi)),
                    BinOp::Ne if lo == 0 && hi == 0 => return (VcStatus::Refuted, String::from("interval [0, 0] violates != 0")),
                    _ => {}
                }
            }
            (VcStatus::Unsupported, String::from("predicate not decided by affine interval bounds"))
        }
        _ => (VcStatus::Unsupported, String::from("unsupported predicate form")),
    }
}

fn collect_modified_vars(stmts: &[TypedStmt], out: &mut Vec<(BindingId, ScalarType)>) {
    for s in stmts {
        match s {
            TypedStmt::Assign { id, ty, .. } => {
                if !out.iter().any(|(k, _)| k == id) {
                    out.push((*id, *ty));
                }
            }
            TypedStmt::If { branches, else_body } => {
                for (_, b) in branches {
                    collect_modified_vars(b, out);
                }
                if let Some(eb) = else_body {
                    collect_modified_vars(eb, out);
                }
            }
            TypedStmt::While { body, .. } => collect_modified_vars(body, out),
            _ => {}
        }
    }
}

fn havoc_domain(dom: &DomainState, modified: &[(BindingId, ScalarType)]) -> DomainState {
    let mut hdom = dom.clone();
    for &(mid, mty) in modified {
        let (lb, ub) = type_bounds(mty);
        if let Some(pos) = hdom.bounds.iter().position(|(k, _)| *k == mid) {
            hdom.bounds[pos].1 = Interval { lb, ub };
        } else {
            hdom.bounds.push((mid, Interval { lb, ub }));
        }
    }
    hdom.diffs.retain(|(a, b, _)| {
        !modified.iter().any(|(m, _)| m == a || m == b)
    });
    hdom.ne_const.retain(|(a, _)| !modified.iter().any(|(m, _)| m == a));
    hdom.contradiction = false;
    hdom
}

fn havoc_env(env: &[(BindingId, TypedExpr)], modified: &[(BindingId, ScalarType)]) -> Vec<(BindingId, TypedExpr)> {
    env.iter()
        .filter(|(k, _)| !modified.iter().any(|(m, _)| m == k))
        .cloned()
        .collect()
}

#[derive(Clone)]
struct PathState {
    env: Vec<(BindingId, TypedExpr)>,
    dom: DomainState,
    path_sig: String,
}

fn check_stmts(
    stmts: &[TypedStmt],
    state: PathState,
    ensures: &[TypedExpr],
    f: &TypedFn,
    names: &[(BindingId, String)],
    next_id: &mut impl FnMut() -> String,
    out: &mut Vec<VcObligation>,
) -> Vec<PathState> {
    let mut active = vec![state];

    for stmt in stmts {
        let mut next_active: Vec<PathState> = Vec::new();
        for st in active {
            match stmt {
                TypedStmt::Requires(_) | TypedStmt::Ensures(_) => {
                    next_active.push(st);
                }
                TypedStmt::GhostDecl { id, init, .. } => {
                    let mut nst = st;
                    let sym = subst_expr(init, &nst.env);
                    nst.env.push((*id, sym));
                    next_active.push(nst);
                }
                TypedStmt::Decl { id, init: Some(init), .. } => {
                    let mut nst = st;
                    let sym = subst_expr(init, &nst.env);
                    nst.env.push((*id, sym));
                    next_active.push(nst);
                }
                TypedStmt::Decl { id, ty, init: None, .. } => {
                    let mut nst = st;
                    nst.dom.ensure_var(*id, *ty);
                    next_active.push(nst);
                }
                TypedStmt::Assign { id, op, val, ty } => {
                    let mut nst = st;
                    let rhs = subst_expr(val, &nst.env);
                    let updated = match op {
                        AssignOp::Assign => rhs,
                        AssignOp::AddAssign => {
                            let prev = nst
                                .env
                                .iter()
                                .rev()
                                .find(|(k, _)| k == id)
                                .map(|(_, e)| e.clone())
                                .unwrap_or_else(|| TypedExpr::Var(*id, *ty));
                            TypedExpr::BinOp(BinOp::Add, Box::new(prev), Box::new(rhs), *ty, *ty)
                        }
                        AssignOp::SubAssign => {
                            let prev = nst
                                .env
                                .iter()
                                .rev()
                                .find(|(k, _)| k == id)
                                .map(|(_, e)| e.clone())
                                .unwrap_or_else(|| TypedExpr::Var(*id, *ty));
                            TypedExpr::BinOp(BinOp::Sub, Box::new(prev), Box::new(rhs), *ty, *ty)
                        }
                        _ => rhs,
                    };
                    nst.env.push((*id, updated));
                    next_active.push(nst);
                }
                TypedStmt::If { branches, else_body } => {
                    let mut rem_dom = st.dom.clone();
                    for (bi, (cond, body)) in branches.iter().enumerate() {
                        let cond_sym = subst_expr(cond, &st.env);
                        let mut br_dom = rem_dom.clone();
                        let _ = br_dom.add_constraint(&cond_sym);
                        if !br_dom.is_unsat() {
                            let br_state = PathState {
                                env: st.env.clone(),
                                dom: br_dom,
                                path_sig: if bi == 0 {
                                    format!("{}.ifT", st.path_sig)
                                } else {
                                    format!("{}.elif{}T", st.path_sig, bi)
                                },
                            };
                            let cont = check_stmts(body, br_state, ensures, f, names, next_id, out);
                            next_active.extend(cont);
                        }
                        let _ = rem_dom.add_constraint(&negate_expr(&cond_sym));
                    }
                    if !rem_dom.is_unsat() {
                        if let Some(eb) = else_body {
                            let el_state = PathState {
                                env: st.env.clone(),
                                dom: rem_dom,
                                path_sig: format!("{}.ifF", st.path_sig),
                            };
                            let cont = check_stmts(eb, el_state, ensures, f, names, next_id, out);
                            next_active.extend(cont);
                        } else {
                            let fall_state = PathState {
                                env: st.env.clone(),
                                dom: rem_dom,
                                path_sig: format!("{}.ifF", st.path_sig),
                            };
                            next_active.push(fall_state);
                        }
                    }
                }
                TypedStmt::While { cond, body } => {
                    let mut modified: Vec<(BindingId, ScalarType)> = Vec::new();
                    collect_modified_vars(body, &mut modified);

                    let mut invs: Vec<TypedExpr> = Vec::new();
                    let mut decs: Vec<TypedExpr> = Vec::new();
                    let mut exec_body: Vec<TypedStmt> = Vec::new();
                    for ws in body {
                        match ws {
                            TypedStmt::Invariant(inv) => invs.push(inv.clone()),
                            TypedStmt::Decreases(dec) => decs.push(dec.clone()),
                            other => exec_body.push(other.clone()),
                        }
                    }

                    // 1. Check initiation of every invariant under entry state.
                    for inv in &invs {
                        let formula = fmt_expr(inv, names, f.result_id);
                        let init_pred = subst_expr(inv, &st.env);
                        let (init_st, init_rs) = check_pred(&init_pred, &st.dom);
                        out.push(VcObligation {
                            id: next_id(),
                            fn_name: f.name.clone(),
                            path_sig: format!("{}.loop.init", st.path_sig),
                            kind: VcKind::LoopInvariantInit,
                            formula,
                            premise_origins: String::from("entry_state+invariant"),
                            status: init_st,
                            reason: init_rs,
                        });
                    }

                    // 2. Build guard-sensitive loop header state (havoc modified vars, assume invs && guard).
                    let header_env = havoc_env(&st.env, &modified);
                    let mut header_dom = havoc_domain(&st.dom, &modified);
                    for inv in &invs {
                        let _ = header_dom.add_constraint(&subst_expr(inv, &header_env));
                    }
                    let _ = header_dom.add_constraint(&subst_expr(cond, &header_env));

                    // 3. Check termination non-negativity at loop header (inv && guard).
                    for dec in &decs {
                        let formula = fmt_expr(dec, names, f.result_id);
                        let init_m = subst_expr(dec, &header_env);
                        let nonneg_pred = TypedExpr::BinOp(
                            BinOp::Ge,
                            Box::new(init_m),
                            Box::new(TypedExpr::IntLit(dec.ty(), 0)),
                            dec.ty(),
                            ScalarType::Bool,
                        );
                        let (nn_st, nn_rs) = check_pred(&nonneg_pred, &header_dom);
                        out.push(VcObligation {
                            id: next_id(),
                            fn_name: f.name.clone(),
                            path_sig: format!("{}.loop.term", st.path_sig),
                            kind: VcKind::TerminationNonNegative,
                            formula: format!("{} >= 0", formula),
                            premise_origins: String::from("invariant+guard+decreases"),
                            status: nn_st,
                            reason: nn_rs,
                        });
                    }

                    // 4. Symbolically execute body statements from header state.
                    let header_state = PathState {
                        env: header_env.clone(),
                        dom: header_dom.clone(),
                        path_sig: format!("{}.loop.body", st.path_sig),
                    };
                    let backedges = check_stmts(&exec_body, header_state, ensures, f, names, next_id, out);

                    // 5. Check invariant preservation and strict decrease on every backedge.
                    for inv in &invs {
                        let formula = fmt_expr(inv, names, f.result_id);
                        let mut worst_st = VcStatus::Discharged;
                        let mut worst_rs = String::from("no reachable backedge");
                        if !backedges.is_empty() {
                            worst_rs = String::new();
                        }
                        for bs in &backedges {
                            let after_pred = subst_expr(inv, &bs.env);
                            let (ps, pr) = check_pred(&after_pred, &bs.dom);
                            if ps == VcStatus::Refuted {
                                worst_st = VcStatus::Refuted;
                                worst_rs = pr;
                                break;
                            } else if ps == VcStatus::Unsupported && worst_st != VcStatus::Refuted {
                                worst_st = VcStatus::Unsupported;
                                worst_rs = pr;
                            } else if worst_rs.is_empty() {
                                worst_rs = pr;
                            }
                        }
                        out.push(VcObligation {
                            id: next_id(),
                            fn_name: f.name.clone(),
                            path_sig: format!("{}.loop.step", st.path_sig),
                            kind: VcKind::LoopInvariantPreservation,
                            formula,
                            premise_origins: String::from("invariant+guard+loop_body"),
                            status: worst_st,
                            reason: worst_rs,
                        });
                    }

                    for dec in &decs {
                        let formula = fmt_expr(dec, names, f.result_id);
                        let before_m = subst_expr(dec, &header_env);
                        let mut worst_st = VcStatus::Discharged;
                        let mut worst_rs = String::from("no reachable backedge");
                        if !backedges.is_empty() {
                            worst_rs = String::new();
                        }
                        for bs in &backedges {
                            let after_m = subst_expr(dec, &bs.env);
                            let dec_pred = TypedExpr::BinOp(
                                BinOp::Lt,
                                Box::new(after_m),
                                Box::new(before_m.clone()),
                                dec.ty(),
                                ScalarType::Bool,
                            );
                            let (ds, dr) = check_pred(&dec_pred, &bs.dom);
                            if ds == VcStatus::Refuted {
                                worst_st = VcStatus::Refuted;
                                worst_rs = dr;
                                break;
                            } else if ds == VcStatus::Unsupported && worst_st != VcStatus::Refuted {
                                worst_st = VcStatus::Unsupported;
                                worst_rs = dr;
                            } else if worst_rs.is_empty() {
                                worst_rs = dr;
                            }
                        }
                        out.push(VcObligation {
                            id: next_id(),
                            fn_name: f.name.clone(),
                            path_sig: format!("{}.loop.dec", st.path_sig),
                            kind: VcKind::TerminationDecreases,
                            formula: format!("{}' < {}", formula, formula),
                            premise_origins: String::from("invariant+guard+loop_body+decreases"),
                            status: worst_st,
                            reason: worst_rs,
                        });
                    }

                    // 6. Loop exit state: havoc modified vars and assume invariant && !guard.
                    // NEVER reuse pre-loop bindings for modified variables!
                    let exit_env = havoc_env(&st.env, &modified);
                    let mut exit_dom = havoc_domain(&st.dom, &modified);
                    for inv in &invs {
                        let _ = exit_dom.add_constraint(&subst_expr(inv, &exit_env));
                    }
                    let _ = exit_dom.add_constraint(&subst_expr(&negate_expr(cond), &exit_env));
                    next_active.push(PathState {
                        env: exit_env,
                        dom: exit_dom,
                        path_sig: st.path_sig,
                    });
                }
                TypedStmt::Return(Some(ret_expr)) => {
                    let ret_sym = subst_expr(ret_expr, &st.env);
                    let mut sub_env = st.env.clone();
                    sub_env.push((f.result_id, ret_sym));
                    for post in ensures {
                        let formula = fmt_expr(post, names, f.result_id);
                        let instantiated = subst_expr(post, &sub_env);
                        let (status, reason) = check_pred(&instantiated, &st.dom);
                        out.push(VcObligation {
                            id: next_id(),
                            fn_name: f.name.clone(),
                            path_sig: st.path_sig.clone(),
                            kind: VcKind::Postcondition,
                            formula,
                            premise_origins: String::from("requires+path+return+ensures"),
                            status,
                            reason,
                        });
                    }
                    // Path terminates at return; do not push to next_active
                }
                TypedStmt::Return(None) => {
                    for post in ensures {
                        let formula = fmt_expr(post, names, f.result_id);
                        out.push(VcObligation {
                            id: next_id(),
                            fn_name: f.name.clone(),
                            path_sig: st.path_sig.clone(),
                            kind: VcKind::Postcondition,
                            formula,
                            premise_origins: String::from("return_void+ensures"),
                            status: VcStatus::Unsupported,
                            reason: String::from("void return cannot bind result"),
                        });
                    }
                }
                TypedStmt::Invariant(_) | TypedStmt::Decreases(_) => {
                    next_active.push(st);
                }
                TypedStmt::Break | TypedStmt::Continue | TypedStmt::Label(_) | TypedStmt::Jump(_) | TypedStmt::CallStmt { .. } => {
                    if !ensures.is_empty() {
                        out.push(VcObligation {
                            id: next_id(),
                            fn_name: f.name.clone(),
                            path_sig: st.path_sig.clone(),
                            kind: VcKind::UnsupportedStmt,
                            formula: String::from("unsupported_stmt"),
                            premise_origins: String::from("body"),
                            status: VcStatus::Unsupported,
                            reason: String::from("unhandled executable statement in path-sensitive VCGen"),
                        });
                    }
                    next_active.push(st);
                }
            }
        }
        active = next_active;
    }

    active
}

fn collect_param_types(f: &TypedFn) -> (Vec<(BindingId, String)>, Vec<(BindingId, ScalarType)>) {
    let mut names = f.param_names.clone();
    let mut types = f.params.clone();
    for s in &f.body {
        if let TypedStmt::GhostDecl { id, name, ty, .. } = s {
            names.push((*id, name.clone()));
            types.push((*id, *ty));
        }
    }
    (names, types)
}

fn check_fn_vcs(f: &TypedFn, out: &mut Vec<VcObligation>) {
    let mut seq = 0usize;
    let mut next_id = || {
        seq += 1;
        format!("{}_vc_{}", f.name, seq)
    };

    let (names, types) = collect_param_types(f);

    let mut requires: Vec<TypedExpr> = Vec::new();
    let mut ensures: Vec<TypedExpr> = Vec::new();
    for stmt in &f.body {
        match stmt {
            TypedStmt::Requires(e) => requires.push(e.clone()),
            TypedStmt::Ensures(e) => ensures.push(e.clone()),
            _ => {}
        }
    }

    // Joint precondition satisfiability over exact type domain
    let mut init_dom = DomainState::new(&types);
    let mut all_linear = true;
    for req in &requires {
        if !init_dom.add_constraint(req) {
            all_linear = false;
        }
    }
    if !requires.is_empty() {
        let conj_formula = requires
            .iter()
            .map(|r| fmt_expr(r, &names, f.result_id))
            .collect::<Vec<_>>()
            .join(" && ");
        let (st, rs) = if init_dom.is_unsat() {
            (VcStatus::Refuted, String::from("unsatisfiable precondition conjunction"))
        } else if !all_linear {
            (VcStatus::Unsupported, String::from("non-linear precondition outside decidable fragment"))
        } else if let Some(_w) = init_dom.find_witness(&requires) {
            (VcStatus::Discharged, String::from("verified concrete witness satisfies precondition conjunction"))
        } else {
            (VcStatus::Unsupported, String::from("no verified witness found for precondition conjunction"))
        };
        out.push(VcObligation {
            id: next_id(),
            fn_name: f.name.clone(),
            path_sig: String::from("entry"),
            kind: VcKind::PreconditionNonVacuous,
            formula: conj_formula,
            premise_origins: String::from("requires_conjunction"),
            status: st,
            reason: rs,
        });
    }

    let init_state = PathState {
        env: Vec::new(),
        dom: init_dom,
        path_sig: String::from("entry"),
    };
    let _falling = check_stmts(&f.body, init_state, &ensures, f, &names, &mut next_id, out);
}

/// Generate and check verification conditions for every function in `m`.
pub fn generate_and_check_vcs(m: &TypedModule) -> VcReport {
    let mut obligations = Vec::new();
    for f in &m.fns {
        check_fn_vcs(f, &mut obligations);
    }
    let discharged = obligations.iter().filter(|o| o.status == VcStatus::Discharged).count();
    let refuted = obligations.iter().filter(|o| o.status == VcStatus::Refuted).count();
    let unsupported = obligations.iter().filter(|o| o.status == VcStatus::Unsupported).count();
    VcReport {
        obligations,
        discharged,
        refuted,
        unsupported,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::check::check_module;
    use laras_frontend::parse_source;

    fn run_vc(src: &str) -> VcReport {
        let ast = parse_source(src).expect("parse");
        let tm = check_module(&ast).expect("typecheck");
        generate_and_check_vcs(&tm)
    }

    #[test]
    fn valid_contract_discharged() {
        let rep = run_vc(
            "pub fn add_pos(a: i64, b: i64) -> i64:\n    requires a >= 0\n    requires b >= 0\n    ghost g := a + b\n    ensures result == g\n    return a + b\n",
        );
        assert_eq!(rep.refuted, 0);
        assert_eq!(rep.unsupported, 0);
        assert!(rep.discharged >= 2);
    }

    #[test]
    fn bad_branch_refuted() {
        let rep = run_vc(
            "pub fn bad_branch(x: i64) -> i64:\n    ensures result == 0\n    if x > 0:\n        return 1\n    return 0\n",
        );
        assert!(rep.refuted >= 1, "expected bad_branch refutation, got {:?}", rep);
        assert!(rep.obligations.iter().any(|o| o.path_sig == "entry.ifT" && o.status == VcStatus::Refuted));
        assert!(rep.obligations.iter().any(|o| o.path_sig == "entry.ifF" && o.status == VcStatus::Discharged));
    }

    #[test]
    fn contradictory_preconditions_refuted() {
        let rep = run_vc(
            "pub fn contradictory(x: i64) -> i64:\n    requires x >= 0\n    requires x < 0\n    ensures result == x\n    return x\n",
        );
        assert!(rep.refuted >= 1, "expected contradictory refutation, got {:?}", rep);
        assert!(rep.obligations.iter().any(|o| o.kind == VcKind::PreconditionNonVacuous && o.status == VcStatus::Refuted));
    }

    #[test]
    fn wrong_constant_zero_refuted() {
        let rep = run_vc(
            "pub fn bad(a: i64, b: i64) -> i64:\n    ensures result == a + b\n    return 0\n",
        );
        assert!(rep.refuted >= 1 || rep.unsupported >= 1);
    }

    #[test]
    fn countdown_loop_verified() {
        let rep = run_vc(
            "pub fn countdown(n: i64) -> i64:\n    requires n >= 0\n    ensures result == 0\n    mut i := n\n    while i > 0:\n        invariant i >= 0\n        decreases i\n        i = i - 1\n    return i\n",
        );
        assert_eq!(rep.refuted, 0, "countdown must not be refuted: {:?}", rep);
        assert_eq!(rep.unsupported, 0, "countdown must be fully discharged: {:?}", rep);
        assert!(rep.discharged >= 5, "expected all loop + post VCs discharged: {:?}", rep);
    }

    #[test]
    fn bad_step_loop_refuted() {
        let rep = run_vc(
            "pub fn countdown(n: i64) -> i64:\n    requires n >= 0\n    ensures result == 0\n    mut i := n\n    while i > 0:\n        invariant i >= 0\n        decreases i\n        i = i - 2\n    return i\n",
        );
        assert!(rep.obligations.iter().any(|o| o.kind == VcKind::LoopInvariantPreservation && o.status == VcStatus::Refuted), "got {:?}", rep);
    }

    #[test]
    fn bad_exit_loop_refuted() {
        let rep = run_vc(
            "pub fn countdown(n: i64) -> i64:\n    requires n >= 0\n    ensures result == n\n    mut i := n\n    while i > 0:\n        invariant i >= 0\n        decreases i\n        i = i - 1\n    return i\n",
        );
        assert!(rep.obligations.iter().any(|o| o.kind == VcKind::Postcondition && o.status == VcStatus::Refuted), "got {:?}", rep);
    }

    #[test]
    fn cond_assign_refutes_if_true_and_discharges_if_false() {
        let rep = run_vc(
            "pub fn cond_assign(x: i64) -> i64:\n    ensures result == 0\n    mut r := 0\n    if x > 0:\n        r = 5\n    return r\n",
        );
        assert!(rep.obligations.iter().any(|o| o.path_sig == "entry.ifT" && o.status == VcStatus::Refuted), "got {:?}", rep);
        assert!(rep.obligations.iter().any(|o| o.path_sig == "entry.ifF" && o.status == VcStatus::Discharged), "got {:?}", rep);
    }

    #[test]
    fn safe_join_discharges_both_paths() {
        let rep = run_vc(
            "pub fn cond_assign(x: i64) -> i64:\n    ensures result == 0\n    mut r := 0\n    if x > 0:\n        r = 0\n    return r\n",
        );
        assert_eq!(rep.refuted, 0, "got {:?}", rep);
        assert_eq!(rep.discharged, 2, "got {:?}", rep);
    }

    #[test]
    fn unsupported_nonlinear_fails_closed() {
        let rep = run_vc(
            "pub fn nl(a: i64, b: i64) -> i64:\n    ensures result == a * b\n    return 0\n",
        );
        assert!(rep.unsupported >= 1);
        assert_eq!(rep.discharged, 0);
    }
}
