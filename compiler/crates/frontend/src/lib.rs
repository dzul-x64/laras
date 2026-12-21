//! Human-Oriented Verified Assembly — M01 Frontend (`no_std` + `alloc`).
//! Zero external dependencies (SES LSS-09).
#![no_std]

extern crate alloc;

pub mod ast;
pub mod formatter;
pub mod lexer;
pub mod parser;
pub mod span;

pub use ast::{
    AssignOp, BinOp, ConstDecl, Expr, FnDecl, Item, Module, Param, ScalarType, Stmt, StructDecl,
    Type, UnOp,
};
pub use formatter::format_module;
pub use lexer::{lex, Comment, Token, TokenKind};
pub use parser::parse_source;
pub use span::{Diagnostic, FailureClass, Span};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::module_fingerprint;
    use alloc::vec;

    #[test]
    fn spans_and_comments_preserved() {
        let src = "# header\nfn f():\n    # indented comment\n    x := 42  # inline\n    return x\n";
        let lexed = lex(src).expect("lex ok");
        assert_eq!(lexed.comments.len(), 3);
        assert_eq!(lexed.comments[0].line, 1);
        assert_eq!(lexed.comments[0].col, 1);
        assert_eq!(lexed.comments[0].text, "# header");
        assert_eq!(lexed.comments[1].line, 3);
        assert_eq!(lexed.comments[1].col, 5);
        assert_eq!(lexed.comments[2].line, 4);
        assert_eq!(lexed.comments[2].col, 14);
        assert_eq!(lexed.comments[2].text, "# inline");

        // Verify token span of `fn` on line 2, col 1
        assert_eq!(lexed.tokens[0].span, Span::new(9, 11, 2, 1));
    }

    #[test]
    fn diagnostic_has_exact_span_for_tab_indent() {
        let src = "fn f():\n\treturn 1\n";
        let err = parse_source(src).expect_err("tab must reject");
        assert_eq!(err.class, FailureClass::LexIndent);
        assert_eq!(err.span.line, 2);
        assert_eq!(err.span.col, 1);
    }

    #[test]
    fn label_vs_uninitialized_decl_disambiguated() {
        let src = "fn f():\n    x: u32\n    done:\n    return\n";
        let m = parse_source(src).expect("parse ok");
        assert_eq!(
            module_fingerprint(&m),
            "(module (fn priv f [] _ [(decl imm x u32 _) (label done) (return _)]))"
        );
    }

    #[test]
    fn formatter_roundtrip_and_idempotence() {
        let src = "pub   fn  add( a:u32 , b:u32 )->u32:\n\n    return   (a+b)*2  \n";
        let m1 = parse_source(src).expect("parse 1");
        let f1 = format_module(&m1);
        let m2 = parse_source(&f1).expect("parse 2");
        let f2 = format_module(&m2);
        assert_eq!(module_fingerprint(&m1), module_fingerprint(&m2));
        assert_eq!(f1, f2);
        assert_eq!(
            f1,
            "pub fn add(a: u32, b: u32) -> u32:\n    return (a + b) * 2\n"
        );
    }

    #[test]
    fn compound_assign_and_qualified_call() {
        let src = "fn f(a: u8, b: u8) -> u8:\n    mut x: u8 := wrapping.add(a, b)\n    x += 1\n    return x\n";
        let m = parse_source(src).expect("parse ok");
        let f = format_module(&m);
        let m2 = parse_source(&f).expect("reparse ok");
        assert_eq!(m, m2);
        assert_eq!(
            m.items,
            vec![Item::Fn(FnDecl {
                is_pub: false,
                is_raw: false,
                export_sym: None,
                name: alloc::string::String::from("f"),
                params: vec![
                    Param {
                        name: alloc::string::String::from("a"),
                        ty: Type::Scalar(ScalarType::U8),
                    },
                    Param {
                        name: alloc::string::String::from("b"),
                        ty: Type::Scalar(ScalarType::U8),
                    },
                ],
                ret_ty: Some(Type::Scalar(ScalarType::U8)),
                body: vec![
                    Stmt::Decl {
                        is_mut: true,
                        name: alloc::string::String::from("x"),
                        ty: Some(Type::Scalar(ScalarType::U8)),
                        init: Some(Expr::Call(
                            vec![
                                alloc::string::String::from("wrapping"),
                                alloc::string::String::from("add"),
                            ],
                            vec![
                                Expr::Var(alloc::string::String::from("a")),
                                Expr::Var(alloc::string::String::from("b")),
                            ],
                        )),
                    },
                    Stmt::Assign {
                        name: alloc::string::String::from("x"),
                        op: AssignOp::AddAssign,
                        val: Expr::IntLit(1),
                    },
                    Stmt::Return(Some(Expr::Var(alloc::string::String::from("x")))),
                ],
            })]
        );
    }
}
