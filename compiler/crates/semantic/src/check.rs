use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use laras_frontend::{AssignOp, BinOp, Expr, FnDecl, Item, Module, ScalarType, Stmt, UnOp};

use crate::types::{can_widen, common_type, in_range, is_int_type, StructLayout};

pub type BindingId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SemErrorKind {
    Shadow,
    UninitRead,
    ImmutAssign,
    TypeMismatch,
    LitRange,
    BadControl,
    BadJump,
    PubRet,
    VoidValue,
    Duplicate,
    MissingReturn,
    UnresolvedReturn,
    Bounds,
    Length,
    SizeOverflow,
    Field,
    DupField,
    Cycle,
    WriteDenied,
    AliasConflict,
    LifetimeEscape,
    NotPlace,
    UnsafeRequired,
    GhostEscape,
    VacuousPrecondition,
}

impl SemErrorKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Shadow => "SEM_SHADOW",
            Self::UninitRead => "SEM_UNINIT_READ",
            Self::ImmutAssign => "SEM_IMMUT_ASSIGN",
            Self::TypeMismatch => "SEM_TYPE_MISMATCH",
            Self::LitRange => "SEM_LIT_RANGE",
            Self::BadControl => "SEM_BAD_CONTROL",
            Self::BadJump => "SEM_BAD_JUMP",
            Self::PubRet => "SEM_PUB_RET",
            Self::VoidValue => "SEM_VOID_VALUE",
            Self::Duplicate => "SEM_DUPLICATE",
            Self::MissingReturn => "SEM_MISSING_RETURN",
            Self::UnresolvedReturn => "SEM_UNRESOLVED_RETURN",
            Self::Bounds => "SEM_BOUNDS",
            Self::Length => "SEM_LENGTH",
            Self::SizeOverflow => "SEM_SIZE",
            Self::Field => "SEM_FIELD",
            Self::DupField => "SEM_DUP",
            Self::Cycle => "SEM_CYCLE",
            Self::WriteDenied => "SEM_WRITE",
            Self::AliasConflict => "SEM_ALIAS",
            Self::LifetimeEscape => "SEM_LIFETIME",
            Self::NotPlace => "SEM_PLACE",
            Self::UnsafeRequired => "SEM_UNSAFE",
            Self::GhostEscape => "E3101",
            Self::VacuousPrecondition => "E3102",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemError {
    pub kind: SemErrorKind,
    pub msg: String,
    /// Binding the failure is attributable to, when the analysis knows one.
    pub binding: Option<BindingId>,
}

impl SemError {
    pub(crate) fn new(kind: SemErrorKind, msg: impl Into<String>) -> Self {
        Self {
            kind,
            msg: msg.into(),
            binding: None,
        }
    }

    pub(crate) fn with_binding(mut self, binding: BindingId) -> Self {
        self.binding = Some(binding);
        self
    }
}

impl fmt::Display for SemError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "REJECT {}: {}", self.kind.as_str(), self.msg)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypedExpr {
    IntLit(ScalarType, i128),
    BoolLit(bool),
    Var(BindingId, ScalarType),
    UnOp(UnOp, Box<TypedExpr>, ScalarType),
    BinOp(BinOp, Box<TypedExpr>, Box<TypedExpr>, ScalarType, ScalarType),
    Cast(Box<TypedExpr>, ScalarType),
    WrapCall(String, Box<TypedExpr>, Box<TypedExpr>, ScalarType),
    Call(String, Vec<TypedExpr>, ScalarType),
}

