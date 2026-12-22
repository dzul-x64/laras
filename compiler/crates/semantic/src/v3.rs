use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use laras_frontend::{
    AssignOp, BinOp, Expr, FnDecl, Item, Module, ScalarType, Stmt, StructDecl, Type, UnOp,
};

use crate::borrow::{check_borrow_cfg, BorrowCfg, BorrowCfgNode, CallArgLoan, Loan, LoanCopy};
use crate::check::{BindingId, SemError, SemErrorKind, TypedConst, TypedModule};
use crate::types::{
    can_widen, checked_align_up, common_type, compute_layout, in_range, is_int_type, FieldLayout,
    ResolvedType, StructLayout,
};

const V3_BUILTINS: &[&str] = &[
    "address_of",
    "load",
    "store",
    "offset",
    "slice",
    "len",
    "raw_address",
    "recover",
];

fn ty_is_v3(t: &Type) -> bool {
    !matches!(t, Type::Scalar(_))
}

fn expr_is_v3(e: &Expr) -> bool {
    match e {
        Expr::ArrayLit(_)
        | Expr::StructLit { .. }
        | Expr::Field(_, _)
        | Expr::Index(_, _)
        | Expr::SizeOf(_)
        | Expr::AlignOf(_)
        | Expr::OffsetOf(_, _) => true,
        Expr::UnOp(_, a) | Expr::Cast(a, _) => expr_is_v3(a),
        Expr::BinOp(_, a, b) => expr_is_v3(a) || expr_is_v3(b),
        Expr::Call(segs, args) => {
            (segs.len() == 1 && V3_BUILTINS.contains(&segs[0].as_str()))
                || args.iter().any(expr_is_v3)
        }
        Expr::IntLit(_) | Expr::BoolLit(_) | Expr::Var(_) => false,
    }
}

fn stmt_is_v3(s: &Stmt) -> bool {
    match s {
        Stmt::Decl { ty, init, .. } => {
            ty.as_ref().map_or(false, ty_is_v3) || init.as_ref().map_or(false, expr_is_v3)
        }
        Stmt::Assign { val, .. } => expr_is_v3(val),
        Stmt::AssignPlace { .. } | Stmt::Unsafe(_) | Stmt::Match { .. } => true,
        Stmt::If {
            branches,
            else_body,
        } => {
            branches
                .iter()
                .any(|(c, b)| expr_is_v3(c) || b.iter().any(stmt_is_v3))
                || else_body
                    .as_ref()
                    .map_or(false, |b| b.iter().any(stmt_is_v3))
        }
        Stmt::While { cond, body } => expr_is_v3(cond) || body.iter().any(stmt_is_v3),
        Stmt::Return(Some(e))
        | Stmt::Requires(e)
        | Stmt::Ensures(e)
        | Stmt::Invariant(e)
        | Stmt::Decreases(e) => expr_is_v3(e),
        Stmt::GhostDecl { ty, init, .. } => {
            ty.as_ref().map_or(false, ty_is_v3) || expr_is_v3(init)
        }
        Stmt::Call { callee, args } => {
            (callee.len() == 1 && V3_BUILTINS.contains(&callee[0].as_str()))
                || args.iter().any(expr_is_v3)
        }
        Stmt::Break | Stmt::Continue | Stmt::Return(None) | Stmt::Label(_) | Stmt::Jump(_) => false,
    }
}

