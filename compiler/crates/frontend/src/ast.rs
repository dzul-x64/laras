use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalarType {
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    Bool,
    Void,
}

impl ScalarType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::I8 => "i8",
            Self::I16 => "i16",
            Self::I32 => "i32",
            Self::I64 => "i64",
            Self::U8 => "u8",
            Self::U16 => "u16",
            Self::U32 => "u32",
            Self::U64 => "u64",
            Self::Bool => "bool",
            Self::Void => "void",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "i8" => Some(Self::I8),
            "i16" => Some(Self::I16),
            "i32" => Some(Self::I32),
            "i64" => Some(Self::I64),
            "u8" => Some(Self::U8),
            "u16" => Some(Self::U16),
            "u32" => Some(Self::U32),
            "u64" => Some(Self::U64),
            "bool" => Some(Self::Bool),
            "void" => Some(Self::Void),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnOp {
    Neg,
    BitNot,
    LogNot,
}

impl UnOp {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Neg => "-",
            Self::BitNot => "~",
            Self::LogNot => "not",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinOp {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    BitOr,
    BitXor,
    BitAnd,
    Shl,
    Shr,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

impl BinOp {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Or => "or",
            Self::And => "and",
            Self::Eq => "==",
            Self::Ne => "!=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::BitOr => "|",
            Self::BitXor => "^",
            Self::BitAnd => "&",
            Self::Shl => "<<",
            Self::Shr => ">>",
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Rem => "%",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignOp {
    Assign,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
    RemAssign,
    BitAndAssign,
    BitOrAssign,
    BitXorAssign,
    ShlAssign,
    ShrAssign,
}

impl AssignOp {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Assign => "=",
            Self::AddAssign => "+=",
            Self::SubAssign => "-=",
            Self::MulAssign => "*=",
            Self::DivAssign => "/=",
            Self::RemAssign => "%=",
            Self::BitAndAssign => "&=",
            Self::BitOrAssign => "|=",
            Self::BitXorAssign => "^=",
            Self::ShlAssign => "<<=",
            Self::ShrAssign => ">>=",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "=" => Some(Self::Assign),
            "+=" => Some(Self::AddAssign),
            "-=" => Some(Self::SubAssign),
            "*=" => Some(Self::MulAssign),
            "/=" => Some(Self::DivAssign),
            "%=" => Some(Self::RemAssign),
            "&=" => Some(Self::BitAndAssign),
            "|=" => Some(Self::BitOrAssign),
            "^=" => Some(Self::BitXorAssign),
            "<<=" => Some(Self::ShlAssign),
            ">>=" => Some(Self::ShrAssign),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Expr {
    IntLit(u128),
    BoolLit(bool),
    Var(String),
    UnOp(UnOp, alloc::boxed::Box<Expr>),
    BinOp(BinOp, alloc::boxed::Box<Expr>, alloc::boxed::Box<Expr>),
    Cast(alloc::boxed::Box<Expr>, ScalarType),
    Call(Vec<String>, Vec<Expr>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub ty: ScalarType,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stmt {
    Decl {
        is_mut: bool,
        name: String,
        ty: Option<ScalarType>,
        init: Option<Expr>,
    },
    Assign {
        name: String,
        op: AssignOp,
        val: Expr,
    },
    If {
        branches: Vec<(Expr, Vec<Stmt>)>,
        else_body: Option<Vec<Stmt>>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    Break,
    Continue,
    Return(Option<Expr>),
    Label(String),
    Jump(String),
    Call {
        callee: Vec<String>,
        args: Vec<Expr>,
    },
    Requires(Expr),
    Ensures(Expr),
    Invariant(Expr),
    Decreases(Expr),
    GhostDecl {
        name: String,
        ty: Option<ScalarType>,
        init: Expr,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FnDecl {
    pub is_pub: bool,
    pub name: String,
    pub params: Vec<Param>,
    pub ret_ty: Option<ScalarType>,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConstDecl {
    pub name: String,
    pub ty: Option<ScalarType>,
    pub val: Expr,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Const(ConstDecl),
    Fn(FnDecl),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    pub items: Vec<Item>,
}

pub fn is_keyword(s: &str) -> bool {
    matches!(
        s,
        "const"
            | "pub"
            | "fn"
            | "mut"
            | "if"
            | "else"
            | "while"
            | "break"
            | "continue"
            | "return"
            | "jump"
            | "and"
            | "or"
            | "not"
            | "as"
            | "true"
            | "false"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "bool"
            | "void"
    )
}

fn opt_ty_str(ty: Option<ScalarType>) -> &'static str {
    match ty {
        None => "_",
        Some(t) => t.as_str(),
    }
}

pub fn expr_fingerprint(e: &Expr) -> String {
    match e {
        Expr::IntLit(n) => format!("(int {})", n),
        Expr::BoolLit(true) => String::from("(bool true)"),
        Expr::BoolLit(false) => String::from("(bool false)"),
        Expr::Var(name) => format!("(var {})", name),
        Expr::UnOp(op, a) => format!("(un {} {})", op.as_str(), expr_fingerprint(a)),
        Expr::BinOp(op, l, r) => format!(
            "(bin {} {} {})",
            op.as_str(),
            expr_fingerprint(l),
            expr_fingerprint(r)
        ),
        Expr::Cast(a, ty) => format!("(cast {} {})", expr_fingerprint(a), ty.as_str()),
        Expr::Call(callee, args) => {
            let cs = callee.join(".");
            if args.is_empty() {
                format!("(call {})", cs)
            } else {
                let as_: Vec<String> = args.iter().map(expr_fingerprint).collect();
                format!("(call {} {})", cs, as_.join(" "))
            }
        }
    }
}

fn block_fingerprint(stmts: &[Stmt]) -> String {
    let parts: Vec<String> = stmts.iter().map(stmt_fingerprint).collect();
    parts.join(" ")
}

fn stmt_fingerprint(s: &Stmt) -> String {
    match s {
        Stmt::Decl {
            is_mut,
            name,
            ty,
            init,
        } => {
            let m = if *is_mut { "mut" } else { "imm" };
            let iv = match init {
                None => String::from("_"),
                Some(e) => expr_fingerprint(e),
            };
            format!("(decl {} {} {} {})", m, name, opt_ty_str(*ty), iv)
        }
        Stmt::Assign { name, op, val } => {
            format!("(assign {} {} {})", op.as_str(), name, expr_fingerprint(val))
        }
        Stmt::If {
            branches,
            else_body,
        } => {
            let bs: Vec<String> = branches
                .iter()
                .map(|(c, b)| format!("(branch {} [{}])", expr_fingerprint(c), block_fingerprint(b)))
                .collect();
            let eb = match else_body {
                None => String::from("_"),
                Some(b) => format!("[{}]", block_fingerprint(b)),
            };
            format!("(if [{}] {})", bs.join(" "), eb)
        }
        Stmt::While { cond, body } => {
            format!(
                "(while {} [{}])",
                expr_fingerprint(cond),
                block_fingerprint(body)
            )
        }
        Stmt::Break => String::from("(break)"),
        Stmt::Continue => String::from("(continue)"),
        Stmt::Return(None) => String::from("(return _)"),
        Stmt::Return(Some(e)) => format!("(return {})", expr_fingerprint(e)),
        Stmt::Label(name) => format!("(label {})", name),
        Stmt::Jump(target) => format!("(jump {})", target),
        Stmt::Call { callee, args } => {
            let cs = callee.join(".");
            if args.is_empty() {
                format!("(callstmt {})", cs)
            } else {
                let as_: Vec<String> = args.iter().map(expr_fingerprint).collect();
                format!("(callstmt {} {})", cs, as_.join(" "))
            }
        }
        Stmt::Requires(e) => format!("(requires {})", expr_fingerprint(e)),
        Stmt::Ensures(e) => format!("(ensures {})", expr_fingerprint(e)),
        Stmt::Invariant(e) => format!("(invariant {})", expr_fingerprint(e)),
        Stmt::Decreases(e) => format!("(decreases {})", expr_fingerprint(e)),
        Stmt::GhostDecl { name, ty, init } => {
            format!("(ghost {} {} {})", name, opt_ty_str(*ty), expr_fingerprint(init))
        }
    }
}

fn item_fingerprint(item: &Item) -> String {
    match item {
        Item::Const(c) => format!(
            "(const {} {} {})",
            c.name,
            opt_ty_str(c.ty),
            expr_fingerprint(&c.val)
        ),
        Item::Fn(f) => {
            let p = if f.is_pub { "pub" } else { "priv" };
            let ps: Vec<String> = f
                .params
                .iter()
                .map(|pr| format!("{}:{}", pr.name, pr.ty.as_str()))
                .collect();
            format!(
                "(fn {} {} [{}] {} [{}])",
                p,
                f.name,
                ps.join(" "),
                opt_ty_str(f.ret_ty),
                block_fingerprint(&f.body)
            )
        }
    }
}

/// Canonical AST fingerprint matching `formal/Source/Syntax.lean:moduleFingerprint`.
pub fn module_fingerprint(m: &Module) -> String {
    let items: Vec<String> = m.items.iter().map(item_fingerprint).collect();
    format!("(module {})", items.join(" "))
}