impl TypedExpr {
    pub fn ty(&self) -> ScalarType {
        match self {
            Self::IntLit(t, _) => *t,
            Self::BoolLit(_) => ScalarType::Bool,
            Self::Var(_, t) => *t,
            Self::UnOp(_, _, t) => *t,
            Self::BinOp(_, _, _, _, rt) => *rt,
            Self::Cast(_, t) => *t,
            Self::WrapCall(_, _, _, t) => *t,
            Self::Call(_, _, t) => *t,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypedStmt {
    Decl {
        id: BindingId,
        is_mut: bool,
        ty: ScalarType,
        init: Option<TypedExpr>,
    },
    Assign {
        id: BindingId,
        op: AssignOp,
        val: TypedExpr,
        ty: ScalarType,
    },
    If {
        branches: Vec<(TypedExpr, Vec<TypedStmt>)>,
        else_body: Option<Vec<TypedStmt>>,
    },
    While {
        cond: TypedExpr,
        body: Vec<TypedStmt>,
    },
    Break,
    Continue,
    Return(Option<TypedExpr>),
    Label(String),
    Jump(String),
    CallStmt {
        callee: String,
        args: Vec<TypedExpr>,
    },
    Requires(TypedExpr),
    Ensures(TypedExpr),
    Invariant(TypedExpr),
    Decreases(TypedExpr),
    GhostDecl {
        id: BindingId,
        name: String,
        ty: ScalarType,
        init: TypedExpr,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedFn {
    pub is_pub: bool,
    pub name: String,
    pub params: Vec<(BindingId, ScalarType)>,
    pub param_names: Vec<(BindingId, String)>,
    pub result_id: BindingId,
    pub ret_ty: ScalarType,
    pub body: Vec<TypedStmt>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedConst {
    pub name: String,
    pub ty: ScalarType,
    pub val: TypedExpr,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypedModule {
    pub consts: Vec<TypedConst>,
    pub fns: Vec<TypedFn>,
    pub structs: Vec<StructLayout>,
    pub v3_fns: Vec<crate::v3::V3Fn>,
}

#[derive(Clone, Debug)]
struct FnSig {
    name: String,
    params: Vec<ScalarType>,
    ret_ty: Option<ScalarType>,
}

#[derive(Clone, Debug)]
struct BindingInfo {
    name: String,
    id: BindingId,
    is_mut: bool,
    is_ghost: bool,
    ty: ScalarType,
}

type InitSet = Vec<BindingId>;

fn init_contains(s: &[BindingId], id: BindingId) -> bool {
    s.contains(&id)
}

fn init_add(s: &mut InitSet, id: BindingId) {
    if !s.contains(&id) {
        s.push(id);
    }
}

fn init_intersect(a: &[BindingId], b: &[BindingId]) -> InitSet {
    a.iter().copied().filter(|id| b.contains(id)).collect()
}

struct CheckState<'a> {
    next_id: BindingId,
    scopes: Vec<Vec<BindingInfo>>,
    init: InitSet,
    reachable: bool,
    in_loop: bool,
    ret_ty: Option<ScalarType>,
    inferred_ret: Option<ScalarType>,
    labels_in: Vec<(String, InitSet)>,
    seen_labels: Vec<String>,
    in_spec_context: bool,
    result_id: BindingId,
    fn_sigs: &'a [FnSig],
    consts: &'a [TypedConst],
}

impl<'a> CheckState<'a> {
    fn lookup_binding(&self, name: &str) -> Option<BindingInfo> {
        for sc in self.scopes.iter().rev() {
            if let Some(b) = sc.iter().find(|b| b.name == name) {
                return Some(b.clone());
            }
        }
        None
    }

    fn lookup_const(&self, name: &str) -> Option<&TypedConst> {
        self.consts.iter().find(|c| c.name == name)
    }

    fn lookup_sig(&self, name: &str) -> Option<&FnSig> {
        self.fn_sigs.iter().find(|s| s.name == name)
    }

    fn record_jump_init(&mut self, target: &str) {
        if let Some((_, existing)) = self.labels_in.iter_mut().find(|(n, _)| n == target) {
            *existing = init_intersect(existing, &self.init);
        } else {
            self.labels_in.push((String::from(target), self.init.clone()));
        }
    }

    fn merge_label_init(&mut self, name: &str) {
        if let Some((_, incoming)) = self.labels_in.iter().find(|(n, _)| n == name) {
            if self.reachable {
                self.init = init_intersect(&self.init, incoming);
            } else {
                self.init = incoming.clone();
                self.reachable = true;
            }
        }
    }
}

fn collect_labels(stmts: &[Stmt], out: &mut Vec<String>) {
    for s in stmts {
        match s {
            Stmt::Label(n) => out.push(n.clone()),
            Stmt::If {
                branches,
                else_body,
            } => {
                for (_, b) in branches {
                    collect_labels(b, out);
                }
                if let Some(eb) = else_body {
                    collect_labels(eb, out);
                }
            }
            Stmt::While { body, .. } => collect_labels(body, out),
            _ => {}
        }
    }
}

fn is_cmp_op(op: BinOp) -> bool {
    matches!(
        op,
        BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
    )
}

fn is_bool_op(op: BinOp) -> bool {
    matches!(op, BinOp::And | BinOp::Or)
}

fn is_shift_op(op: BinOp) -> bool {
    matches!(op, BinOp::Shl | BinOp::Shr)
}

fn check_expr(
    st: &CheckState<'_>,
    expected: Option<ScalarType>,
    expr: &Expr,
) -> Result<TypedExpr, SemError> {
    match expr {
        Expr::IntLit(n) => {
            let target = match expected {
                Some(t) if is_int_type(t) => t,
                _ => ScalarType::I64,
            };
            let v = *n as i128;
            if in_range(target, v) {
                Ok(TypedExpr::IntLit(target, v))
            } else {
                Err(SemError::new(
                    SemErrorKind::LitRange,
                    format!("literal {} out of range for {}", n, target.as_str()),
                ))
            }
        }
        Expr::BoolLit(b) => Ok(TypedExpr::BoolLit(*b)),
        Expr::Var(name) => {
            if let Some(bi) = st.lookup_binding(name) {
                if bi.is_ghost && !st.in_spec_context {
                    return Err(SemError::new(
                        SemErrorKind::GhostEscape,
                        format!("executable code cannot depend on ghost variable '{}'", name),
                    ));
                }
                if st.reachable && !init_contains(&st.init, bi.id) {
                    return Err(SemError::new(
                        SemErrorKind::UninitRead,
                        format!("read of potentially uninitialized binding '{}'", name),
                    ));
                }
                Ok(TypedExpr::Var(bi.id, bi.ty))
            } else if name == "result" && st.in_spec_context {
                if let Some(rt) = st.ret_ty {
                    Ok(TypedExpr::Var(st.result_id, rt))
                } else {
                    Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        "'result' used in function without explicit return type",
                    ))
                }
            } else if let Some(c) = st.lookup_const(name) {
                Ok(c.val.clone())
            } else {
                Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("unknown binding '{}'", name),
                ))
            }
        }
        Expr::UnOp(UnOp::Neg, arg) => {
            if let Expr::IntLit(n) = arg.as_ref() {
                let target = match expected {
                    Some(t) if is_int_type(t) => t,
                    _ => ScalarType::I64,
                };
                let v = -(*n as i128);
                return if in_range(target, v) {
                    Ok(TypedExpr::IntLit(target, v))
                } else {
                    Err(SemError::new(
                        SemErrorKind::LitRange,
                        format!("literal -{} out of range for {}", n, target.as_str()),
                    ))
                };
            }
            let te = check_expr(st, expected, arg)?;
            if is_int_type(te.ty()) {
                let ty = te.ty();
                Ok(TypedExpr::UnOp(UnOp::Neg, Box::new(te), ty))
            } else {
                Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    "unary '-' requires integer operand",
                ))
            }
        }
        Expr::UnOp(UnOp::BitNot, arg) => {
            let te = check_expr(st, expected, arg)?;
            if is_int_type(te.ty()) {
                let ty = te.ty();
                Ok(TypedExpr::UnOp(UnOp::BitNot, Box::new(te), ty))
            } else {
                Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    "unary '~' requires integer operand",
                ))
            }
        }
        Expr::UnOp(UnOp::LogNot, arg) => {
            let te = check_expr(st, Some(ScalarType::Bool), arg)?;
            if te.ty() == ScalarType::Bool {
                Ok(TypedExpr::UnOp(UnOp::LogNot, Box::new(te), ScalarType::Bool))
            } else {
                Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    "unary 'not' requires bool operand",
                ))
            }
        }
        Expr::BinOp(op, lhs, rhs) => {
            if is_bool_op(*op) {
                let tl = check_expr(st, Some(ScalarType::Bool), lhs)?;
                let tr = check_expr(st, Some(ScalarType::Bool), rhs)?;
                if tl.ty() == ScalarType::Bool && tr.ty() == ScalarType::Bool {
                    return Ok(TypedExpr::BinOp(
                        *op,
                        Box::new(tl),
                        Box::new(tr),
                        ScalarType::Bool,
                        ScalarType::Bool,
                    ));
                }
                return Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("'{}' requires bool operands", op.as_str()),
                ));
            }
            if is_shift_op(*op) {
                let tl = check_expr(st, expected, lhs)?;
                if !is_int_type(tl.ty()) {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        "shift LHS must be integer",
                    ));
                }
                let tr = check_expr(st, Some(ScalarType::I64), rhs)?;
                if !is_int_type(tr.ty()) {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        "shift count must be integer",
                    ));
                }
                let ty = tl.ty();
                return Ok(TypedExpr::BinOp(*op, Box::new(tl), Box::new(tr), ty, ty));
            }
            let (tl, tr) = match (lhs.as_ref(), rhs.as_ref()) {
                (Expr::IntLit(_), Expr::IntLit(_)) => {
                    (check_expr(st, expected, lhs)?, check_expr(st, expected, rhs)?)
                }
                (Expr::IntLit(_), _) => {
                    let tr = check_expr(st, expected, rhs)?;
                    let tl = check_expr(st, Some(tr.ty()), lhs)?;
                    (tl, tr)
                }
                (_, Expr::IntLit(_)) => {
                    let tl = check_expr(st, expected, lhs)?;
                    let tr = check_expr(st, Some(tl.ty()), rhs)?;
                    (tl, tr)
                }
                _ => (check_expr(st, expected, lhs)?, check_expr(st, expected, rhs)?),
            };
            let ct = common_type(tl.ty(), tr.ty()).ok_or_else(|| {
                SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!(
                        "no common lossless type for {} and {}",
                        tl.ty().as_str(),
                        tr.ty().as_str()
                    ),
                )
            })?;
            let res_ty = if is_cmp_op(*op) { ScalarType::Bool } else { ct };
            Ok(TypedExpr::BinOp(*op, Box::new(tl), Box::new(tr), ct, res_ty))
        }
        Expr::Cast(arg, dst) => {
            let te = check_expr(st, None, arg)?;
            if (is_int_type(*dst) && is_int_type(te.ty()))
                || (*dst == ScalarType::Bool && te.ty() == ScalarType::Bool)
            {
                if is_int_type(*dst) && is_int_type(te.ty()) {
                    if let Some(v) = eval_const_int(&te) {
                        if !in_range(*dst, v) {
                            return Err(SemError::new(
                                SemErrorKind::LitRange,
                                format!("constant cast value {} out of range for {}", v, dst.as_str()),
                            ));
                        }
                    }
                }
                Ok(TypedExpr::Cast(Box::new(te), *dst))
            } else {
                Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("cannot cast {} to {}", te.ty().as_str(), dst.as_str()),
                ))
            }
        }
        Expr::Call(segs, args) => {
            if segs.len() == 2 && segs[0] == "wrapping" && args.len() == 2 {
                let op_name = segs[1].as_str();
                if matches!(op_name, "add" | "sub" | "mul") {
                    let ta = check_expr(st, expected, &args[0])?;
                    let tb = check_expr(st, Some(ta.ty()), &args[1])?;
                    let ct = common_type(ta.ty(), tb.ty()).ok_or_else(|| {
                        SemError::new(
                            SemErrorKind::TypeMismatch,
                            format!("wrapping.{}: incompatible types", op_name),
                        )
                    })?;
                    return Ok(TypedExpr::WrapCall(
                        String::from(op_name),
                        Box::new(ta),
                        Box::new(tb),
                        ct,
                    ));
                }
            }
            if segs.len() == 1 {
                let name = &segs[0];
                let sig = st.lookup_sig(name).ok_or_else(|| {
                    SemError::new(
                        SemErrorKind::TypeMismatch,
                        format!("unknown function '{}'", name),
                    )
                })?;
                if sig.params.len() != args.len() {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        format!("arity mismatch calling '{}'", name),
                    ));
                }
                let mut targs = Vec::with_capacity(args.len());
                for (pty, arg) in sig.params.iter().zip(args.iter()) {
                    let ta = check_expr(st, Some(*pty), arg)?;
                    if !can_widen(ta.ty(), *pty) {
                        return Err(SemError::new(
                            SemErrorKind::TypeMismatch,
                            format!(
                                "argument type {} cannot widen to {}",
                                ta.ty().as_str(),
                                pty.as_str()
                            ),
                        ));
                    }
                    targs.push(ta);
                }
                let rt = sig.ret_ty.ok_or_else(|| {
                    SemError::new(
                        SemErrorKind::UnresolvedReturn,
                        format!("unresolved return type for '{}'", name),
                    )
                })?;
                return Ok(TypedExpr::Call(name.clone(), targs, rt));
            }
            Err(SemError::new(
                SemErrorKind::TypeMismatch,
                format!("unsupported callee '{}'", segs.join(".")),
            ))
        }
        _ => Err(SemError::new(
            SemErrorKind::TypeMismatch,
            "v0.3 expression reached scalar checker",
        )),
    }
}

