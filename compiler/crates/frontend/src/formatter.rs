use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ast::{Expr, Item, Module, Stmt, UnOp};

fn indent(level: usize) -> String {
    let mut s = String::with_capacity(level * 4);
    for _ in 0..(level * 4) {
        s.push(' ');
    }
    s
}

fn format_expr_atom(e: &Expr) -> String {
    match e {
        Expr::IntLit(n) => format!("{}", n),
        Expr::BoolLit(true) => String::from("true"),
        Expr::BoolLit(false) => String::from("false"),
        Expr::Var(name) => name.clone(),
        Expr::Call(callee, args) => {
            let as_: Vec<String> = args.iter().map(format_expr).collect();
            format!("{}({})", callee.join("."), as_.join(", "))
        }
        other => format!("({})", format_expr(other)),
    }
}

pub fn format_expr(e: &Expr) -> String {
    match e {
        Expr::IntLit(n) => format!("{}", n),
        Expr::BoolLit(true) => String::from("true"),
        Expr::BoolLit(false) => String::from("false"),
        Expr::Var(name) => name.clone(),
        Expr::ArrayLit(elems) => {
            let es: Vec<String> = elems.iter().map(format_expr).collect();
            format!("[{}]", es.join(", "))
        }
        Expr::StructLit { name, fields } => {
            let fs: Vec<String> = fields
                .iter()
                .map(|(k, v)| format!("{}={}", k, format_expr(v)))
                .collect();
            format!("{}({})", name, fs.join(", "))
        }
        Expr::Field(base, field) => format!("{}.{}", format_expr_atom(base), field),
        Expr::Index(base, idx) => format!("{}[{}]", format_expr_atom(base), format_expr(idx)),
        Expr::SizeOf(t) => format!("size_of({})", t.to_str_repr()),
        Expr::AlignOf(t) => format!("align_of({})", t.to_str_repr()),
        Expr::OffsetOf(t, f) => format!("offset_of({}, {})", t.to_str_repr(), f),
        Expr::UnOp(UnOp::Neg, a) => format!("-{}", format_expr_atom(a)),
        Expr::UnOp(UnOp::BitNot, a) => format!("~{}", format_expr_atom(a)),
        Expr::UnOp(UnOp::LogNot, a) => format!("not {}", format_expr_atom(a)),
        Expr::BinOp(op, l, r) => format!("{} {} {}", format_expr_atom(l), op.as_str(), format_expr_atom(r)),
        Expr::Cast(a, ty) => format!("{} as {}", format_expr_atom(a), ty.as_str()),
        Expr::Call(callee, args) => {
            let as_: Vec<String> = args.iter().map(format_expr).collect();
            format!("{}({})", callee.join("."), as_.join(", "))
        }
    }
}

fn format_block(level: usize, stmts: &[Stmt], out: &mut String) {
    for s in stmts {
        format_stmt(level, s, out);
    }
}