pub fn uses_v3_features(m: &Module) -> bool {
    for item in &m.items {
        match item {
            Item::Struct(_) | Item::Import(_) | Item::Static(_) | Item::ExternFn(_) => return true,
            Item::Const(c) => {
                if c.ty.as_ref().map_or(false, ty_is_v3) || expr_is_v3(&c.val) {
                    return true;
                }
            }
            Item::Fn(f) => {
                if f.params.iter().any(|p| ty_is_v3(&p.ty))
                    || f.ret_ty.as_ref().map_or(false, ty_is_v3)
                    || f.body.iter().any(stmt_is_v3)
                {
                    return true;
                }
            }
        }
    }
    false
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum V3Expr {
    IntLit(ScalarType, i128),
    BoolLit(bool),
    Var(BindingId, ResolvedType),
    ArrayLit(Vec<V3Expr>, ResolvedType),
    StructLit {
        name: String,
        fields: Vec<(String, V3Expr)>,
        ty: ResolvedType,
    },
    Field {
        base: Box<V3Expr>,
        field: String,
        offset: u64,
        ty: ResolvedType,
    },
    Index {
        base: Box<V3Expr>,
        idx: Box<V3Expr>,
        ty: ResolvedType,
    },
    AddrOf {
        place: Box<V3Expr>,
        is_mut: bool,
        root: BindingId,
        ty: ResolvedType,
    },
    Load {
        ptr: Box<V3Expr>,
        ty: ResolvedType,
    },
    Offset {
        ptr: Box<V3Expr>,
        delta: Box<V3Expr>,
        ty: ResolvedType,
    },
    Slice {
        base: Box<V3Expr>,
        start: Box<V3Expr>,
        count: Box<V3Expr>,
        is_mut: bool,
        root: Option<BindingId>,
        ty: ResolvedType,
    },
    Len {
        slice: Box<V3Expr>,
    },
    RawAddress {
        ptr: Box<V3Expr>,
    },
    Recover {
        addr: Box<V3Expr>,
        witness: Box<V3Expr>,
        ty: ResolvedType,
    },
    UnOp(UnOp, Box<V3Expr>, ResolvedType),
    BinOp(BinOp, Box<V3Expr>, Box<V3Expr>, ScalarType, ResolvedType),
    Cast(Box<V3Expr>, ScalarType),
    Call(String, Vec<V3Expr>, ResolvedType),
}

impl V3Expr {
    pub fn ty(&self) -> ResolvedType {
        match self {
            Self::IntLit(s, _) => ResolvedType::Scalar(*s),
            Self::BoolLit(_) => ResolvedType::Scalar(ScalarType::Bool),
            Self::Var(_, t)
            | Self::ArrayLit(_, t)
            | Self::StructLit { ty: t, .. }
            | Self::Field { ty: t, .. }
            | Self::Index { ty: t, .. }
            | Self::AddrOf { ty: t, .. }
            | Self::Load { ty: t, .. }
            | Self::Offset { ty: t, .. }
            | Self::Slice { ty: t, .. }
            | Self::Recover { ty: t, .. }
            | Self::UnOp(_, _, t)
            | Self::BinOp(_, _, _, _, t)
            | Self::Call(_, _, t) => t.clone(),
            Self::Len { .. } => ResolvedType::Scalar(ScalarType::U64),
            Self::RawAddress { .. } => ResolvedType::Addr,
            Self::Cast(_, s) => ResolvedType::Scalar(*s),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum V3Stmt {
    Decl {
        id: BindingId,
        is_mut: bool,
        ty: ResolvedType,
        init: Option<V3Expr>,
    },
    Assign {
        id: BindingId,
        op: AssignOp,
        val: V3Expr,
        ty: ResolvedType,
    },
    AssignPlace {
        target: V3Expr,
        op: AssignOp,
        val: V3Expr,
        ty: ResolvedType,
    },
    Store {
        ptr: V3Expr,
        val: V3Expr,
    },
    If {
        branches: Vec<(V3Expr, Vec<V3Stmt>)>,
        else_body: Option<Vec<V3Stmt>>,
    },
    While {
        cond: V3Expr,
        body: Vec<V3Stmt>,
    },
    Unsafe(Vec<V3Stmt>),
    Break,
    Continue,
    Return(Option<V3Expr>),
    Label(String),
    Jump(String),
    CallStmt {
        callee: String,
        args: Vec<V3Expr>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct V3Fn {
    pub is_pub: bool,
    pub name: String,
    pub params: Vec<(BindingId, ResolvedType)>,
    pub param_names: Vec<(BindingId, String)>,
    pub ret_ty: ResolvedType,
    pub binding_types: Vec<(BindingId, ResolvedType)>,
    pub body: Vec<V3Stmt>,
}

fn layout_err_to_sem(code: &'static str, msg: String) -> SemError {
    let kind = match code {
        "LENGTH" => SemErrorKind::Length,
        "SIZE" => SemErrorKind::SizeOverflow,
        "CYCLE" => SemErrorKind::Cycle,
        _ => SemErrorKind::TypeMismatch,
    };
    SemError::new(kind, msg)
}

fn resolve_type(
    ty: &Type,
    struct_names: &[String],
) -> Result<ResolvedType, SemError> {
    match ty {
        Type::Scalar(s) => Ok(ResolvedType::Scalar(*s)),
        Type::Addr => Ok(ResolvedType::Addr),
        Type::Array(inner, n) => {
            if *n == 0 {
                return Err(SemError::new(
                    SemErrorKind::Length,
                    "array length must be positive (got 0)",
                ));
            }
            if *n > u64::MAX as u128 {
                return Err(SemError::new(
                    SemErrorKind::SizeOverflow,
                    "array length overflows u64",
                ));
            }
            let r = resolve_type(inner, struct_names)?;
            Ok(ResolvedType::Array(Box::new(r), *n as u64))
        }
        Type::Named(name) => {
            if !struct_names.iter().any(|s| s == name) {
                return Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("unknown type '{}'", name),
                ));
            }
            Ok(ResolvedType::Struct(name.clone()))
        }
        Type::Ptr { is_mut, inner } => Ok(ResolvedType::Ptr {
            is_mut: *is_mut,
            inner: Box::new(resolve_type(inner, struct_names)?),
        }),
        Type::Slice { is_mut, inner } => Ok(ResolvedType::Slice {
            is_mut: *is_mut,
            inner: Box::new(resolve_type(inner, struct_names)?),
        }),
        Type::Result(_, _) => Err(SemError::new(
            SemErrorKind::TypeMismatch,
            "Result<T, E> is only supported in profile 0.5 projects",
        )),
    }
}

fn validate_type_layout(ty: &ResolvedType, structs: &[StructLayout]) -> Result<(), SemError> {
    compute_layout(ty, structs)
        .map(|_| ())
        .map_err(|code| layout_err_to_sem(code, format!("invalid layout for {}", ty.to_str_repr())))
}

fn collect_by_value_deps(ty: &ResolvedType, out: &mut Vec<String>) {
    match ty {
        ResolvedType::Struct(name) => {
            if !out.contains(name) {
                out.push(name.clone());
            }
        }
        ResolvedType::Array(inner, _) => collect_by_value_deps(inner, out),
        ResolvedType::Scalar(_)
        | ResolvedType::Addr
        | ResolvedType::Ptr { .. }
        | ResolvedType::Slice { .. } => {}
    }
}

fn resolve_structs(decls: &[&StructDecl]) -> Result<Vec<StructLayout>, SemError> {
    let mut names = Vec::with_capacity(decls.len());
    for d in decls {
        if names.contains(&d.name) {
            return Err(SemError::new(
                SemErrorKind::Duplicate,
                format!("duplicate struct '{}'", d.name),
            ));
        }
        names.push(d.name.clone());
    }

    let mut raw_fields: Vec<Vec<(String, ResolvedType)>> = Vec::with_capacity(decls.len());
    for d in decls {
        let mut seen = Vec::new();
        let mut flds = Vec::with_capacity(d.fields.len());
        for (fname, fty) in &d.fields {
            if seen.contains(fname) {
                return Err(SemError::new(
                    SemErrorKind::DupField,
                    format!("duplicate field '{}' in struct '{}'", fname, d.name),
                ));
            }
            seen.push(fname.clone());
            flds.push((fname.clone(), resolve_type(fty, &names)?));
        }
        raw_fields.push(flds);
    }

    // 3-color DFS cycle detection (0=unvisited, 1=visiting, 2=done)
    let mut color = vec![0u8; decls.len()];
    let mut order = Vec::with_capacity(decls.len());
    fn dfs(
        idx: usize,
        names: &[String],
        raw_fields: &[Vec<(String, ResolvedType)>],
        color: &mut [u8],
        order: &mut Vec<usize>,
    ) -> Result<(), SemError> {
        color[idx] = 1;
        let mut deps = Vec::new();
        for (_, fty) in &raw_fields[idx] {
            collect_by_value_deps(fty, &mut deps);
        }
        for dep in deps {
            if let Some(didx) = names.iter().position(|n| n == &dep) {
                if color[didx] == 1 {
                    return Err(SemError::new(
                        SemErrorKind::Cycle,
                        format!("cyclic by-value struct definition involving '{}'", dep),
                    ));
                }
                if color[didx] == 0 {
                    dfs(didx, names, raw_fields, color, order)?;
                }
            }
        }
        color[idx] = 2;
        order.push(idx);
        Ok(())
    }
    for i in 0..decls.len() {
        if color[i] == 0 {
            dfs(i, &names, &raw_fields, &mut color, &mut order)?;
        }
    }

    let mut layouts = Vec::with_capacity(decls.len());
    for idx in order {
        let mut offset = 0u64;
        let mut max_align = 1u64;
        let mut flayouts = Vec::with_capacity(raw_fields[idx].len());
        for (fname, fty) in &raw_fields[idx] {
            let fl = compute_layout(fty, &layouts).map_err(|code| {
                layout_err_to_sem(
                    code,
                    format!("invalid layout for field '{}.{}'", decls[idx].name, fname),
                )
            })?;
            offset = checked_align_up(offset, fl.align).ok_or_else(|| {
                SemError::new(
                    SemErrorKind::SizeOverflow,
                    format!("layout overflow aligning field '{}.{}'", decls[idx].name, fname),
                )
            })?;
            let f_off = offset;
            offset = offset.checked_add(fl.size).ok_or_else(|| {
                SemError::new(
                    SemErrorKind::SizeOverflow,
                    format!("layout overflow in struct '{}'", decls[idx].name),
                )
            })?;
            if fl.align > max_align {
                max_align = fl.align;
            }
            flayouts.push(FieldLayout {
                name: fname.clone(),
                ty: fty.clone(),
                offset: f_off,
                size: fl.size,
                align: fl.align,
            });
        }
        let total = checked_align_up(offset, max_align).ok_or_else(|| {
            SemError::new(
                SemErrorKind::SizeOverflow,
                format!("layout overflow rounding struct '{}'", decls[idx].name),
            )
        })?;
        if total > i32::MAX as u64 {
            return Err(SemError::new(
                SemErrorKind::SizeOverflow,
                format!("struct '{}' exceeds maximum stack size", decls[idx].name),
            ));
        }
        layouts.push(StructLayout {
            name: decls[idx].name.clone(),
            fields: flayouts,
            size: total,
            align: max_align,
        });
    }
    Ok(layouts)
}

#[derive(Clone, Debug)]
struct V3FnSig {
    name: String,
    params: Vec<ResolvedType>,
    ret_ty: Option<ResolvedType>,
}

#[derive(Clone, Debug)]
struct V3Binding {
    name: String,
    id: BindingId,
    is_mut: bool,
    is_param: bool,
    ty: ResolvedType,
}

type InitSet = Vec<BindingId>;

fn init_add(s: &mut InitSet, id: BindingId) {
    if !s.contains(&id) {
        s.push(id);
    }
}

fn init_intersect(a: &[BindingId], b: &[BindingId]) -> InitSet {
    a.iter().copied().filter(|id| b.contains(id)).collect()
}

struct V3State<'a> {
    next_id: BindingId,
    scopes: Vec<Vec<V3Binding>>,
    binding_types: Vec<(BindingId, ResolvedType)>,
    prov: Vec<(BindingId, Vec<BindingId>)>,
    init: InitSet,
    reachable: bool,
    in_loop: bool,
    in_unsafe: bool,
    ret_ty: Option<ResolvedType>,
    inferred_ret: Option<ResolvedType>,
    labels_in: Vec<(String, InitSet)>,
    seen_labels: Vec<String>,
    structs: &'a [StructLayout],
    struct_names: &'a [String],
    sigs: &'a [V3FnSig],
}

impl<'a> V3State<'a> {
    fn lookup_binding(&self, name: &str) -> Option<V3Binding> {
        for sc in self.scopes.iter().rev() {
            if let Some(b) = sc.iter().find(|b| b.name == name) {
                return Some(b.clone());
            }
        }
        None
    }

    fn lookup_sig(&self, name: &str) -> Option<&V3FnSig> {
        self.sigs.iter().find(|s| s.name == name)
    }

    fn lookup_struct(&self, name: &str) -> Option<&StructLayout> {
        self.structs.iter().find(|s| s.name == name)
    }

    fn get_prov(&self, id: BindingId) -> Vec<BindingId> {
        self.prov
            .iter()
            .find(|(b, _)| *b == id)
            .map(|(_, p)| p.clone())
            .unwrap_or_default()
    }

    fn set_prov(&mut self, id: BindingId, origins: Vec<BindingId>) {
        if let Some((_, p)) = self.prov.iter_mut().find(|(b, _)| *b == id) {
            *p = origins;
        } else {
            self.prov.push((id, origins));
        }
    }

    fn is_param(&self, id: BindingId) -> bool {
        self.scopes
            .iter()
            .flat_map(|s| s.iter())
            .find(|b| b.id == id)
            .map_or(false, |b| b.is_param)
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

fn types_compatible(src: &ResolvedType, dst: &ResolvedType) -> bool {
    if src == dst {
        return true;
    }
    match (src, dst) {
        (ResolvedType::Scalar(a), ResolvedType::Scalar(b)) => can_widen(*a, *b),
        (
            ResolvedType::Ptr {
                is_mut: sm,
                inner: si,
            },
            ResolvedType::Ptr {
                is_mut: dm,
                inner: di,
            },
        )
        | (
            ResolvedType::Slice {
                is_mut: sm,
                inner: si,
            },
            ResolvedType::Slice {
                is_mut: dm,
                inner: di,
            },
        ) => si == di && (*sm || !*dm),
        _ => false,
    }
}

fn eval_const_i128(e: &V3Expr) -> Option<i128> {
    match e {
        V3Expr::IntLit(_, v) => Some(*v),
        V3Expr::UnOp(UnOp::Neg, inner, _) => eval_const_i128(inner)?.checked_neg(),
        V3Expr::Cast(inner, dst) if is_int_type(*dst) => {
            let v = eval_const_i128(inner)?;
            if in_range(*dst, v) {
                Some(v)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn place_root_info(st: &V3State<'_>, e: &Expr) -> Result<(BindingId, bool, bool), SemError> {
    match e {
        Expr::Var(name) => {
            let b = st.lookup_binding(name).ok_or_else(|| {
                SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("unknown binding '{}'", name),
                )
            })?;
            let is_init = st.init.contains(&b.id);
            Ok((b.id, b.is_mut, is_init))
        }
        Expr::Field(base, _) => place_root_info(st, base),
        Expr::Index(base, _) => {
            // If indexing a slice, mutability follows slice's is_mut!
            if let Expr::Var(name) = base.as_ref() {
                if let Some(b) = st.lookup_binding(name) {
                    if let ResolvedType::Slice { is_mut, .. } = b.ty {
                        return Ok((b.id, is_mut, st.init.contains(&b.id)));
                    }
                }
            }
            place_root_info(st, base)
        }
        _ => Err(SemError::new(
            SemErrorKind::NotPlace,
            "expression is not an addressable place",
        )),
    }
}

fn expr_prov(st: &V3State<'_>, e: &V3Expr) -> Vec<BindingId> {
    match e {
        V3Expr::Var(id, _) => st.get_prov(*id),
        V3Expr::AddrOf { root, .. } => vec![*root],
        V3Expr::Offset { ptr, .. } => expr_prov(st, ptr),
        V3Expr::Recover { witness, .. } => expr_prov(st, witness),
        V3Expr::Slice { root, .. } => root.iter().copied().collect(),
        _ => Vec::new(),
    }
}

fn check_v3_expr(
    st: &V3State<'_>,
    expected: Option<&ResolvedType>,
    expr: &Expr,
) -> Result<V3Expr, SemError> {
    match expr {
        Expr::IntLit(n) => {
            let ty = match expected.and_then(|t| t.as_scalar()) {
                Some(t) if is_int_type(t) => t,
                _ => ScalarType::I64,
            };
            let v = i128::try_from(*n).map_err(|_| {
                SemError::new(
                    SemErrorKind::LitRange,
                    format!("literal {} out of range", n),
                )
            })?;
            if !in_range(ty, v) {
                return Err(SemError::new(
                    SemErrorKind::LitRange,
                    format!("literal {} out of range for {}", n, ty.as_str()),
                ));
            }
            Ok(V3Expr::IntLit(ty, v))
        }
        Expr::BoolLit(b) => Ok(V3Expr::BoolLit(*b)),
        Expr::Var(name) => {
            let b = st.lookup_binding(name).ok_or_else(|| {
                SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("unknown binding '{}'", name),
                )
            })?;
            if st.reachable && !st.init.contains(&b.id) {
                return Err(SemError::new(
                    SemErrorKind::UninitRead,
                    format!("read of uninitialized binding '{}'", name),
                ));
            }
            Ok(V3Expr::Var(b.id, b.ty))
        }
        Expr::ArrayLit(elems) => {
            let (exp_elem, exp_len) = match expected {
                Some(ResolvedType::Array(et, len)) => (Some(et.as_ref()), Some(*len)),
                _ => (None, None),
            };
            if let Some(n) = exp_len {
                if elems.len() as u64 != n {
                    return Err(SemError::new(
                        SemErrorKind::Length,
                        format!("array literal has {} elements, expected {}", elems.len(), n),
                    ));
                }
            }
            if elems.is_empty() {
                return Err(SemError::new(
                    SemErrorKind::Length,
                    "array literal cannot be empty",
                ));
            }
            let mut telems = Vec::with_capacity(elems.len());
            let mut elem_ty: Option<ResolvedType> = exp_elem.cloned();
            for el in elems {
                let te = check_v3_expr(st, elem_ty.as_ref(), el)?;
                match &elem_ty {
                    None => elem_ty = Some(te.ty()),
                    Some(want) => {
                        if !types_compatible(&te.ty(), want) {
                            return Err(SemError::new(
                                SemErrorKind::TypeMismatch,
                                format!(
                                    "array element has type {}, expected {}",
                                    te.ty().to_str_repr(),
                                    want.to_str_repr()
                                ),
                            ));
                        }
                    }
                }
                telems.push(te);
            }
            let et = elem_ty.expect("non-empty array");
            let ty = ResolvedType::Array(Box::new(et), telems.len() as u64);
            validate_type_layout(&ty, st.structs)?;
            Ok(V3Expr::ArrayLit(telems, ty))
        }
        Expr::StructLit { name, fields } => {
            let sl = st.lookup_struct(name).ok_or_else(|| {
                SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("unknown struct '{}'", name),
                )
            })?;
            let mut seen = Vec::new();
            let mut tfields = Vec::with_capacity(fields.len());
            for (fname, fexpr) in fields {
                if seen.contains(fname) {
                    return Err(SemError::new(
                        SemErrorKind::DupField,
                        format!("duplicate field '{}' in '{}' literal", fname, name),
                    ));
                }
                seen.push(fname.clone());
                let fl = sl.fields.iter().find(|f| f.name == *fname).ok_or_else(|| {
                    SemError::new(
                        SemErrorKind::Field,
                        format!("unknown field '{}' on struct '{}'", fname, name),
                    )
                })?;
                let te = check_v3_expr(st, Some(&fl.ty), fexpr)?;
                if !types_compatible(&te.ty(), &fl.ty) {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        format!(
                            "field '{}.{}' has type {}, expected {}",
                            name,
                            fname,
                            te.ty().to_str_repr(),
                            fl.ty.to_str_repr()
                        ),
                    ));
                }
                tfields.push((fname.clone(), te));
            }
            for fl in &sl.fields {
                if !seen.contains(&fl.name) {
                    return Err(SemError::new(
                        SemErrorKind::Field,
                        format!("missing field '{}' in '{}' literal", fl.name, name),
                    ));
                }
            }
            Ok(V3Expr::StructLit {
                name: name.clone(),
                fields: tfields,
                ty: ResolvedType::Struct(name.clone()),
            })
        }
        Expr::Field(base, fname) => {
            let tb = check_v3_expr(st, None, base)?;
            let sname = match tb.ty() {
                ResolvedType::Struct(n) => n,
                other => {
                    return Err(SemError::new(
                        SemErrorKind::Field,
                        format!("field access on non-struct type {}", other.to_str_repr()),
                    ));
                }
            };
            let sl = st.lookup_struct(&sname).ok_or_else(|| {
                SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("unknown struct '{}'", sname),
                )
            })?;
            let fl = sl.fields.iter().find(|f| f.name == *fname).ok_or_else(|| {
                SemError::new(
                    SemErrorKind::Field,
                    format!("unknown field '{}' on struct '{}'", fname, sname),
                )
            })?;
            Ok(V3Expr::Field {
                base: Box::new(tb),
                field: fname.clone(),
                offset: fl.offset,
                ty: fl.ty.clone(),
            })
        }
        Expr::Index(base, idx) => {
            let tb = check_v3_expr(st, None, base)?;
            let ti = check_v3_expr(st, Some(&ResolvedType::Scalar(ScalarType::U64)), idx)?;
            let idx_sc = ti.ty().as_scalar().ok_or_else(|| {
                SemError::new(SemErrorKind::TypeMismatch, "index must be an integer")
            })?;
            if !is_int_type(idx_sc) {
                return Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    "index must be an integer",
                ));
            }
            match tb.ty() {
                ResolvedType::Array(elem, len) => {
                    if let Some(c) = eval_const_i128(&ti) {
                        if c < 0 || (c as u128) >= (len as u128) {
                            return Err(SemError::new(
                                SemErrorKind::Bounds,
                                format!("literal index {} out of bounds for length {}", c, len),
                            ));
                        }
                    }
                    Ok(V3Expr::Index {
                        base: Box::new(tb),
                        idx: Box::new(ti),
                        ty: *elem,
                    })
                }
                ResolvedType::Slice { inner, .. } => Ok(V3Expr::Index {
                    base: Box::new(tb),
                    idx: Box::new(ti),
                    ty: *inner,
                }),
                other => Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("cannot index type {}", other.to_str_repr()),
                )),
            }
        }
        Expr::SizeOf(t) => {
            let rt = resolve_type(t, st.struct_names)?;
            let l = compute_layout(&rt, st.structs)
                .map_err(|c| layout_err_to_sem(c, format!("size_of({})", rt.to_str_repr())))?;
            Ok(V3Expr::IntLit(ScalarType::U64, l.size as i128))
        }
        Expr::AlignOf(t) => {
            let rt = resolve_type(t, st.struct_names)?;
            let l = compute_layout(&rt, st.structs)
                .map_err(|c| layout_err_to_sem(c, format!("align_of({})", rt.to_str_repr())))?;
            Ok(V3Expr::IntLit(ScalarType::U64, l.align as i128))
        }
        Expr::OffsetOf(t, fname) => {
            let rt = resolve_type(t, st.struct_names)?;
            let sname = match rt {
                ResolvedType::Struct(n) => n,
                other => {
                    return Err(SemError::new(
                        SemErrorKind::Field,
                        format!("offset_of on non-struct type {}", other.to_str_repr()),
                    ));
                }
            };
            let sl = st.lookup_struct(&sname).ok_or_else(|| {
                SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("unknown struct '{}'", sname),
                )
            })?;
            let fl = sl.fields.iter().find(|f| f.name == *fname).ok_or_else(|| {
                SemError::new(
                    SemErrorKind::Field,
                    format!("unknown field '{}' on struct '{}'", fname, sname),
                )
            })?;
            Ok(V3Expr::IntLit(ScalarType::U64, fl.offset as i128))
        }
        Expr::UnOp(op, inner) => {
            let te = check_v3_expr(st, expected, inner)?;
            let sc = te.ty().as_scalar().ok_or_else(|| {
                SemError::new(SemErrorKind::TypeMismatch, "unary op requires scalar")
            })?;
            match op {
                UnOp::Neg | UnOp::BitNot => {
                    if !is_int_type(sc) {
                        return Err(SemError::new(
                            SemErrorKind::TypeMismatch,
                            "unary arithmetic op requires integer",
                        ));
                    }
                    Ok(V3Expr::UnOp(*op, Box::new(te), ResolvedType::Scalar(sc)))
                }
                UnOp::LogNot => {
                    if sc != ScalarType::Bool {
                        return Err(SemError::new(
                            SemErrorKind::TypeMismatch,
                            "not requires bool",
                        ));
                    }
                    Ok(V3Expr::UnOp(
                        *op,
                        Box::new(te),
                        ResolvedType::Scalar(ScalarType::Bool),
                    ))
                }
            }
        }
        Expr::BinOp(op, lhs, rhs) => {
            let is_cmp = matches!(
                op,
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
            );
            let is_logic = matches!(op, BinOp::And | BinOp::Or);
            if is_logic {
                let tl = check_v3_expr(st, Some(&ResolvedType::Scalar(ScalarType::Bool)), lhs)?;
                let tr = check_v3_expr(st, Some(&ResolvedType::Scalar(ScalarType::Bool)), rhs)?;
                if tl.ty() != ResolvedType::Scalar(ScalarType::Bool)
                    || tr.ty() != ResolvedType::Scalar(ScalarType::Bool)
                {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        "logical op requires bool operands",
                    ));
                }
                return Ok(V3Expr::BinOp(
                    *op,
                    Box::new(tl),
                    Box::new(tr),
                    ScalarType::Bool,
                    ResolvedType::Scalar(ScalarType::Bool),
                ));
            }
            let op_exp = if is_cmp { None } else { expected };
            let tl = check_v3_expr(st, op_exp, lhs)?;
            let tl_sc = tl.ty().as_scalar().ok_or_else(|| {
                SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!(
                        "binary op '{}' requires scalar operand, got {}",
                        op.as_str(),
                        tl.ty().to_str_repr()
                    ),
                )
            })?;
            let tr_exp = if matches!(op, BinOp::Shl | BinOp::Shr) {
                None
            } else {
                Some(ResolvedType::Scalar(tl_sc))
            };
            let tr = check_v3_expr(st, tr_exp.as_ref(), rhs)?;
            let tr_sc = tr.ty().as_scalar().ok_or_else(|| {
                SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!(
                        "binary op '{}' requires scalar operand, got {}",
                        op.as_str(),
                        tr.ty().to_str_repr()
                    ),
                )
            })?;
            let op_ty = if matches!(op, BinOp::Shl | BinOp::Shr) {
                if !is_int_type(tl_sc) || !is_int_type(tr_sc) {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        "shift requires integer operands",
                    ));
                }
                tl_sc
            } else {
                common_type(tl_sc, tr_sc).ok_or_else(|| {
                    SemError::new(
                        SemErrorKind::TypeMismatch,
                        format!(
                            "incompatible operand types {} and {}",
                            tl_sc.as_str(),
                            tr_sc.as_str()
                        ),
                    )
                })?
            };
            let ret_ty = if is_cmp {
                ResolvedType::Scalar(ScalarType::Bool)
            } else {
                ResolvedType::Scalar(op_ty)
            };
            Ok(V3Expr::BinOp(*op, Box::new(tl), Box::new(tr), op_ty, ret_ty))
        }
        Expr::Cast(inner, dst) => {
            let te = check_v3_expr(st, None, inner)?;
            if te.ty().as_scalar().is_none() {
                return Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("cannot cast {} to {}", te.ty().to_str_repr(), dst.as_str()),
                ));
            }
            Ok(V3Expr::Cast(Box::new(te), *dst))
        }
        Expr::Call(segs, args) => {
            if segs.len() == 1 {
                let name = segs[0].as_str();
                match name {
                    "address_of" => {
                        if args.len() != 1 {
                            return Err(SemError::new(
                                SemErrorKind::Length,
                                "address_of expects 1 argument",
                            ));
                        }
                        let (root, root_mut, is_init) = place_root_info(st, &args[0])?;
                        if !is_init {
                            return Err(SemError::new(
                                SemErrorKind::UninitRead,
                                "address_of requires initialized storage",
                            ));
                        }
                        let tp = check_v3_expr(st, None, &args[0])?;
                        let want_mut = match expected {
                            Some(ResolvedType::Ptr { is_mut, .. }) => *is_mut,
                            _ => false,
                        };
                        if want_mut && !root_mut {
                            return Err(SemError::new(
                                SemErrorKind::WriteDenied,
                                "cannot take mutable pointer to immutable place",
                            ));
                        }
                        let ty = ResolvedType::Ptr {
                            is_mut: want_mut,
                            inner: Box::new(tp.ty()),
                        };
                        return Ok(V3Expr::AddrOf {
                            place: Box::new(tp),
                            is_mut: want_mut,
                            root,
                            ty,
                        });
                    }
                    "load" => {
                        if args.len() != 1 {
                            return Err(SemError::new(
                                SemErrorKind::Length,
                                "load expects 1 argument",
                            ));
                        }
                        let tp = check_v3_expr(st, None, &args[0])?;
                        match tp.ty() {
                            ResolvedType::Ptr { inner, .. } => {
                                return Ok(V3Expr::Load {
                                    ptr: Box::new(tp),
                                    ty: *inner,
                                });
                            }
                            other => {
                                return Err(SemError::new(
                                    SemErrorKind::TypeMismatch,
                                    format!(
                                        "load requires ptr<T>, got {}",
                                        other.to_str_repr()
                                    ),
                                ));
                            }
                        }
                    }
                    "offset" => {
                        if args.len() != 2 {
                            return Err(SemError::new(
                                SemErrorKind::Length,
                                "offset expects 2 arguments",
                            ));
                        }
                        let tp = check_v3_expr(st, None, &args[0])?;
                        let pty = tp.ty();
                        if !pty.is_ptr() {
                            return Err(SemError::new(
                                SemErrorKind::TypeMismatch,
                                "offset requires ptr<T>",
                            ));
                        }
                        let td =
                            check_v3_expr(st, Some(&ResolvedType::Scalar(ScalarType::U64)), &args[1])?;
                        if !td.ty().as_scalar().map_or(false, is_int_type) {
                            return Err(SemError::new(
                                SemErrorKind::TypeMismatch,
                                "offset count must be integer",
                            ));
                        }
                        return Ok(V3Expr::Offset {
                            ptr: Box::new(tp),
                            delta: Box::new(td),
                            ty: pty,
                        });
                    }
                    "slice" => {
                        if args.len() != 3 {
                            return Err(SemError::new(
                                SemErrorKind::Length,
                                "slice expects 3 arguments",
                            ));
                        }
                        let (root, root_mut, is_init) = place_root_info(st, &args[0])?;
                        if !is_init {
                            return Err(SemError::new(
                                SemErrorKind::UninitRead,
                                "slice requires initialized storage",
                            ));
                        }
                        let tb = check_v3_expr(st, None, &args[0])?;
                        let elem = match tb.ty() {
                            ResolvedType::Array(e, _) => *e,
                            ResolvedType::Slice { inner, .. } => *inner,
                            other => {
                                return Err(SemError::new(
                                    SemErrorKind::TypeMismatch,
                                    format!(
                                        "slice requires array or slice, got {}",
                                        other.to_str_repr()
                                    ),
                                ));
                            }
                        };
                        let want_mut = match expected {
                            Some(ResolvedType::Slice { is_mut, .. }) => *is_mut,
                            _ => false,
                        };
                        if want_mut && !root_mut {
                            return Err(SemError::new(
                                SemErrorKind::WriteDenied,
                                "cannot create mutable slice from immutable storage",
                            ));
                        }
                        let ts =
                            check_v3_expr(st, Some(&ResolvedType::Scalar(ScalarType::U64)), &args[1])?;
                        let tc =
                            check_v3_expr(st, Some(&ResolvedType::Scalar(ScalarType::U64)), &args[2])?;
                        let ty = ResolvedType::Slice {
                            is_mut: want_mut,
                            inner: Box::new(elem),
                        };
                        return Ok(V3Expr::Slice {
                            base: Box::new(tb),
                            start: Box::new(ts),
                            count: Box::new(tc),
                            is_mut: want_mut,
                            root: Some(root),
                            ty,
                        });
                    }
                    "len" => {
                        if args.len() != 1 {
                            return Err(SemError::new(
                                SemErrorKind::Length,
                                "len expects 1 argument",
                            ));
                        }
                        let ts = check_v3_expr(st, None, &args[0])?;
                        if !ts.ty().is_slice() {
                            return Err(SemError::new(
                                SemErrorKind::TypeMismatch,
                                "len requires slice<T>",
                            ));
                        }
                        return Ok(V3Expr::Len {
                            slice: Box::new(ts),
                        });
                    }
                    "raw_address" => {
                        if args.len() != 1 {
                            return Err(SemError::new(
                                SemErrorKind::Length,
                                "raw_address expects 1 argument",
                            ));
                        }
                        let tp = check_v3_expr(st, None, &args[0])?;
                        if !tp.ty().is_ptr() {
                            return Err(SemError::new(
                                SemErrorKind::TypeMismatch,
                                "raw_address requires ptr<T>",
                            ));
                        }
                        return Ok(V3Expr::RawAddress { ptr: Box::new(tp) });
                    }
                    "recover" => {
                        if !st.in_unsafe {
                            return Err(SemError::new(
                                SemErrorKind::UnsafeRequired,
                                "recover requires an unsafe block",
                            ));
                        }
                        if args.len() != 2 {
                            return Err(SemError::new(
                                SemErrorKind::Length,
                                "recover expects 2 arguments",
                            ));
                        }
                        let ta = check_v3_expr(st, Some(&ResolvedType::Addr), &args[0])?;
                        if ta.ty() != ResolvedType::Addr {
                            return Err(SemError::new(
                                SemErrorKind::TypeMismatch,
                                "recover first argument must be addr",
                            ));
                        }
                        let tw = check_v3_expr(st, None, &args[1])?;
                        let wty = tw.ty();
                        if !wty.is_ptr() {
                            return Err(SemError::new(
                                SemErrorKind::TypeMismatch,
                                "recover witness must be ptr<T>",
                            ));
                        }
                        return Ok(V3Expr::Recover {
                            addr: Box::new(ta),
                            witness: Box::new(tw),
                            ty: wty,
                        });
                    }
                    _ => {}
                }
                let sig = st.lookup_sig(name).ok_or_else(|| {
                    SemError::new(
                        SemErrorKind::TypeMismatch,
                        format!("unknown function '{}'", name),
                    )
                })?;
                if args.len() != sig.params.len() {
                    return Err(SemError::new(
                        SemErrorKind::Length,
                        format!(
                            "function '{}' expects {} args, got {}",
                            name,
                            sig.params.len(),
                            args.len()
                        ),
                    ));
                }
                let mut targs = Vec::with_capacity(args.len());
                for (a, pty) in args.iter().zip(sig.params.iter()) {
                    let ta = check_v3_expr(st, Some(pty), a)?;
                    if !types_compatible(&ta.ty(), pty) {
                        return Err(SemError::new(
                            SemErrorKind::TypeMismatch,
                            format!(
                                "argument type {} incompatible with parameter {}",
                                ta.ty().to_str_repr(),
                                pty.to_str_repr()
                            ),
                        ));
                    }
                    targs.push(ta);
                }
                let rt = sig.ret_ty.clone().ok_or_else(|| {
                    SemError::new(
                        SemErrorKind::UnresolvedReturn,
                        format!("unresolved return type for '{}'", name),
                    )
                })?;
                return Ok(V3Expr::Call(String::from(name), targs, rt));
            }
            Err(SemError::new(
                SemErrorKind::TypeMismatch,
                format!("unsupported callee '{}'", segs.join(".")),
            ))
        }
    }
}