fn check_block(st: &mut CheckState<'_>, stmts: &[Stmt]) -> Result<Vec<TypedStmt>, SemError> {
    st.scopes.push(Vec::new());
    let res = check_stmts(st, stmts);
    st.scopes.pop();
    res
}

fn check_stmts(st: &mut CheckState<'_>, stmts: &[Stmt]) -> Result<Vec<TypedStmt>, SemError> {
    let mut out = Vec::with_capacity(stmts.len());
    for s in stmts {
        out.push(check_stmt(st, s)?);
    }
    Ok(out)
}

fn check_stmt(st: &mut CheckState<'_>, stmt: &Stmt) -> Result<TypedStmt, SemError> {
    match stmt {
        Stmt::Decl {
            is_mut,
            name,
            ty,
            init,
        } => {
            if st.lookup_binding(name).is_some() {
                return Err(SemError::new(
                    SemErrorKind::Shadow,
                    format!("binding '{}' shadows active parent binding", name),
                ));
            }
            if ty.as_ref().and_then(|t| t.as_scalar()) == Some(ScalarType::Void) {
                return Err(SemError::new(
                    SemErrorKind::VoidValue,
                    format!("binding '{}' cannot have type void", name),
                ));
            }
            let sc_ty = ty.as_ref().and_then(|t| t.as_scalar());
            let id = st.next_id;
            match init {
                None => {
                    let fty = sc_ty.ok_or_else(|| {
                        SemError::new(
                            SemErrorKind::TypeMismatch,
                            format!("uninitialized binding '{}' requires type", name),
                        )
                    })?;
                    st.next_id += 1;
                    st.scopes.last_mut().expect("scope").push(BindingInfo {
                        name: name.clone(),
                        id,
                        is_mut: *is_mut,
                        is_ghost: false,
                        ty: fty,
                    });
                    Ok(TypedStmt::Decl {
                        id,
                        is_mut: *is_mut,
                        ty: fty,
                        init: None,
                    })
                }
                Some(e) => {
                    let te = check_expr(st, sc_ty, e)?;
                    if te.ty() == ScalarType::Void {
                        return Err(SemError::new(
                            SemErrorKind::VoidValue,
                            format!("binding '{}' cannot be initialized with void", name),
                        ));
                    }
                    let fty = match sc_ty {
                        Some(t) if can_widen(te.ty(), t) => t,
                        Some(_) => {
                            return Err(SemError::new(
                                SemErrorKind::TypeMismatch,
                                format!("cannot assign {} to {}", te.ty().as_str(), name),
                            ));
                        }
                        None => te.ty(),
                    };
                    st.next_id += 1;
                    st.scopes.last_mut().expect("scope").push(BindingInfo {
                        name: name.clone(),
                        id,
                        is_mut: *is_mut,
                        is_ghost: false,
                        ty: fty,
                    });
                    init_add(&mut st.init, id);
                    Ok(TypedStmt::Decl {
                        id,
                        is_mut: *is_mut,
                        ty: fty,
                        init: Some(te),
                    })
                }
            }
        }
        Stmt::Assign { name, op, val } => {
            let bi = st.lookup_binding(name).ok_or_else(|| {
                SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("unknown binding '{}'", name),
                )
            })?;
            let already_init = init_contains(&st.init, bi.id);
            if *op == AssignOp::Assign {
                if !bi.is_mut && already_init {
                    return Err(SemError::new(
                        SemErrorKind::ImmutAssign,
                        format!("cannot reassign immutable binding '{}'", name),
                    ));
                }
                let tv = check_expr(st, Some(bi.ty), val)?;
                if !can_widen(tv.ty(), bi.ty) {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        format!(
                            "cannot assign {} to '{}' of type {}",
                            tv.ty().as_str(),
                            name,
                            bi.ty.as_str()
                        ),
                    ));
                }
                init_add(&mut st.init, bi.id);
                Ok(TypedStmt::Assign {
                    id: bi.id,
                    op: *op,
                    val: tv,
                    ty: bi.ty,
                })
            } else {
                if !bi.is_mut {
                    return Err(SemError::new(
                        SemErrorKind::ImmutAssign,
                        format!("compound assign on immutable binding '{}'", name),
                    ));
                }
                if st.reachable && !already_init {
                    return Err(SemError::new(
                        SemErrorKind::UninitRead,
                        format!("compound assign reads uninitialized '{}'", name),
                    ));
                }
                let tv = check_expr(st, Some(bi.ty), val)?;
                if !is_int_type(bi.ty) || !is_int_type(tv.ty()) || !can_widen(tv.ty(), bi.ty) {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        format!("invalid compound assignment to '{}'", name),
                    ));
                }
                Ok(TypedStmt::Assign {
                    id: bi.id,
                    op: *op,
                    val: tv,
                    ty: bi.ty,
                })
            }
        }
        Stmt::If {
            branches,
            else_body,
        } => {
            let base_init = st.init.clone();
            let mut tbranches = Vec::with_capacity(branches.len());
            let mut merged_init: Option<InitSet> = None;
            let mut any_reach = false;
            for (c, b) in branches {
                st.init = base_init.clone();
                st.reachable = true;
                let tc = check_expr(st, Some(ScalarType::Bool), c)?;
                if tc.ty() != ScalarType::Bool {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        "if condition must be bool",
                    ));
                }
                let tb = check_block(st, b)?;
                if st.reachable {
                    any_reach = true;
                    merged_init = Some(match merged_init {
                        None => st.init.clone(),
                        Some(prev) => init_intersect(&prev, &st.init),
                    });
                }
                tbranches.push((tc, tb));
            }
            let teb = match else_body {
                None => {
                    any_reach = true;
                    merged_init = Some(match merged_init {
                        None => base_init.clone(),
                        Some(prev) => init_intersect(&prev, &base_init),
                    });
                    None
                }
                Some(eb) => {
                    st.init = base_init.clone();
                    st.reachable = true;
                    let tb = check_block(st, eb)?;
                    if st.reachable {
                        any_reach = true;
                        merged_init = Some(match merged_init {
                            None => st.init.clone(),
                            Some(prev) => init_intersect(&prev, &st.init),
                        });
                    }
                    Some(tb)
                }
            };
            st.init = merged_init.unwrap_or(base_init);
            st.reachable = any_reach;
            Ok(TypedStmt::If {
                branches: tbranches,
                else_body: teb,
            })
        }
        Stmt::While { cond, body } => {
            let tc = check_expr(st, Some(ScalarType::Bool), cond)?;
            if tc.ty() != ScalarType::Bool {
                return Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    "while condition must be bool",
                ));
            }
            let pre_init = st.init.clone();
            let prev_loop = st.in_loop;
            let prev_reach = st.reachable;
            st.in_loop = true;
            let tb = check_block(st, body)?;
            st.in_loop = prev_loop;
            st.init = pre_init;
            st.reachable = prev_reach;
            Ok(TypedStmt::While { cond: tc, body: tb })
        }
        Stmt::Break => {
            if !st.in_loop {
                return Err(SemError::new(
                    SemErrorKind::BadControl,
                    "'break' outside of loop",
                ));
            }
            st.reachable = false;
            Ok(TypedStmt::Break)
        }
        Stmt::Continue => {
            if !st.in_loop {
                return Err(SemError::new(
                    SemErrorKind::BadControl,
                    "'continue' outside of loop",
                ));
            }
            st.reachable = false;
            Ok(TypedStmt::Continue)
        }
        Stmt::Return(None) => match st.ret_ty {
            Some(ScalarType::Void) | None => {
                st.reachable = false;
                st.inferred_ret = Some(ScalarType::Void);
                Ok(TypedStmt::Return(None))
            }
            Some(t) => Err(SemError::new(
                SemErrorKind::TypeMismatch,
                format!("missing return value for type {}", t.as_str()),
            )),
        },
        Stmt::Return(Some(e)) => {
            let te = check_expr(st, st.ret_ty, e)?;
            match st.ret_ty {
                Some(rt) => {
                    if !can_widen(te.ty(), rt) {
                        return Err(SemError::new(
                            SemErrorKind::TypeMismatch,
                            format!(
                                "return type {} cannot widen to {}",
                                te.ty().as_str(),
                                rt.as_str()
                            ),
                        ));
                    }
                    st.reachable = false;
                    Ok(TypedStmt::Return(Some(te)))
                }
                None => {
                    let new_inf = match st.inferred_ret {
                        None => Some(te.ty()),
                        Some(prev) => common_type(prev, te.ty()),
                    };
                    let rt = new_inf.ok_or_else(|| {
                        SemError::new(
                            SemErrorKind::TypeMismatch,
                            "inconsistent inferred return types",
                        )
                    })?;
                    st.inferred_ret = Some(rt);
                    st.reachable = false;
                    Ok(TypedStmt::Return(Some(te)))
                }
            }
        }
        Stmt::Label(name) => {
            st.merge_label_init(name);
            Ok(TypedStmt::Label(name.clone()))
        }
        Stmt::Jump(target) => {
            if !st.seen_labels.contains(target) {
                return Err(SemError::new(
                    SemErrorKind::BadJump,
                    format!("unknown jump target '{}'", target),
                ));
            }
            if st.reachable {
                st.record_jump_init(target);
            }
            st.reachable = false;
            Ok(TypedStmt::Jump(target.clone()))
        }
        Stmt::Call { callee, args } => {
            let te = check_expr(st, None, &Expr::Call(callee.clone(), args.clone()))?;
            match te {
                TypedExpr::WrapCall(n, a, b, _) => Ok(TypedStmt::CallStmt {
                    callee: format!("wrapping.{}", n),
                    args: vec![*a, *b],
                }),
                TypedExpr::Call(name, targs, _) => Ok(TypedStmt::CallStmt {
                    callee: name,
                    args: targs,
                }),
                _ => Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    "invalid call statement",
                )),
            }
        }
        Stmt::Requires(e) => {
            let prev = st.in_spec_context;
            st.in_spec_context = true;
            let res = check_expr(st, Some(ScalarType::Bool), e);
            st.in_spec_context = prev;
            let te = res?;
            if te.ty() != ScalarType::Bool {
                return Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("requires predicate must be bool, got {}", te.ty().as_str()),
                ));
            }
            if is_const_false(&te) {
                return Err(SemError::new(
                    SemErrorKind::VacuousPrecondition,
                    "vacuous false precondition is rejected",
                ));
            }
            Ok(TypedStmt::Requires(te))
        }
        Stmt::Ensures(e) => {
            let prev = st.in_spec_context;
            st.in_spec_context = true;
            let res = check_expr(st, Some(ScalarType::Bool), e);
            st.in_spec_context = prev;
            let te = res?;
            if te.ty() != ScalarType::Bool {
                return Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("ensures predicate must be bool, got {}", te.ty().as_str()),
                ));
            }
            Ok(TypedStmt::Ensures(te))
        }
        Stmt::Invariant(e) => {
            let prev = st.in_spec_context;
            st.in_spec_context = true;
            let res = check_expr(st, Some(ScalarType::Bool), e);
            st.in_spec_context = prev;
            let te = res?;
            if te.ty() != ScalarType::Bool {
                return Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("invariant predicate must be bool, got {}", te.ty().as_str()),
                ));
            }
            Ok(TypedStmt::Invariant(te))
        }
        Stmt::Decreases(e) => {
            let prev = st.in_spec_context;
            st.in_spec_context = true;
            let res = check_expr(st, None, e);
            st.in_spec_context = prev;
            let te = res?;
            if !is_int_type(te.ty()) {
                return Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("decreases measure must be integer, got {}", te.ty().as_str()),
                ));
            }
            Ok(TypedStmt::Decreases(te))
        }
        Stmt::GhostDecl { name, ty, init } => {
            let sc_ty = ty.as_ref().and_then(|t| t.as_scalar());
            let prev = st.in_spec_context;
            st.in_spec_context = true;
            let res = check_expr(st, sc_ty, init);
            st.in_spec_context = prev;
            let te = res?;
            if te.ty() == ScalarType::Void {
                return Err(SemError::new(
                    SemErrorKind::VoidValue,
                    format!("ghost binding '{}' cannot have type void", name),
                ));
            }
            let fty = match sc_ty {
                Some(t) if can_widen(te.ty(), t) => t,
                Some(_) => {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        format!("cannot initialize ghost {} with {}", name, te.ty().as_str()),
                    ));
                }
                None => te.ty(),
            };
            let id = st.next_id;
            st.next_id += 1;
            st.scopes.last_mut().expect("scope").push(BindingInfo {
                name: name.clone(),
                id,
                is_mut: false,
                is_ghost: true,
                ty: fty,
            });
            init_add(&mut st.init, id);
            Ok(TypedStmt::GhostDecl {
                id,
                name: name.clone(),
                ty: fty,
                init: te,
            })
        }
        Stmt::AssignPlace { .. } | Stmt::Unsafe(_) | Stmt::Match { .. } => Err(SemError::new(
            SemErrorKind::TypeMismatch,
            "v0.3/v0.5 statement reached scalar checker",
        )),
    }
}