fn format_stmt(level: usize, s: &Stmt, out: &mut String) {
    let ind = indent(level);
    match s {
        Stmt::Decl {
            is_mut,
            name,
            ty,
            init,
        } => {
            out.push_str(&ind);
            if *is_mut {
                out.push_str("mut ");
            }
            out.push_str(name);
            if let Some(t) = ty {
                out.push_str(": ");
                out.push_str(&t.to_str_repr());
            }
            if let Some(e) = init {
                out.push_str(" := ");
                out.push_str(&format_expr(e));
            }
            out.push('\n');
        }
        Stmt::Assign { name, op, val } => {
            out.push_str(&ind);
            out.push_str(name);
            out.push(' ');
            out.push_str(op.as_str());
            out.push(' ');
            out.push_str(&format_expr(val));
            out.push('\n');
        }
        Stmt::AssignPlace { target, op, val } => {
            out.push_str(&ind);
            out.push_str(&format_expr(target));
            out.push(' ');
            out.push_str(op.as_str());
            out.push(' ');
            out.push_str(&format_expr(val));
            out.push('\n');
        }
        Stmt::Unsafe(body) => {
            out.push_str(&ind);
            out.push_str("unsafe:\n");
            format_block(level + 1, body, out);
        }
        Stmt::Match {
            scrutinee,
            ok_arm,
            err_arm,
        } => {
            out.push_str(&ind);
            out.push_str("match ");
            out.push_str(&format_expr(scrutinee));
            out.push_str(":\n");
            let arm_ind = "    ".repeat(level + 1);
            if let Some((b, body)) = ok_arm {
                out.push_str(&arm_ind);
                out.push_str("ok(");
                out.push_str(b);
                out.push_str("):\n");
                format_block(level + 2, body, out);
            }
            if let Some((b, body)) = err_arm {
                out.push_str(&arm_ind);
                out.push_str("err(");
                out.push_str(b);
                out.push_str("):\n");
                format_block(level + 2, body, out);
            }
        }
        Stmt::If {
            branches,
            else_body,
        } => {
            for (i, (c, b)) in branches.iter().enumerate() {
                out.push_str(&ind);
                if i == 0 {
                    out.push_str("if ");
                } else {
                    out.push_str("else if ");
                }
                out.push_str(&format_expr(c));
                out.push_str(":\n");
                format_block(level + 1, b, out);
            }
            if let Some(eb) = else_body {
                out.push_str(&ind);
                out.push_str("else:\n");
                format_block(level + 1, eb, out);
            }
        }
        Stmt::While { cond, body } => {
            out.push_str(&ind);
            out.push_str("while ");
            out.push_str(&format_expr(cond));
            out.push_str(":\n");
            format_block(level + 1, body, out);
        }
        Stmt::Break => {
            out.push_str(&ind);
            out.push_str("break\n");
        }
        Stmt::Continue => {
            out.push_str(&ind);
            out.push_str("continue\n");
        }
        Stmt::Return(None) => {
            out.push_str(&ind);
            out.push_str("return\n");
        }
        Stmt::Return(Some(e)) => {
            out.push_str(&ind);
            out.push_str("return ");
            out.push_str(&format_expr(e));
            out.push('\n');
        }
        Stmt::Label(name) => {
            out.push_str(&ind);
            out.push_str(name);
            out.push_str(":\n");
        }
        Stmt::Jump(target) => {
            out.push_str(&ind);
            out.push_str("jump ");
            out.push_str(target);
            out.push('\n');
        }
        Stmt::Call { callee, args } => {
            let as_: Vec<String> = args.iter().map(format_expr).collect();
            out.push_str(&ind);
            out.push_str(&callee.join("."));
            out.push('(');
            out.push_str(&as_.join(", "));
            out.push_str(")\n");
        }
        Stmt::Requires(e) => {
            out.push_str(&ind);
            out.push_str("requires ");
            out.push_str(&format_expr(e));
            out.push('\n');
        }
        Stmt::Ensures(e) => {
            out.push_str(&ind);
            out.push_str("ensures ");
            out.push_str(&format_expr(e));
            out.push('\n');
        }
        Stmt::Invariant(e) => {
            out.push_str(&ind);
            out.push_str("invariant ");
            out.push_str(&format_expr(e));
            out.push('\n');
        }
        Stmt::Decreases(e) => {
            out.push_str(&ind);
            out.push_str("decreases ");
            out.push_str(&format_expr(e));
            out.push('\n');
        }
        Stmt::GhostDecl { name, ty, init } => {
            out.push_str(&ind);
            out.push_str("ghost ");
            out.push_str(name);
            if let Some(t) = ty {
                out.push_str(": ");
                out.push_str(&t.to_str_repr());
            }
            out.push_str(" := ");
            out.push_str(&format_expr(init));
            out.push('\n');
        }
    }
}

/// Canonical formatter matching `formal/Source/Format.lean:formatModule`.
pub fn format_module(m: &Module) -> String {
    let mut out = String::new();
    for (i, item) in m.items.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        match item {
            Item::Import(path) => {
                out.push_str("import ");
                out.push_str(&path.join("."));
                out.push('\n');
            }
            Item::Static(s) => {
                if s.is_pub {
                    out.push_str("pub ");
                }
                out.push_str("static ");
                if s.is_mut {
                    out.push_str("mut ");
                }
                out.push_str(&s.name);
                out.push_str(": ");
                out.push_str(&s.ty.to_str_repr());
                out.push_str(" = ");
                out.push_str(&format_expr(&s.init));
                out.push('\n');
            }
            Item::ExternFn(e) => {
                out.push_str("extern \"");
                out.push_str(&e.abi);
                out.push_str("\" fn ");
                out.push_str(&e.name);
                out.push('(');
                let ps: Vec<String> = e
                    .params
                    .iter()
                    .map(|p| format!("{}: {}", p.name, p.ty.to_str_repr()))
                    .collect();
                out.push_str(&ps.join(", "));
                out.push_str(") -> ");
                out.push_str(&e.ret_ty.to_str_repr());
                out.push('\n');
            }
            Item::Struct(s) => {
                out.push_str("struct ");
                out.push_str(&s.name);
                out.push_str(":\n");
                for (fn_name, fty) in &s.fields {
                    out.push_str("    ");
                    out.push_str(fn_name);
                    out.push_str(": ");
                    out.push_str(&fty.to_str_repr());
                    out.push('\n');
                }
            }
            Item::Const(c) => {
                out.push_str("const ");
                out.push_str(&c.name);
                if let Some(t) = &c.ty {
                    out.push_str(": ");
                    out.push_str(&t.to_str_repr());
                }
                out.push_str(" = ");
                out.push_str(&format_expr(&c.val));
                out.push('\n');
            }
            Item::Fn(f) => {
                if f.is_pub {
                    out.push_str("pub ");
                }
                out.push_str("fn ");
                out.push_str(&f.name);
                out.push('(');
                let ps: Vec<String> = f
                    .params
                    .iter()
                    .map(|p| format!("{}: {}", p.name, p.ty.to_str_repr()))
                    .collect();
                out.push_str(&ps.join(", "));
                out.push(')');
                if let Some(rt) = &f.ret_ty {
                    out.push_str(" -> ");
                    out.push_str(&rt.to_str_repr());
                }
                out.push_str(":\n");
                format_block(1, &f.body, &mut out);
            }
        }
    }
    out
}