fn check_v3_block(st: &mut V3State<'_>, stmts: &[Stmt]) -> Result<Vec<V3Stmt>, SemError> {
    st.scopes.push(Vec::new());
    let res = check_v3_stmts(st, stmts);
    st.scopes.pop();
    res
}

fn check_v3_stmts(st: &mut V3State<'_>, stmts: &[Stmt]) -> Result<Vec<V3Stmt>, SemError> {
    let mut out = Vec::with_capacity(stmts.len());
    for s in stmts {
        out.push(check_v3_stmt(st, s)?);
    }
    Ok(out)
}

fn check_v3_stmt(st: &mut V3State<'_>, stmt: &Stmt) -> Result<V3Stmt, SemError> {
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
                    format!("binding '{}' shadows active binding", name),
                ));
            }
            let ann = match ty {
                Some(t) => {
                    let rt = resolve_type(t, st.struct_names)?;
                    validate_type_layout(&rt, st.structs)?;
                    if rt == ResolvedType::Scalar(ScalarType::Void) {
                        return Err(SemError::new(
                            SemErrorKind::VoidValue,
                            format!("binding '{}' cannot have type void", name),
                        ));
                    }
                    Some(rt)
                }
                None => None,
            };
            let id = st.next_id;
            match init {
                None => {
                    let fty = ann.ok_or_else(|| {
                        SemError::new(
                            SemErrorKind::TypeMismatch,
                            format!("uninitialized binding '{}' requires type", name),
                        )
                    })?;
                    st.next_id += 1;
                    st.binding_types.push((id, fty.clone()));
                    st.scopes.last_mut().expect("scope").push(V3Binding {
                        name: name.clone(),
                        id,
                        is_mut: *is_mut,
                        is_param: false,
                        ty: fty.clone(),
                    });
                    Ok(V3Stmt::Decl {
                        id,
                        is_mut: *is_mut,
                        ty: fty,
                        init: None,
                    })
                }
                Some(e) => {
                    let te = check_v3_expr(st, ann.as_ref(), e)?;
                    if te.ty() == ResolvedType::Scalar(ScalarType::Void) {
                        return Err(SemError::new(
                            SemErrorKind::VoidValue,
                            format!("binding '{}' cannot be initialized with void", name),
                        ));
                    }
                    let fty = match ann {
                        Some(t) if types_compatible(&te.ty(), &t) => t,
                        Some(t) => {
                            return Err(SemError::new(
                                SemErrorKind::TypeMismatch,
                                format!(
                                    "cannot assign {} to '{}' of type {}",
                                    te.ty().to_str_repr(),
                                    name,
                                    t.to_str_repr()
                                ),
                            ));
                        }
                        None => te.ty(),
                    };
                    validate_type_layout(&fty, st.structs)?;
                    let origins = expr_prov(st, &te);
                    st.next_id += 1;
                    st.binding_types.push((id, fty.clone()));
                    st.set_prov(id, origins);
                    st.scopes.last_mut().expect("scope").push(V3Binding {
                        name: name.clone(),
                        id,
                        is_mut: *is_mut,
                        is_param: false,
                        ty: fty.clone(),
                    });
                    init_add(&mut st.init, id);
                    Ok(V3Stmt::Decl {
                        id,
                        is_mut: *is_mut,
                        ty: fty,
                        init: Some(te),
                    })
                }
            }
        }
        Stmt::Assign { name, op, val } => {
            let b = st.lookup_binding(name).ok_or_else(|| {
                SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!("unknown binding '{}'", name),
                )
            })?;
            let already_init = st.init.contains(&b.id);
            if *op == AssignOp::Assign {
                if !b.is_mut && already_init {
                    return Err(SemError::new(
                        SemErrorKind::WriteDenied,
                        format!("cannot reassign immutable binding '{}'", name),
                    ));
                }
                let tv = check_v3_expr(st, Some(&b.ty), val)?;
                if !types_compatible(&tv.ty(), &b.ty) {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        format!(
                            "cannot assign {} to '{}' of type {}",
                            tv.ty().to_str_repr(),
                            name,
                            b.ty.to_str_repr()
                        ),
                    ));
                }
                let origins = expr_prov(st, &tv);
                st.set_prov(b.id, origins);
                init_add(&mut st.init, b.id);
                Ok(V3Stmt::Assign {
                    id: b.id,
                    op: *op,
                    val: tv,
                    ty: b.ty,
                })
            } else {
                if !b.is_mut {
                    return Err(SemError::new(
                        SemErrorKind::WriteDenied,
                        format!("compound assign on immutable binding '{}'", name),
                    ));
                }
                if st.reachable && !already_init {
                    return Err(SemError::new(
                        SemErrorKind::UninitRead,
                        format!("compound assign reads uninitialized '{}'", name),
                    ));
                }
                let tv = check_v3_expr(st, Some(&b.ty), val)?;
                if !types_compatible(&tv.ty(), &b.ty) {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        format!("invalid compound assign to '{}'", name),
                    ));
                }
                Ok(V3Stmt::Assign {
                    id: b.id,
                    op: *op,
                    val: tv,
                    ty: b.ty,
                })
            }
        }
        Stmt::AssignPlace { target, op, val } => {
            let (_, root_mut, is_init) = place_root_info(st, target)?;
            if !is_init {
                return Err(SemError::new(
                    SemErrorKind::UninitRead,
                    "place assignment on uninitialized storage",
                ));
            }
            if !root_mut {
                return Err(SemError::new(
                    SemErrorKind::WriteDenied,
                    "cannot write through immutable place or read-only slice",
                ));
            }
            let tt = check_v3_expr(st, None, target)?;
            let tty = tt.ty();
            let tv = check_v3_expr(st, Some(&tty), val)?;
            if !types_compatible(&tv.ty(), &tty) {
                return Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    format!(
                        "cannot assign {} to place of type {}",
                        tv.ty().to_str_repr(),
                        tty.to_str_repr()
                    ),
                ));
            }
            Ok(V3Stmt::AssignPlace {
                target: tt,
                op: *op,
                val: tv,
                ty: tty,
            })
        }
        Stmt::Unsafe(body) => {
            let prev = st.in_unsafe;
            st.in_unsafe = true;
            let tb = check_v3_block(st, body)?;
            st.in_unsafe = prev;
            Ok(V3Stmt::Unsafe(tb))
        }
        Stmt::Match { .. } => Err(SemError::new(
            SemErrorKind::TypeMismatch,
            "match on Result is only supported in profile 0.5 projects",
        )),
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
                let tc = check_v3_expr(st, Some(&ResolvedType::Scalar(ScalarType::Bool)), c)?;
                if tc.ty() != ResolvedType::Scalar(ScalarType::Bool) {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        "if condition must be bool",
                    ));
                }
                let tb = check_v3_block(st, b)?;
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
                    let tb = check_v3_block(st, eb)?;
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
            Ok(V3Stmt::If {
                branches: tbranches,
                else_body: teb,
            })
        }
        Stmt::While { cond, body } => {
            let base_init = st.init.clone();
            let tc = check_v3_expr(st, Some(&ResolvedType::Scalar(ScalarType::Bool)), cond)?;
            if tc.ty() != ResolvedType::Scalar(ScalarType::Bool) {
                return Err(SemError::new(
                    SemErrorKind::TypeMismatch,
                    "while condition must be bool",
                ));
            }
            let prev_loop = st.in_loop;
            st.in_loop = true;
            let tb = check_v3_block(st, body)?;
            st.in_loop = prev_loop;
            st.init = base_init;
            st.reachable = true;
            Ok(V3Stmt::While { cond: tc, body: tb })
        }
        Stmt::Break => {
            if !st.in_loop {
                return Err(SemError::new(SemErrorKind::BadControl, "break outside loop"));
            }
            st.reachable = false;
            Ok(V3Stmt::Break)
        }
        Stmt::Continue => {
            if !st.in_loop {
                return Err(SemError::new(
                    SemErrorKind::BadControl,
                    "continue outside loop",
                ));
            }
            st.reachable = false;
            Ok(V3Stmt::Continue)
        }
        Stmt::Label(name) => {
            st.merge_label_init(name);
            Ok(V3Stmt::Label(name.clone()))
        }
        Stmt::Jump(target) => {
            if !st.seen_labels.contains(target) {
                return Err(SemError::new(
                    SemErrorKind::BadJump,
                    format!("unknown jump label '{}'", target),
                ));
            }
            st.record_jump_init(target);
            st.reachable = false;
            Ok(V3Stmt::Jump(target.clone()))
        }
        Stmt::Return(None) => {
            if let Some(rt) = &st.ret_ty {
                if *rt != ResolvedType::Scalar(ScalarType::Void) {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        "bare return in non-void function",
                    ));
                }
            } else {
                st.inferred_ret = Some(ResolvedType::Scalar(ScalarType::Void));
            }
            st.reachable = false;
            Ok(V3Stmt::Return(None))
        }
        Stmt::Return(Some(e)) => {
            let te = check_v3_expr(st, st.ret_ty.as_ref(), e)?;
            if te.ty().is_borrow() {
                for orig in expr_prov(st, &te) {
                    if !st.is_param(orig) {
                        return Err(SemError::new(
                            SemErrorKind::LifetimeEscape,
                            "cannot return pointer or slice borrowing a local variable",
                        ));
                    }
                }
            }
            if let Some(rt) = &st.ret_ty {
                if !types_compatible(&te.ty(), rt) {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        format!(
                            "return type {} incompatible with {}",
                            te.ty().to_str_repr(),
                            rt.to_str_repr()
                        ),
                    ));
                }
            } else {
                st.inferred_ret = Some(te.ty());
            }
            st.reachable = false;
            Ok(V3Stmt::Return(Some(te)))
        }
        Stmt::Call { callee, args } => {
            if callee.len() == 1 && callee[0] == "store" {
                if args.len() != 2 {
                    return Err(SemError::new(
                        SemErrorKind::Length,
                        "store expects 2 arguments",
                    ));
                }
                let tp = check_v3_expr(st, None, &args[0])?;
                let (is_mut, inner) = match tp.ty() {
                    ResolvedType::Ptr { is_mut, inner } => (is_mut, *inner),
                    other => {
                        return Err(SemError::new(
                            SemErrorKind::TypeMismatch,
                            format!("store requires ptr<mut T>, got {}", other.to_str_repr()),
                        ));
                    }
                };
                if !is_mut {
                    return Err(SemError::new(
                        SemErrorKind::WriteDenied,
                        "cannot store through read-only pointer",
                    ));
                }
                let tv = check_v3_expr(st, Some(&inner), &args[1])?;
                if !types_compatible(&tv.ty(), &inner) {
                    return Err(SemError::new(
                        SemErrorKind::TypeMismatch,
                        format!(
                            "store value {} incompatible with {}",
                            tv.ty().to_str_repr(),
                            inner.to_str_repr()
                        ),
                    ));
                }
                return Ok(V3Stmt::Store { ptr: tp, val: tv });
            }
            if callee.len() == 1 {
                let name = &callee[0];
                let sig = st.lookup_sig(name).ok_or_else(|| {
                    SemError::new(
                        SemErrorKind::TypeMismatch,
                        format!("unknown function '{}'", name),
                    )
                })?;
                if args.len() != sig.params.len() {
                    return Err(SemError::new(
                        SemErrorKind::Length,
                        format!(
                            "function '{}' expects {} args, got {}",
                            name,
                            sig.params.len(),
                            args.len()
                        ),
                    ));
                }
                let mut targs = Vec::with_capacity(args.len());
                for (a, pty) in args.iter().zip(sig.params.iter()) {
                    let ta = check_v3_expr(st, Some(pty), a)?;
                    if !types_compatible(&ta.ty(), pty) {
                        return Err(SemError::new(
                            SemErrorKind::TypeMismatch,
                            format!(
                                "argument type {} incompatible with {}",
                                ta.ty().to_str_repr(),
                                pty.to_str_repr()
                            ),
                        ));
                    }
                    targs.push(ta);
                }
                return Ok(V3Stmt::CallStmt {
                    callee: name.clone(),
                    args: targs,
                });
            }
            Err(SemError::new(
                SemErrorKind::TypeMismatch,
                format!("unsupported call statement '{}'", callee.join(".")),
            ))
        }
        Stmt::Requires(_)
        | Stmt::Ensures(_)
        | Stmt::Invariant(_)
        | Stmt::Decreases(_)
        | Stmt::GhostDecl { .. } => Err(SemError::new(
            SemErrorKind::TypeMismatch,
            "spec statements not supported in v0.3 memory mode",
        )),
    }
}