fn check_fn(
    sigs: &[FnSig],
    consts: &[TypedConst],
    f: &FnDecl,
) -> Result<TypedFn, SemError> {
    let f_ret_ty = f.ret_ty.as_ref().and_then(|t| t.as_scalar());
    if f.is_pub && f_ret_ty.is_none() {
        return Err(SemError::new(
            SemErrorKind::PubRet,
            format!("public function '{}' requires explicit return type", f.name),
        ));
    }
    let mut next_id = 0usize;
    let mut param_scope = Vec::new();
    let mut init = Vec::new();
    let mut tparams = Vec::new();
    let mut param_names = Vec::new();
    for p in &f.params {
        let p_ty = p.ty.as_scalar().expect("scalar param");
        if p_ty == ScalarType::Void {
            return Err(SemError::new(
                SemErrorKind::VoidValue,
                format!("parameter '{}' cannot have type void", p.name),
            ));
        }
        if param_scope.iter().any(|b: &BindingInfo| b.name == p.name) {
            return Err(SemError::new(
                SemErrorKind::Shadow,
                format!("duplicate parameter '{}'", p.name),
            ));
        }
        param_scope.push(BindingInfo {
            name: p.name.clone(),
            id: next_id,
            is_mut: false,
            is_ghost: false,
            ty: p_ty,
        });
        init.push(next_id);
        tparams.push((next_id, p_ty));
        param_names.push((next_id, p.name.clone()));
        next_id += 1;
    }
    let result_id = usize::MAX - 1;
    let mut seen_labels = Vec::new();
    collect_labels(&f.body, &mut seen_labels);
    let mut st = CheckState {
        next_id,
        scopes: vec![param_scope],
        init,
        reachable: true,
        in_loop: false,
        ret_ty: f_ret_ty,
        inferred_ret: f_ret_ty,
        labels_in: Vec::new(),
        seen_labels,
        in_spec_context: false,
        result_id,
        fn_sigs: sigs,
        consts,
    };
    let tbody = check_stmts(&mut st, &f.body)?;
    let ret_ty = f_ret_ty.or(st.inferred_ret).unwrap_or(ScalarType::Void);
    if ret_ty != ScalarType::Void && st.reachable {
        return Err(SemError::new(
            SemErrorKind::MissingReturn,
            format!(
                "function '{}' may reach end without returning {}",
                f.name,
                ret_ty.as_str()
            ),
        ));
    }
    Ok(TypedFn {
        is_pub: f.is_pub,
        name: f.name.clone(),
        params: tparams,
        param_names,
        result_id,
        ret_ty,
        body: tbody,
    })
}

