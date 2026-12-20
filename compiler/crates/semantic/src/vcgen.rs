//! R06 Verification Condition Generator (VCGen) over typed HOVA IR (`no_std` + `alloc`).
//! Zero external dependencies (SES LSS-09), zero `unsafe`.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use hova_frontend::{AssignOp, BinOp, UnOp};

use crate::check::{BindingId, TypedExpr, TypedFn, TypedModule, TypedStmt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VcKind {
    PreconditionNonVacuous,
    Postcondition,
    LoopInvariantInit,
    LoopInvariantPreservation,
    TerminationNonNegative,
    TerminationDecreases,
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

/// Format a typed expression using readable binding names.
fn fmt_expr(e: &TypedExpr, names: &[(BindingId, String)], result_id: BindingId) -> String {
    match e {
        TypedExpr::IntLit(_, v) => v.to_string(),
        TypedExpr::BoolLit(b) => if *b { String::from("true") } else { String::from("false") },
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
        TypedExpr::UnOp(op, a, t) => TypedExpr::UnOp(*op, alloc::boxed::Box::new(subst_expr(a, env)), *t),
        TypedExpr::BinOp(op, a, b, t1, t2) => TypedExpr::BinOp(
            *op,
            alloc::boxed::Box::new(subst_expr(a, env)),
            alloc::boxed::Box::new(subst_expr(b, env)),
            *t1,
            *t2,
        ),
        TypedExpr::Cast(a, t) => TypedExpr::Cast(alloc::boxed::Box::new(subst_expr(a, env)), *t),
        TypedExpr::WrapCall(n, a, b, t) => TypedExpr::WrapCall(
            n.clone(),
            alloc::boxed::Box::new(subst_expr(a, env)),
            alloc::boxed::Box::new(subst_expr(b, env)),
            *t,
        ),
        TypedExpr::Call(n, args, t) => TypedExpr::Call(
            n.clone(),
            args.iter().map(|a| subst_expr(a, env)).collect(),
            *t,
        ),
        other => other.clone(),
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
        Self { c: 0, terms: vec![(id, 1)] }
    }

    fn add(&self, other: &Self, sign: i128) -> Self {
        let mut terms = self.terms.clone();
        for (id, k) in &other.terms {
            if let Some((_, slot)) = terms.iter_mut().find(|(tid, _)| tid == id) {
                *slot += sign * k;
            } else {
                terms.push((*id, sign * k));
            }
        }
        terms.retain(|(_, k)| *k != 0);
        terms.sort_by_key(|(id, _)| *id);
        Self {
            c: self.c + sign * other.c,
            terms,
        }
    }

    fn scale(&self, s: i128) -> Self {
        if s == 0 {
            return Self::from_const(0);
        }
        let terms = self
            .terms
            .iter()
            .map(|(id, k)| (*id, k * s))
            .collect();
        Self { c: self.c * s, terms }
    }
}

fn to_affine(e: &TypedExpr) -> Option<Affine> {
    match e {
        TypedExpr::IntLit(_, v) => Some(Affine::from_const(*v)),
        TypedExpr::Var(id, _) => Some(Affine::from_var(*id)),
        TypedExpr::UnOp(UnOp::Neg, a, _) => Some(to_affine(a)?.scale(-1)),
        TypedExpr::BinOp(BinOp::Add, a, b, _, _) => Some(to_affine(a)?.add(&to_affine(b)?, 1)),
        TypedExpr::BinOp(BinOp::Sub, a, b, _, _) => Some(to_affine(a)?.add(&to_affine(b)?, -1)),
        TypedExpr::BinOp(BinOp::Mul, a, b, _, _) => {
            let la = to_affine(a)?;
            let lb = to_affine(b)?;
            if la.terms.is_empty() {
                Some(lb.scale(la.c))
            } else if lb.terms.is_empty() {
                Some(la.scale(lb.c))
            } else {
                None // non-linear product
            }
        }
        TypedExpr::Cast(a, _) => to_affine(a),
        _ => None,
    }
}

/// Simple integer lower bound `var >= lb` collected from preconditions.
fn collect_lower_bounds(requires: &[TypedExpr]) -> Vec<(BindingId, i128)> {
    let mut bounds = Vec::new();
    for r in requires {
        match r {
            TypedExpr::BinOp(BinOp::Ge, a, b, _, _) => {
                if let (TypedExpr::Var(id, _), TypedExpr::IntLit(_, c)) = (a.as_ref(), b.as_ref()) {
                    bounds.push((*id, *c));
                }
            }
            TypedExpr::BinOp(BinOp::Gt, a, b, _, _) => {
                if let (TypedExpr::Var(id, _), TypedExpr::IntLit(_, c)) = (a.as_ref(), b.as_ref()) {
                    bounds.push((*id, *c + 1));
                }
            }
            _ => {}
        }
    }
    bounds
}

/// Check if an affine expression `diff >= 0` holds under lower bounds.
fn affine_nonneg_under(diff: &Affine, lbs: &[(BindingId, i128)]) -> Option<bool> {
    if diff.terms.is_empty() {
        return Some(diff.c >= 0);
    }
    let mut min_val = diff.c;
    let mut all_bounded = true;
    for (id, k) in &diff.terms {
        if *k > 0 {
            if let Some((_, lb)) = lbs.iter().rev().find(|(bid, _)| bid == id) {
                min_val = min_val.checked_add(k.checked_mul(*lb)?)?;
            } else {
                all_bounded = false;
            }
        } else {
            all_bounded = false;
        }
    }
    if all_bounded && min_val >= 0 {
        return Some(true);
    }
    None
}

/// Try to discharge or refute a boolean predicate using exact affine arithmetic.
fn check_pred(pred: &TypedExpr, lbs: &[(BindingId, i128)]) -> (VcStatus, String) {
    match pred {
        TypedExpr::BoolLit(true) => (VcStatus::Discharged, String::from("tautology true")),
        TypedExpr::BoolLit(false) => (VcStatus::Refuted, String::from("contradiction false")),
        TypedExpr::BinOp(BinOp::And, a, b, _, _) => {
            let (sa, ra) = check_pred(a, lbs);
            let (sb, rb) = check_pred(b, lbs);
            if sa == VcStatus::Refuted {
                (VcStatus::Refuted, ra)
            } else if sb == VcStatus::Refuted {
                (VcStatus::Refuted, rb)
            } else if sa == VcStatus::Discharged && sb == VcStatus::Discharged {
                (VcStatus::Discharged, String::from("conjunction discharged"))
            } else {
                (VcStatus::Unsupported, format!("unsolved conjunct: {} / {}", ra, rb))
            }
        }
        TypedExpr::BinOp(op @ (BinOp::Eq | BinOp::Ne | BinOp::Ge | BinOp::Gt | BinOp::Le | BinOp::Lt), a, b, _, _) => {
            let (Some(la), Some(lb)) = (to_affine(a), to_affine(b)) else {
                return (VcStatus::Unsupported, String::from("non-linear or unsupported expression"));
            };
            let diff = la.add(&lb, -1); // a - b
            match op {
                BinOp::Eq => {
                    if diff.terms.is_empty() {
                        if diff.c == 0 {
                            (VcStatus::Discharged, String::from("affine identity 0 == 0"))
                        } else {
                            (VcStatus::Refuted, format!("affine mismatch delta={}", diff.c))
                        }
                    } else {
                        (
                            VcStatus::Refuted,
                            format!("counterexample exists for non-zero affine residual (terms={})", diff.terms.len()),
                        )
                    }
                }
                BinOp::Ne => {
                    if diff.terms.is_empty() {
                        if diff.c != 0 {
                            (VcStatus::Discharged, format!("constant inequality delta={}", diff.c))
                        } else {
                            (VcStatus::Refuted, String::from("constant equality violates !="))
                        }
                    } else {
                        (VcStatus::Unsupported, String::from("symbolic != requires solver"))
                    }
                }
                BinOp::Ge => match affine_nonneg_under(&diff, lbs) {
                    Some(true) => (VcStatus::Discharged, String::from("affine >= 0 under preconditions")),
                    Some(false) => (VcStatus::Refuted, format!("constant violation {} < 0", diff.c)),
                    None => (VcStatus::Unsupported, String::from("unbounded affine >= obligation")),
                },
                BinOp::Gt => {
                    let strict = diff.add(&Affine::from_const(-1), 1);
                    match affine_nonneg_under(&strict, lbs) {
                        Some(true) => (VcStatus::Discharged, String::from("affine > 0 under preconditions")),
                        Some(false) => (VcStatus::Refuted, format!("constant violation {} <= 0", diff.c)),
                        None => (VcStatus::Unsupported, String::from("unbounded affine > obligation")),
                    }
                }
                BinOp::Le => {
                    let neg = lb.add(&la, -1);
                    match affine_nonneg_under(&neg, lbs) {
                        Some(true) => (VcStatus::Discharged, String::from("affine <= 0 under preconditions")),
                        Some(false) => (VcStatus::Refuted, format!("constant violation {} > 0", diff.c)),
                        None => (VcStatus::Unsupported, String::from("unbounded affine <= obligation")),
                    }
                }
                BinOp::Lt => {
                    let neg = lb.add(&la, -1).add(&Affine::from_const(-1), 1);
                    match affine_nonneg_under(&neg, lbs) {
                        Some(true) => (VcStatus::Discharged, String::from("affine < 0 under preconditions")),
                        Some(false) => (VcStatus::Refuted, format!("constant violation {} >= 0", diff.c)),
                        None => (VcStatus::Unsupported, String::from("unbounded affine < obligation")),
                    }
                }
                _ => (VcStatus::Unsupported, String::from("unsupported comparison")),
            }
        }
        _ => (VcStatus::Unsupported, String::from("predicate outside affine fragment")),
    }
}

fn check_fn_vcs(f: &TypedFn, out: &mut Vec<VcObligation>) {
    let mut requires = Vec::new();
    let mut ensures = Vec::new();
    let mut env: Vec<(BindingId, TypedExpr)> = Vec::new();
    let mut returns: Vec<TypedExpr> = Vec::new();
    let mut names = f.param_names.clone();

    let mut idx = 0usize;
    let mut next_id = || {
        idx += 1;
        format!("{}_vc_{}", f.name, idx)
    };

    for s in &f.body {
        match s {
            TypedStmt::Requires(e) => {
                requires.push(e.clone());
                let formula = fmt_expr(e, &names, f.result_id);
                let (status, reason) = match e {
                    TypedExpr::BoolLit(false) => (VcStatus::Refuted, String::from("vacuous false precondition")),
                    _ => (VcStatus::Discharged, String::from("non-vacuous precondition assumption")),
                };
                out.push(VcObligation {
                    id: next_id(),
                    fn_name: f.name.clone(),
                    kind: VcKind::PreconditionNonVacuous,
                    formula,
                    premise_origins: String::from("requires"),
                    status,
                    reason,
                });
            }
            TypedStmt::Ensures(e) => ensures.push(e.clone()),
            TypedStmt::GhostDecl { id, name, init, .. } => {
                names.push((*id, name.clone()));
                let sub = subst_expr(init, &env);
                env.push((*id, sub));
            }
            TypedStmt::Decl { id, init: Some(e), .. } => {
                let sub = subst_expr(e, &env);
                env.push((*id, sub));
            }
            TypedStmt::Assign { id, op, val, ty } => {
                let rhs = subst_expr(val, &env);
                let new_val = match op {
                    AssignOp::Assign => rhs,
                    AssignOp::AddAssign => TypedExpr::BinOp(
                        BinOp::Add,
                        alloc::boxed::Box::new(subst_expr(&TypedExpr::Var(*id, *ty), &env)),
                        alloc::boxed::Box::new(rhs),
                        *ty,
                        *ty,
                    ),
                    AssignOp::SubAssign => TypedExpr::BinOp(
                        BinOp::Sub,
                        alloc::boxed::Box::new(subst_expr(&TypedExpr::Var(*id, *ty), &env)),
                        alloc::boxed::Box::new(rhs),
                        *ty,
                        *ty,
                    ),
                    _ => rhs,
                };
                env.push((*id, new_val));
            }
            TypedStmt::Return(Some(e)) => {
                returns.push(subst_expr(e, &env));
            }
            TypedStmt::While { body, .. } => {
                let lbs = collect_lower_bounds(&requires);
                // Compute one-step symbolic update environment for loop body
                let mut step_env: Vec<(BindingId, TypedExpr)> = Vec::new();
                for bs in body {
                    if let TypedStmt::Assign { id, op, val, ty } = bs {
                        let base = TypedExpr::Var(*id, *ty);
                        let nv = match op {
                            AssignOp::Assign => subst_expr(val, &step_env),
                            AssignOp::AddAssign => TypedExpr::BinOp(
                                BinOp::Add,
                                alloc::boxed::Box::new(base),
                                alloc::boxed::Box::new(subst_expr(val, &step_env)),
                                *ty,
                                *ty,
                            ),
                            AssignOp::SubAssign => TypedExpr::BinOp(
                                BinOp::Sub,
                                alloc::boxed::Box::new(base),
                                alloc::boxed::Box::new(subst_expr(val, &step_env)),
                                *ty,
                                *ty,
                            ),
                            _ => subst_expr(val, &step_env),
                        };
                        step_env.push((*id, nv));
                    }
                }

                for bs in body {
                    match bs {
                        TypedStmt::Invariant(inv) => {
                            let formula = fmt_expr(inv, &names, f.result_id);
                            let init_pred = subst_expr(inv, &env);
                            let (init_st, init_rs) = check_pred(&init_pred, &lbs);
                            out.push(VcObligation {
                                id: next_id(),
                                fn_name: f.name.clone(),
                                kind: VcKind::LoopInvariantInit,
                                formula: formula.clone(),
                                premise_origins: String::from("entry_state+invariant"),
                                status: init_st,
                                reason: init_rs,
                            });

                            // Preservation check on back-edge: substitute updated variables
                            let after_pred = subst_expr(inv, &step_env);
                            let (pres_st, pres_rs) = match after_pred {
                                TypedExpr::BinOp(BinOp::Eq, a, b, _, _) => {
                                    match (to_affine(&a), to_affine(&b)) {
                                        (Some(la), Some(lb)) => {
                                            let d = la.add(&lb, -1);
                                            if d.terms.is_empty() && d.c == 0 {
                                                (VcStatus::Discharged, String::from("invariant preserved identically"))
                                            } else {
                                                (VcStatus::Refuted, format!("invariant broken on back-edge (delta={})", d.c))
                                            }
                                        }
                                        _ => (VcStatus::Unsupported, String::from("non-linear invariant")),
                                    }
                                }
                                TypedExpr::BinOp(BinOp::Ge, a, b, _, _) => {
                                    if let (Some(la_pre), Some(lb_pre)) = (
                                        match inv {
                                            TypedExpr::BinOp(BinOp::Ge, pa, pb, _, _) => {
                                                match (to_affine(pa), to_affine(pb)) {
                                                    (Some(x), Some(y)) => Some((x, y)),
                                                    _ => None,
                                                }
                                            }
                                            _ => None,
                                        },
                                        Some(()),
                                    ) {
                                        let _ = lb_pre;
                                        if let (Some(la_post), Some(lb_post)) = (to_affine(&a), to_affine(&b)) {
                                            let pre_diff = la_pre.0.add(&la_pre.1, -1);
                                            let post_diff = la_post.add(&lb_post, -1);
                                            let step_delta = post_diff.add(&pre_diff, -1);
                                            if step_delta.terms.is_empty() {
                                                if step_delta.c >= 0 {
                                                    (VcStatus::Discharged, format!("invariant monotonically preserved (delta={})", step_delta.c))
                                                } else {
                                                    (VcStatus::Refuted, format!("invariant decreases on back-edge (delta={})", step_delta.c))
                                                }
                                            } else {
                                                (VcStatus::Unsupported, String::from("symbolic back-edge delta"))
                                            }
                                        } else {
                                            (VcStatus::Unsupported, String::from("non-linear invariant back-edge"))
                                        }
                                    } else {
                                        (VcStatus::Unsupported, String::from("unsupported invariant shape"))
                                    }
                                }
                                _ => check_pred(&after_pred, &lbs),
                            };
                            out.push(VcObligation {
                                id: next_id(),
                                fn_name: f.name.clone(),
                                kind: VcKind::LoopInvariantPreservation,
                                formula,
                                premise_origins: String::from("loop_body+invariant"),
                                status: pres_st,
                                reason: pres_rs,
                            });
                        }
                        TypedStmt::Decreases(dec) => {
                            let formula = fmt_expr(dec, &names, f.result_id);
                            let init_m = subst_expr(dec, &env);
                            let nonneg_pred = TypedExpr::BinOp(
                                BinOp::Ge,
                                alloc::boxed::Box::new(init_m),
                                alloc::boxed::Box::new(TypedExpr::IntLit(dec.ty(), 0)),
                                dec.ty(),
                                hova_frontend::ScalarType::Bool,
                            );
                            let (nn_st, nn_rs) = check_pred(&nonneg_pred, &lbs);
                            out.push(VcObligation {
                                id: next_id(),
                                fn_name: f.name.clone(),
                                kind: VcKind::TerminationNonNegative,
                                formula: format!("{} >= 0", formula),
                                premise_origins: String::from("entry_state+decreases"),
                                status: nn_st,
                                reason: nn_rs,
                            });

                            let after_m = subst_expr(dec, &step_env);
                            let (dec_st, dec_rs) = match (to_affine(dec), to_affine(&after_m)) {
                                (Some(before), Some(after)) => {
                                    let delta = after.add(&before, -1);
                                    if delta.terms.is_empty() {
                                        if delta.c < 0 {
                                            (VcStatus::Discharged, format!("measure strictly decreases by {}", -delta.c))
                                        } else {
                                            (VcStatus::Refuted, format!("measure does not decrease (delta={})", delta.c))
                                        }
                                    } else {
                                        (VcStatus::Unsupported, String::from("non-constant termination delta"))
                                    }
                                }
                                _ => (VcStatus::Unsupported, String::from("non-linear termination measure")),
                            };
                            out.push(VcObligation {
                                id: next_id(),
                                fn_name: f.name.clone(),
                                kind: VcKind::TerminationDecreases,
                                formula: format!("{}' < {}", formula, formula),
                                premise_origins: String::from("loop_body+decreases"),
                                status: dec_st,
                                reason: dec_rs,
                            });
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    let lbs = collect_lower_bounds(&requires);
    for post in &ensures {
        let formula = fmt_expr(post, &names, f.result_id);
        if returns.is_empty() {
            out.push(VcObligation {
                id: next_id(),
                fn_name: f.name.clone(),
                kind: VcKind::Postcondition,
                formula,
                premise_origins: String::from("ensures"),
                status: VcStatus::Unsupported,
                reason: String::from("no return expression to bind result"),
            });
            continue;
        }
        for ret in &returns {
            let mut sub_env = env.clone();
            sub_env.push((f.result_id, ret.clone()));
            let instantiated = subst_expr(post, &sub_env);
            let (status, reason) = check_pred(&instantiated, &lbs);
            out.push(VcObligation {
                id: next_id(),
                fn_name: f.name.clone(),
                kind: VcKind::Postcondition,
                formula: formula.clone(),
                premise_origins: String::from("requires+body+return+ensures"),
                status,
                reason,
            });
        }
    }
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
    use hova_frontend::parse_source;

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
        assert!(rep.discharged >= 3);
    }

    #[test]
    fn wrong_constant_zero_refuted() {
        let rep = run_vc(
            "pub fn bad(a: i64, b: i64) -> i64:\n    ensures result == a + b\n    return 0\n",
        );
        assert!(rep.refuted >= 1);
    }

    #[test]
    fn loop_invariant_broken_on_backedge_refuted() {
        let rep = run_vc(
            "pub fn bad_loop(n: i64) -> i64:\n    requires n >= 0\n    mut i := n\n    while i > 0:\n        invariant i >= 0\n        decreases i\n        i = i - 1\n    return i\n",
        );
        assert!(rep.refuted >= 1);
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