fn collect_v3_labels(stmts: &[Stmt], out: &mut Vec<String>) {
    for s in stmts {
        match s {
            Stmt::Label(n) => {
                if !out.contains(n) {
                    out.push(n.clone());
                }
            }
            Stmt::If {
                branches,
                else_body,
            } => {
                for (_, b) in branches {
                    collect_v3_labels(b, out);
                }
                if let Some(eb) = else_body {
                    collect_v3_labels(eb, out);
                }
            }
            Stmt::While { body, .. } | Stmt::Unsafe(body) => collect_v3_labels(body, out),
            _ => {}
        }
    }
}

// --- CFG-based NLL Borrow & Alias Checker ---

fn place_root_id(e: &V3Expr) -> Option<BindingId> {
    match e {
        V3Expr::Var(id, _) => Some(*id),
        V3Expr::Field { base, .. } | V3Expr::Index { base, .. } => place_root_id(base),
        _ => None,
    }
}

fn collect_expr_uses(
    e: &V3Expr,
    binding_types: &[(BindingId, ResolvedType)],
    uses: &mut Vec<BindingId>,
    owner_reads: &mut Vec<BindingId>,
    temp_borrows: &mut Vec<(BindingId, bool)>,
    call_arg_groups: &mut Vec<Vec<CallArgLoan>>,
) {
    let is_borrow_var = |id: BindingId| {
        binding_types
            .iter()
            .find(|(b, _)| *b == id)
            .map_or(false, |(_, t)| t.is_borrow())
    };
    let borrow_mutability = |id: BindingId| -> Option<bool> {
        binding_types.iter().find(|(b, _)| *b == id).and_then(|(_, t)| match t {
            ResolvedType::Ptr { is_mut, .. } | ResolvedType::Slice { is_mut, .. } => Some(*is_mut),
            _ => None,
        })
    };
    match e {
        V3Expr::Var(id, ty) => {
            if !uses.contains(id) {
                uses.push(*id);
            }
            if !ty.is_borrow() && !owner_reads.contains(id) {
                owner_reads.push(*id);
            }
        }
        V3Expr::ArrayLit(es, _) => {
            for el in es {
                collect_expr_uses(el, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
            }
        }
        V3Expr::StructLit { fields, .. } => {
            for (_, v) in fields {
                collect_expr_uses(v, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
            }
        }
        V3Expr::Field { base, .. } => {
            collect_expr_uses(base, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
        }
        V3Expr::Index { base, idx, .. } => {
            collect_expr_uses(base, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
            collect_expr_uses(idx, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
        }
        V3Expr::AddrOf {
            place,
            is_mut,
            root,
            ..
        } => {
            temp_borrows.push((*root, *is_mut));
            if let V3Expr::Index { idx, .. } = place.as_ref() {
                collect_expr_uses(idx, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
            }
        }
        V3Expr::Load { ptr, .. } => {
            collect_expr_uses(ptr, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
        }
        V3Expr::Offset { ptr, delta, .. } => {
            collect_expr_uses(ptr, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
            collect_expr_uses(delta, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
        }
        V3Expr::Slice {
            start,
            count,
            is_mut,
            root,
            ..
        } => {
            if let Some(r) = root {
                temp_borrows.push((*r, *is_mut));
            }
            collect_expr_uses(start, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
            collect_expr_uses(count, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
        }
        V3Expr::Len { slice } => {
            collect_expr_uses(slice, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
        }
        V3Expr::RawAddress { ptr } => {
            if let V3Expr::Var(id, _) = ptr.as_ref() {
                if !uses.contains(id) && is_borrow_var(*id) {
                    uses.push(*id);
                }
            } else {
                collect_expr_uses(ptr, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
            }
        }
        V3Expr::Recover { addr, witness, .. } => {
            collect_expr_uses(addr, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
            collect_expr_uses(witness, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
        }
        V3Expr::UnOp(_, inner, _) | V3Expr::Cast(inner, _) => {
            collect_expr_uses(inner, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
        }
        V3Expr::BinOp(_, l, r, _, _) => {
            collect_expr_uses(l, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
            collect_expr_uses(r, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
        }
        V3Expr::Call(_, args, _) => {
            let mut group = Vec::new();
            for a in args {
                match a {
                    V3Expr::AddrOf { root, is_mut, .. } => {
                        group.push(CallArgLoan::Temp {
                            root: *root,
                            is_mut: *is_mut,
                        });
                    }
                    V3Expr::Slice {
                        root: Some(root),
                        is_mut,
                        ..
                    } => {
                        group.push(CallArgLoan::Temp {
                            root: *root,
                            is_mut: *is_mut,
                        });
                    }
                    V3Expr::Var(id, _) => {
                        if let Some(m) = borrow_mutability(*id) {
                            group.push(CallArgLoan::Holder {
                                holder: *id,
                                is_mut: m,
                            });
                        }
                    }
                    _ => {}
                }
                collect_expr_uses(a, binding_types, uses, owner_reads, temp_borrows, call_arg_groups);
            }
            if group.len() >= 2 {
                call_arg_groups.push(group);
            }
        }
        V3Expr::IntLit(_, _) | V3Expr::BoolLit(_) => {}
    }
}

fn check_borrows_fn(f: &V3Fn) -> Result<(), SemError> {
    let mut nodes: Vec<BorrowCfgNode> = Vec::new();
    let mut label_node: Vec<(String, usize)> = Vec::new();
    let mut pending_jumps: Vec<(usize, String)> = Vec::new();

    fn build_seq(
        stmts: &[V3Stmt],
        binding_types: &[(BindingId, ResolvedType)],
        nodes: &mut Vec<BorrowCfgNode>,
        label_node: &mut Vec<(String, usize)>,
        pending_jumps: &mut Vec<(usize, String)>,
        loop_break: Option<usize>,
        loop_cont: Option<usize>,
        fallthrough: Option<usize>,
    ) -> Option<usize> {
        let mut next = fallthrough;
        for s in stmts.iter().rev() {
            next = build_stmt(
                s,
                binding_types,
                nodes,
                label_node,
                pending_jumps,
                loop_break,
                loop_cont,
                next,
            );
        }
        next
    }

    #[allow(clippy::too_many_arguments)]
    fn build_stmt(
        s: &V3Stmt,
        binding_types: &[(BindingId, ResolvedType)],
        nodes: &mut Vec<BorrowCfgNode>,
        label_node: &mut Vec<(String, usize)>,
        pending_jumps: &mut Vec<(usize, String)>,
        loop_break: Option<usize>,
        loop_cont: Option<usize>,
        next: Option<usize>,
    ) -> Option<usize> {
        let mut n = BorrowCfgNode::default();
        if let Some(nx) = next {
            n.succs.push(nx);
        }
        let dst_borrow_mut = |id: BindingId| -> Option<bool> {
            binding_types.iter().find(|(b, _)| *b == id).and_then(|(_, t)| match t {
                ResolvedType::Ptr { is_mut, .. } | ResolvedType::Slice { is_mut, .. } => Some(*is_mut),
                _ => None,
            })
        };
        match s {
            V3Stmt::Decl { id, init, .. } => {
                n.defs.push(*id);
                if let Some(e) = init {
                    match e {
                        V3Expr::AddrOf {
                            is_mut, root, place, ..
                        } => {
                            n.creates_loan = Some(Loan {
                                holder: *id,
                                root: *root,
                                is_mut: *is_mut,
                            });
                            if let V3Expr::Index { idx, .. } = place.as_ref() {
                                collect_expr_uses(
                                    idx,
                                    binding_types,
                                    &mut n.uses,
                                    &mut n.owner_reads,
                                    &mut n.temp_borrows,
                                    &mut n.call_arg_groups,
                                );
                            }
                        }
                        V3Expr::Slice {
                            start,
                            count,
                            is_mut,
                            root: Some(root),
                            ..
                        } => {
                            n.creates_loan = Some(Loan {
                                holder: *id,
                                root: *root,
                                is_mut: *is_mut,
                            });
                            collect_expr_uses(
                                start,
                                binding_types,
                                &mut n.uses,
                                &mut n.owner_reads,
                                &mut n.temp_borrows,
                                &mut n.call_arg_groups,
                            );
                            collect_expr_uses(
                                count,
                                binding_types,
                                &mut n.uses,
                                &mut n.owner_reads,
                                &mut n.temp_borrows,
                                &mut n.call_arg_groups,
                            );
                        }
                        V3Expr::Var(src_id, src_ty) if src_ty.is_borrow() => {
                            if let Some(dst_mut) = dst_borrow_mut(*id) {
                                n.copy_loan = Some(LoanCopy {
                                    dst: *id,
                                    src: *src_id,
                                    dst_is_mut: dst_mut,
                                });
                            }
                            if !n.uses.contains(src_id) {
                                n.uses.push(*src_id);
                            }
                        }
                        V3Expr::Offset { ptr, delta, .. } => {
                            if let V3Expr::Var(src_id, src_ty) = ptr.as_ref() {
                                if src_ty.is_borrow() {
                                    if let Some(dst_mut) = dst_borrow_mut(*id) {
                                        n.copy_loan = Some(LoanCopy {
                                            dst: *id,
                                            src: *src_id,
                                            dst_is_mut: dst_mut,
                                        });
                                    }
                                }
                            }
                            collect_expr_uses(
                                ptr,
                                binding_types,
                                &mut n.uses,
                                &mut n.owner_reads,
                                &mut n.temp_borrows,
                                &mut n.call_arg_groups,
                            );
                            collect_expr_uses(
                                delta,
                                binding_types,
                                &mut n.uses,
                                &mut n.owner_reads,
                                &mut n.temp_borrows,
                                &mut n.call_arg_groups,
                            );
                        }
                        other => collect_expr_uses(
                            other,
                            binding_types,
                            &mut n.uses,
                            &mut n.owner_reads,
                            &mut n.temp_borrows,
                            &mut n.call_arg_groups,
                        ),
                    }
                }
                let idx = nodes.len();
                nodes.push(n);
                Some(idx)
            }
            V3Stmt::Assign { id, val, .. } => {
                n.defs.push(*id);
                n.owner_writes.push(*id);
                match val {
                    V3Expr::AddrOf {
                        is_mut, root, place, ..
                    } => {
                        n.creates_loan = Some(Loan {
                            holder: *id,
                            root: *root,
                            is_mut: *is_mut,
                        });
                        if let V3Expr::Index { idx, .. } = place.as_ref() {
                            collect_expr_uses(
                                idx,
                                binding_types,
                                &mut n.uses,
                                &mut n.owner_reads,
                                &mut n.temp_borrows,
                                &mut n.call_arg_groups,
                            );
                        }
                    }
                    V3Expr::Var(src_id, src_ty) if src_ty.is_borrow() => {
                        if let Some(dst_mut) = dst_borrow_mut(*id) {
                            n.copy_loan = Some(LoanCopy {
                                dst: *id,
                                src: *src_id,
                                dst_is_mut: dst_mut,
                            });
                        }
                        if !n.uses.contains(src_id) {
                            n.uses.push(*src_id);
                        }
                    }
                    other => collect_expr_uses(
                        other,
                        binding_types,
                        &mut n.uses,
                        &mut n.owner_reads,
                        &mut n.temp_borrows,
                        &mut n.call_arg_groups,
                    ),
                }
                let idx = nodes.len();
                nodes.push(n);
                Some(idx)
            }
            V3Stmt::AssignPlace { target, val, .. } => {
                if let Some(root) = place_root_id(target) {
                    let is_slice = binding_types
                        .iter()
                        .find(|(b, _)| *b == root)
                        .map_or(false, |(_, t)| t.is_slice());
                    if is_slice {
                        if !n.uses.contains(&root) {
                            n.uses.push(root);
                        }
                    } else {
                        n.owner_writes.push(root);
                    }
                }
                if let V3Expr::Index { idx, .. } = target {
                    collect_expr_uses(
                        idx,
                        binding_types,
                        &mut n.uses,
                        &mut n.owner_reads,
                        &mut n.temp_borrows,
                        &mut n.call_arg_groups,
                    );
                }
                collect_expr_uses(
                    val,
                    binding_types,
                    &mut n.uses,
                    &mut n.owner_reads,
                    &mut n.temp_borrows,
                    &mut n.call_arg_groups,
                );
                let idx = nodes.len();
                nodes.push(n);
                Some(idx)
            }
            V3Stmt::Store { ptr, val } => {
                collect_expr_uses(
                    ptr,
                    binding_types,
                    &mut n.uses,
                    &mut n.owner_reads,
                    &mut n.temp_borrows,
                    &mut n.call_arg_groups,
                );
                collect_expr_uses(
                    val,
                    binding_types,
                    &mut n.uses,
                    &mut n.owner_reads,
                    &mut n.temp_borrows,
                    &mut n.call_arg_groups,
                );
                let idx = nodes.len();
                nodes.push(n);
                Some(idx)
            }
            V3Stmt::CallStmt { args, .. } => {
                let mut group = Vec::new();
                for a in args {
                    match a {
                        V3Expr::AddrOf { root, is_mut, .. } => {
                            group.push(CallArgLoan::Temp {
                                root: *root,
                                is_mut: *is_mut,
                            });
                        }
                        V3Expr::Slice {
                            root: Some(root),
                            is_mut,
                            ..
                        } => {
                            group.push(CallArgLoan::Temp {
                                root: *root,
                                is_mut: *is_mut,
                            });
                        }
                        V3Expr::Var(id, ty) if ty.is_borrow() => {
                            let is_mut = matches!(
                                ty,
                                ResolvedType::Ptr { is_mut: true, .. }
                                    | ResolvedType::Slice { is_mut: true, .. }
                            );
                            group.push(CallArgLoan::Holder {
                                holder: *id,
                                is_mut,
                            });
                        }
                        _ => {}
                    }
                    collect_expr_uses(
                        a,
                        binding_types,
                        &mut n.uses,
                        &mut n.owner_reads,
                        &mut n.temp_borrows,
                        &mut n.call_arg_groups,
                    );
                }
                if group.len() >= 2 {
                    n.call_arg_groups.push(group);
                }
                let idx = nodes.len();
                nodes.push(n);
                Some(idx)
            }
            V3Stmt::Return(Some(e)) => {
                n.succs.clear();
                collect_expr_uses(
                    e,
                    binding_types,
                    &mut n.uses,
                    &mut n.owner_reads,
                    &mut n.temp_borrows,
                    &mut n.call_arg_groups,
                );
                let idx = nodes.len();
                nodes.push(n);
                Some(idx)
            }
            V3Stmt::Return(None) => {
                n.succs.clear();
                let idx = nodes.len();
                nodes.push(n);
                Some(idx)
            }
            V3Stmt::Break => {
                n.succs.clear();
                if let Some(b) = loop_break {
                    n.succs.push(b);
                }
                let idx = nodes.len();
                nodes.push(n);
                Some(idx)
            }
            V3Stmt::Continue => {
                n.succs.clear();
                if let Some(c) = loop_cont {
                    n.succs.push(c);
                }
                let idx = nodes.len();
                nodes.push(n);
                Some(idx)
            }
            V3Stmt::Label(name) => {
                let idx = nodes.len();
                nodes.push(n);
                label_node.push((name.clone(), idx));
                Some(idx)
            }
            V3Stmt::Jump(target) => {
                n.succs.clear();
                let idx = nodes.len();
                nodes.push(n);
                pending_jumps.push((idx, target.clone()));
                Some(idx)
            }
            V3Stmt::Unsafe(body) => build_seq(
                body,
                binding_types,
                nodes,
                label_node,
                pending_jumps,
                loop_break,
                loop_cont,
                next,
            ),
            V3Stmt::If {
                branches,
                else_body,
            } => {
                let mut head = next;
                if let Some(eb) = else_body {
                    head = build_seq(
                        eb,
                        binding_types,
                        nodes,
                        label_node,
                        pending_jumps,
                        loop_break,
                        loop_cont,
                        next,
                    );
                }
                for (c, b) in branches.iter().rev() {
                    let b_entry = build_seq(
                        b,
                        binding_types,
                        nodes,
                        label_node,
                        pending_jumps,
                        loop_break,
                        loop_cont,
                        next,
                    );
                    let mut cn = BorrowCfgNode::default();
                    collect_expr_uses(
                        c,
                        binding_types,
                        &mut cn.uses,
                        &mut cn.owner_reads,
                        &mut cn.temp_borrows,
                        &mut cn.call_arg_groups,
                    );
                    if let Some(be) = b_entry {
                        cn.succs.push(be);
                    }
                    if let Some(alt) = head {
                        if !cn.succs.contains(&alt) {
                            cn.succs.push(alt);
                        }
                    }
                    let cidx = nodes.len();
                    nodes.push(cn);
                    head = Some(cidx);
                }
                head
            }
            V3Stmt::While { cond, body } => {
                let hdr_idx = nodes.len();
                nodes.push(BorrowCfgNode::default());
                let body_entry = build_seq(
                    body,
                    binding_types,
                    nodes,
                    label_node,
                    pending_jumps,
                    next,
                    Some(hdr_idx),
                    Some(hdr_idx),
                );
                let mut hn = BorrowCfgNode::default();
                collect_expr_uses(
                    cond,
                    binding_types,
                    &mut hn.uses,
                    &mut hn.owner_reads,
                    &mut hn.temp_borrows,
                    &mut hn.call_arg_groups,
                );
                if let Some(be) = body_entry {
                    hn.succs.push(be);
                }
                if let Some(nx) = next {
                    if !hn.succs.contains(&nx) {
                        hn.succs.push(nx);
                    }
                }
                nodes[hdr_idx] = hn;
                Some(hdr_idx)
            }
        }
    }

    let entry = build_seq(
        &f.body,
        &f.binding_types,
        &mut nodes,
        &mut label_node,
        &mut pending_jumps,
        None,
        None,
        None,
    );
    for (from, target) in pending_jumps {
        if let Some((_, to)) = label_node.iter().find(|(n, _)| n == &target) {
            nodes[from].succs.push(*to);
        }
    }

    let cfg = BorrowCfg {
        entry,
        nodes,
        param_ids: f.params.iter().map(|(id, _)| *id).collect(),
    };
    check_borrow_cfg(&cfg)
}

fn check_v3_fn(
    sigs: &[V3FnSig],
    structs: &[StructLayout],
    struct_names: &[String],
    f: &FnDecl,
) -> Result<V3Fn, SemError> {
    let f_ret_ty = match &f.ret_ty {
        Some(t) => {
            let rt = resolve_type(t, struct_names)?;
            validate_type_layout(&rt, structs)?;
            Some(rt)
        }
        None => None,
    };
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
    let mut binding_types = Vec::new();
    for p in &f.params {
        let pty = resolve_type(&p.ty, struct_names)?;
        validate_type_layout(&pty, structs)?;
        if pty == ResolvedType::Scalar(ScalarType::Void) {
            return Err(SemError::new(
                SemErrorKind::VoidValue,
                format!("parameter '{}' cannot have type void", p.name),
            ));
        }
        if param_scope.iter().any(|b: &V3Binding| b.name == p.name) {
            return Err(SemError::new(
                SemErrorKind::Shadow,
                format!("duplicate parameter '{}'", p.name),
            ));
        }
        param_scope.push(V3Binding {
            name: p.name.clone(),
            id: next_id,
            is_mut: false,
            is_param: true,
            ty: pty.clone(),
        });
        binding_types.push((next_id, pty.clone()));
        init.push(next_id);
        tparams.push((next_id, pty));
        param_names.push((next_id, p.name.clone()));
        next_id += 1;
    }
    let mut seen_labels = Vec::new();
    collect_v3_labels(&f.body, &mut seen_labels);
    let mut st = V3State {
        next_id,
        scopes: vec![param_scope],
        binding_types,
        prov: tparams
            .iter()
            .filter(|(_, t)| t.is_borrow())
            .map(|(id, _)| (*id, vec![*id]))
            .collect(),
        init,
        reachable: true,
        in_loop: false,
        in_unsafe: false,
        ret_ty: f_ret_ty.clone(),
        inferred_ret: f_ret_ty.clone(),
        labels_in: Vec::new(),
        seen_labels,
        structs,
        struct_names,
        sigs,
    };
    let tbody = check_v3_stmts(&mut st, &f.body)?;
    let ret_ty = f_ret_ty
        .or(st.inferred_ret)
        .unwrap_or(ResolvedType::Scalar(ScalarType::Void));
    if ret_ty != ResolvedType::Scalar(ScalarType::Void) && st.reachable {
        return Err(SemError::new(
            SemErrorKind::MissingReturn,
            format!(
                "function '{}' with return type {} can fall off the end",
                f.name,
                ret_ty.to_str_repr()
            ),
        ));
    }
    let vf = V3Fn {
        is_pub: f.is_pub,
        name: f.name.clone(),
        params: tparams,
        param_names,
        ret_ty,
        binding_types: st.binding_types,
        body: tbody,
    };
    check_borrows_fn(&vf)?;
    Ok(vf)
}

pub fn check_v3_module(m: &Module) -> Result<TypedModule, SemError> {
    let mut struct_decls = Vec::new();
    let mut fn_decls = Vec::new();
    let mut consts: Vec<TypedConst> = Vec::new();
    for item in &m.items {
        match item {
            Item::Struct(s) => struct_decls.push(s),
            Item::Import(_) | Item::Static(_) | Item::ExternFn(_) => {}
            Item::Fn(f) => {
                if fn_decls.iter().any(|e: &&FnDecl| e.name == f.name) {
                    return Err(SemError::new(
                        SemErrorKind::Duplicate,
                        format!("duplicate function '{}'", f.name),
                    ));
                }
                fn_decls.push(f);
            }
            Item::Const(c) => {
                if consts.iter().any(|e| e.name == c.name) {
                    return Err(SemError::new(
                        SemErrorKind::Duplicate,
                        format!("duplicate constant '{}'", c.name),
                    ));
                }
                let ty = c
                    .ty
                    .as_ref()
                    .and_then(|t| t.as_scalar())
                    .unwrap_or(ScalarType::I64);
                consts.push(TypedConst {
                    name: c.name.clone(),
                    ty,
                    val: crate::check::TypedExpr::IntLit(ty, 0),
                });
            }
        }
    }

    let structs = resolve_structs(&struct_decls)?;
    let struct_names: Vec<String> = structs.iter().map(|s| s.name.clone()).collect();

    let mut sigs = Vec::with_capacity(fn_decls.len());
    for f in &fn_decls {
        if f.is_pub && f.ret_ty.is_none() {
            return Err(SemError::new(
                SemErrorKind::PubRet,
                format!("public function '{}' requires explicit return type", f.name),
            ));
        }
        let mut params = Vec::with_capacity(f.params.len());
        for p in &f.params {
            let rt = resolve_type(&p.ty, &struct_names)?;
            validate_type_layout(&rt, &structs)?;
            params.push(rt);
        }
        let ret_ty = match &f.ret_ty {
            Some(t) => {
                let rt = resolve_type(t, &struct_names)?;
                validate_type_layout(&rt, &structs)?;
                Some(rt)
            }
            None => None,
        };
        sigs.push(V3FnSig {
            name: f.name.clone(),
            params,
            ret_ty,
        });
    }

    let mut checked: Vec<Option<V3Fn>> = (0..fn_decls.len()).map(|_| None).collect();
    loop {
        let mut progress = false;
        let mut remaining = 0usize;
        let mut first_unresolved: Option<SemError> = None;
        for i in 0..fn_decls.len() {
            if checked[i].is_some() {
                continue;
            }
            remaining += 1;
            match check_v3_fn(&sigs, &structs, &struct_names, fn_decls[i]) {
                Ok(vf) => {
                    sigs[i].ret_ty = Some(vf.ret_ty.clone());
                    checked[i] = Some(vf);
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
                SemError::new(SemErrorKind::UnresolvedReturn, "unresolved return type")
            }));
        }
    }

    let v3_fns: Vec<V3Fn> = checked.into_iter().flatten().collect();
    Ok(TypedModule {
        consts,
        fns: Vec::new(),
        structs,
        v3_fns,
    })
}