/// Check whether a typed expression statically folds to boolean `false`.
pub fn is_const_false(expr: &TypedExpr) -> bool {
    match expr {
        TypedExpr::BoolLit(false) => true,
        TypedExpr::UnOp(UnOp::LogNot, a, _) => match a.as_ref() {
            TypedExpr::BoolLit(true) => true,
            _ => false,
        },
        TypedExpr::BinOp(op, a, b, _, _) => match (a.as_ref(), b.as_ref()) {
            (TypedExpr::IntLit(_, x), TypedExpr::IntLit(_, y)) => match op {
                BinOp::Eq => x != y,
                BinOp::Ne => x == y,
                BinOp::Lt => x >= y,
                BinOp::Le => x > y,
                BinOp::Gt => x <= y,
                BinOp::Ge => x < y,
                _ => false,
            },
            (TypedExpr::BoolLit(x), TypedExpr::BoolLit(y)) => match op {
                BinOp::And => !(*x && *y),
                BinOp::Or => !(*x || *y),
                BinOp::Eq => x != y,
                BinOp::Ne => x == y,
                _ => false,
            },
            _ => false,
        },
        _ => false,
    }
}

fn erase_stmts(stmts: &[TypedStmt]) -> Vec<TypedStmt> {
    let mut out = Vec::new();
    for s in stmts {
        match s {
            TypedStmt::Requires(_)
            | TypedStmt::Ensures(_)
            | TypedStmt::Invariant(_)
            | TypedStmt::Decreases(_)
            | TypedStmt::GhostDecl { .. } => continue,
            TypedStmt::If {
                branches,
                else_body,
            } => {
                let nb = branches
                    .iter()
                    .map(|(c, b)| (c.clone(), erase_stmts(b)))
                    .collect();
                let ne = else_body.as_ref().map(|b| erase_stmts(b));
                out.push(TypedStmt::If {
                    branches: nb,
                    else_body: ne,
                });
            }
            TypedStmt::While { cond, body } => {
                out.push(TypedStmt::While {
                    cond: cond.clone(),
                    body: erase_stmts(body),
                });
            }
            other => out.push(other.clone()),
        }
    }
    out
}

/// Erase all specification contracts (`requires`/`ensures`/`invariant`/`decreases`)
/// and `ghost` declarations from a typed module prior to lowering to executable SIR/MIR/ELF.
pub fn erase_contracts_and_ghost(m: &TypedModule) -> TypedModule {
    TypedModule {
        consts: m.consts.clone(),
        fns: m
            .fns
            .iter()
            .map(|f| TypedFn {
                is_pub: f.is_pub,
                name: f.name.clone(),
                params: f.params.clone(),
                param_names: f.param_names.clone(),
                result_id: f.result_id,
                ret_ty: f.ret_ty,
                body: erase_stmts(&f.body),
            })
            .collect(),
        structs: m.structs.clone(),
        v3_fns: m.v3_fns.clone(),
    }
}

fn eval_const_int(e: &TypedExpr) -> Option<i128> {
    match e {
        TypedExpr::IntLit(_, v) => Some(*v),
        TypedExpr::UnOp(UnOp::Neg, inner, _) => eval_const_int(inner)?.checked_neg(),
        TypedExpr::Cast(inner, dst) if is_int_type(*dst) => {
            let v = eval_const_int(inner)?;
            if in_range(*dst, v) {
                Some(v)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn check_module(m: &Module) -> Result<TypedModule, SemError> {
    if crate::v3::uses_v3_features(m) {
        return crate::v3::check_v3_module(m);
    }
    let mut consts: Vec<TypedConst> = Vec::new();
    let mut fn_decls: Vec<&FnDecl> = Vec::new();
    for item in &m.items {
        match item {
            Item::Const(c) => {
                if consts.iter().any(|existing| existing.name == c.name) {
                    return Err(SemError::new(
                        SemErrorKind::Duplicate,
                        format!("duplicate constant '{}'", c.name),
                    ));
                }
                let st0 = CheckState {
                    next_id: 0,
                    scopes: Vec::new(),
                    init: Vec::new(),
                    reachable: true,
                    in_loop: false,
                    ret_ty: None,
                    inferred_ret: None,
                    labels_in: Vec::new(),
                    seen_labels: Vec::new(),
                    in_spec_context: false,
                    result_id: usize::MAX - 1,
                    fn_sigs: &[],
                    consts: &consts,
                };
                let tv = check_expr(&st0, c.ty.as_ref().and_then(|t| t.as_scalar()), &c.val)?;
                if let Some(annot) = c.ty.as_ref().and_then(|t| t.as_scalar()) {
                    if !can_widen(tv.ty(), annot) {
                        return Err(SemError::new(
                            SemErrorKind::TypeMismatch,
                            format!(
                                "constant '{}' has type {}, expected {}",
                                c.name,
                                tv.ty().as_str(),
                                annot.as_str()
                            ),
                        ));
                    }
                }
                let fty = c
                    .ty
                    .as_ref()
                    .and_then(|t| t.as_scalar())
                    .unwrap_or_else(|| tv.ty());
                consts.push(TypedConst {
                    name: c.name.clone(),
                    ty: fty,
                    val: tv,
                });
            }
            Item::Struct(_) | Item::Import(_) | Item::Static(_) | Item::ExternFn(_) => {}
            Item::Fn(f) => {
                if fn_decls.iter().any(|existing| existing.name == f.name) {
                    return Err(SemError::new(
                        SemErrorKind::Duplicate,
                        format!("duplicate function '{}'", f.name),
                    ));
                }
                fn_decls.push(f);
            }
        }
    }
    for f in &fn_decls {
        if f.is_pub && f.ret_ty.is_none() {
            return Err(SemError::new(
                SemErrorKind::PubRet,
                format!("public function '{}' requires explicit return type", f.name),
            ));
        }
    }
    let mut sigs: Vec<FnSig> = fn_decls
        .iter()
        .map(|f| FnSig {
            name: f.name.clone(),
            params: f
                .params
                .iter()
                .map(|p| p.ty.as_scalar().expect("scalar param"))
                .collect(),
            ret_ty: f.ret_ty.as_ref().and_then(|t| t.as_scalar()),
        })
        .collect();
    let mut checked: Vec<Option<TypedFn>> = (0..fn_decls.len()).map(|_| None).collect();
    loop {
        let mut progress = false;
        let mut remaining = 0usize;
        let mut first_unresolved: Option<SemError> = None;
        for i in 0..fn_decls.len() {
            if checked[i].is_some() {
                continue;
            }
            remaining += 1;
            match check_fn(&sigs, &consts, fn_decls[i]) {
                Ok(tf) => {
                    sigs[i].ret_ty = Some(tf.ret_ty);
                    checked[i] = Some(tf);
                    progress = true;
                }
                Err(e) if e.kind == SemErrorKind::UnresolvedReturn => {
                    if first_unresolved.is_none() {
                        first_unresolved = Some(e);
                    }
                }
                Err(e) => return Err(e),
            }
        }
        if remaining == 0 {
            break;
        }
        if !progress {
            return Err(first_unresolved.unwrap_or_else(|| {
                SemError::new(SemErrorKind::UnresolvedReturn, "unresolved return type cycle")
            }));
        }
    }
    let tfns: Vec<TypedFn> = checked.into_iter().filter_map(|x| x).collect();
    Ok(TypedModule {
        consts,
        fns: tfns,
        structs: Vec::new(),
        v3_fns: Vec::new(),
    })
}
