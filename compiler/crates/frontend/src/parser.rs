use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::ast::{
    AssignOp, BinOp, ConstDecl, Expr, FnDecl, Item, Module, Param, ScalarType, Stmt, UnOp,
};
use crate::lexer::{lex, Token, TokenKind};
use crate::span::{Diagnostic, FailureClass, Span};

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> &Token {
        self.tokens
            .get(self.pos)
            .unwrap_or_else(|| self.tokens.last().expect("EOF token"))
    }

    fn peek_kind(&self, offset: usize) -> Option<&TokenKind> {
        self.tokens.get(self.pos + offset).map(|t| &t.kind)
    }

    fn span(&self) -> Span {
        self.peek().span
    }

    fn advance(&mut self) {
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
    }

    fn expect_sym(&mut self, sym: &'static str) -> Result<(), Diagnostic> {
        match &self.peek().kind {
            TokenKind::Sym(s) if *s == sym => {
                self.advance();
                Ok(())
            }
            other => Err(Diagnostic::new(
                "E2001",
                FailureClass::ParseSyntax,
                self.span(),
                sym,
                format!("{:?}", other),
                "check syntax near this token",
            )),
        }
    }

    fn expect_newline(&mut self) -> Result<(), Diagnostic> {
        match &self.peek().kind {
            TokenKind::Newline => {
                self.advance();
                Ok(())
            }
            other => Err(Diagnostic::new(
                "E2002",
                FailureClass::ParseSyntax,
                self.span(),
                "newline",
                format!("{:?}", other),
                "end each statement with a newline",
            )),
        }
    }

    fn expect_ident(&mut self) -> Result<String, Diagnostic> {
        match self.peek().kind.clone() {
            TokenKind::Ident(name) => {
                self.advance();
                Ok(name)
            }
            other => Err(Diagnostic::new(
                "E2003",
                FailureClass::ParseSyntax,
                self.span(),
                "identifier",
                format!("{:?}", other),
                "use a valid non-keyword identifier",
            )),
        }
    }

    fn expect_scalar_type(&mut self) -> Result<ScalarType, Diagnostic> {
        match &self.peek().kind {
            TokenKind::Kw(s) => {
                if let Some(ty) = ScalarType::from_str(s) {
                    self.advance();
                    Ok(ty)
                } else {
                    Err(Diagnostic::new(
                        "E2010",
                        FailureClass::ParseAmbig,
                        self.span(),
                        "scalar type",
                        format!("keyword '{}'", s),
                        "specify one of i8..i64, u8..u64, bool, void",
                    ))
                }
            }
            other => Err(Diagnostic::new(
                "E2010",
                FailureClass::ParseAmbig,
                self.span(),
                "scalar type",
                format!("{:?}", other),
                "specify a scalar type after ':'",
            )),
        }
    }

    fn parse_qual_name(&mut self) -> Result<Vec<String>, Diagnostic> {
        let mut segs = vec![self.expect_ident()?];
        while matches!(self.peek().kind, TokenKind::Sym(".")) {
            self.advance();
            segs.push(self.expect_ident()?);
        }
        Ok(segs)
    }

    fn parse_arg_list(&mut self) -> Result<Vec<Expr>, Diagnostic> {
        let mut args = Vec::new();
        if matches!(self.peek().kind, TokenKind::Sym(")")) {
            self.advance();
            return Ok(args);
        }
        loop {
            args.push(self.parse_disj()?);
            match &self.peek().kind {
                TokenKind::Sym(",") => {
                    self.advance();
                }
                TokenKind::Sym(")") => {
                    self.advance();
                    return Ok(args);
                }
                other => {
                    return Err(Diagnostic::new(
                        "E2004",
                        FailureClass::ParseSyntax,
                        self.span(),
                        "',' or ')'",
                        format!("{:?}", other),
                        "close call arguments with ')'",
                    ));
                }
            }
        }
    }

    fn parse_primary(&mut self) -> Result<Expr, Diagnostic> {
        match self.peek().kind.clone() {
            TokenKind::IntLit(n) => {
                self.advance();
                Ok(Expr::IntLit(n))
            }
            TokenKind::Kw(ref k) if k == "true" => {
                self.advance();
                Ok(Expr::BoolLit(true))
            }
            TokenKind::Kw(ref k) if k == "false" => {
                self.advance();
                Ok(Expr::BoolLit(false))
            }
            TokenKind::Sym("(") => {
                let open_span = self.span();
                self.advance();
                let e = self.parse_disj()?;
                if matches!(self.peek().kind, TokenKind::Sym(")")) {
                    self.advance();
                    Ok(e)
                } else {
                    Err(Diagnostic::new(
                        "E2005",
                        FailureClass::ParseSyntax,
                        open_span,
                        "matching ')'",
                        "missing ')'",
                        "close the parenthesized expression",
                    ))
                }
            }
            TokenKind::Ident(_) => {
                let segs = self.parse_qual_name()?;
                if matches!(self.peek().kind, TokenKind::Sym("(")) {
                    self.advance();
                    let args = self.parse_arg_list()?;
                    Ok(Expr::Call(segs, args))
                } else if segs.len() == 1 {
                    Ok(Expr::Var(segs.into_iter().next().expect("len 1")))
                } else {
                    Err(Diagnostic::new(
                        "E2006",
                        FailureClass::ParseSyntax,
                        self.span(),
                        "call arguments '('",
                        "bare qualified name",
                        "invoke qualified names with '(...)'",
                    ))
                }
            }
            other => Err(Diagnostic::new(
                "E2007",
                FailureClass::ParseSyntax,
                self.span(),
                "expression",
                format!("{:?}", other),
                "provide a valid expression",
            )),
        }
    }

    fn parse_unary(&mut self) -> Result<Expr, Diagnostic> {
        match self.peek().kind {
            TokenKind::Sym("-") => {
                self.advance();
                Ok(Expr::UnOp(UnOp::Neg, Box::new(self.parse_unary()?)))
            }
            TokenKind::Sym("~") => {
                self.advance();
                Ok(Expr::UnOp(UnOp::BitNot, Box::new(self.parse_unary()?)))
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_cast(&mut self) -> Result<Expr, Diagnostic> {
        let e = self.parse_unary()?;
        if matches!(&self.peek().kind, TokenKind::Kw(k) if k == "as") {
            self.advance();
            let ty = self.expect_scalar_type()?;
            Ok(Expr::Cast(Box::new(e), ty))
        } else {
            Ok(e)
        }
    }

    fn parse_product(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_cast()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Sym("*") => BinOp::Mul,
                TokenKind::Sym("/") => BinOp::Div,
                TokenKind::Sym("%") => BinOp::Rem,
                _ => return Ok(lhs),
            };
            self.advance();
            let rhs = self.parse_cast()?;
            lhs = Expr::BinOp(op, Box::new(lhs), Box::new(rhs));
        }
    }

    fn parse_add(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_product()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Sym("+") => BinOp::Add,
                TokenKind::Sym("-") => BinOp::Sub,
                _ => return Ok(lhs),
            };
            self.advance();
            let rhs = self.parse_product()?;
            lhs = Expr::BinOp(op, Box::new(lhs), Box::new(rhs));
        }
    }

    fn parse_shift(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_add()?;
        loop {
            let op = match self.peek().kind {
                TokenKind::Sym("<<") => BinOp::Shl,
                TokenKind::Sym(">>") => BinOp::Shr,
                _ => return Ok(lhs),
            };
            self.advance();
            let rhs = self.parse_add()?;
            lhs = Expr::BinOp(op, Box::new(lhs), Box::new(rhs));
        }
    }

    fn parse_bit_and(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_shift()?;
        while matches!(self.peek().kind, TokenKind::Sym("&")) {
            self.advance();
            let rhs = self.parse_shift()?;
            lhs = Expr::BinOp(BinOp::BitAnd, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_bit_xor(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_bit_and()?;
        while matches!(self.peek().kind, TokenKind::Sym("^")) {
            self.advance();
            let rhs = self.parse_bit_and()?;
            lhs = Expr::BinOp(BinOp::BitXor, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_bit_or(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_bit_xor()?;
        while matches!(self.peek().kind, TokenKind::Sym("|")) {
            self.advance();
            let rhs = self.parse_bit_xor()?;
            lhs = Expr::BinOp(BinOp::BitOr, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_cmp(&mut self) -> Result<Expr, Diagnostic> {
        let lhs = self.parse_bit_or()?;
        let op = match self.peek().kind {
            TokenKind::Sym("==") => BinOp::Eq,
            TokenKind::Sym("!=") => BinOp::Ne,
            TokenKind::Sym("<") => BinOp::Lt,
            TokenKind::Sym("<=") => BinOp::Le,
            TokenKind::Sym(">") => BinOp::Gt,
            TokenKind::Sym(">=") => BinOp::Ge,
            _ => return Ok(lhs),
        };
        self.advance();
        let rhs = self.parse_bit_or()?;
        Ok(Expr::BinOp(op, Box::new(lhs), Box::new(rhs)))
    }

    fn parse_not(&mut self) -> Result<Expr, Diagnostic> {
        if matches!(&self.peek().kind, TokenKind::Kw(k) if k == "not") {
            self.advance();
            Ok(Expr::UnOp(UnOp::LogNot, Box::new(self.parse_not()?)))
        } else {
            self.parse_cmp()
        }
    }

    fn parse_conj(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_not()?;
        while matches!(&self.peek().kind, TokenKind::Kw(k) if k == "and") {
            self.advance();
            let rhs = self.parse_not()?;
            lhs = Expr::BinOp(BinOp::And, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_disj(&mut self) -> Result<Expr, Diagnostic> {
        let mut lhs = self.parse_conj()?;
        while matches!(&self.peek().kind, TokenKind::Kw(k) if k == "or") {
            self.advance();
            let rhs = self.parse_conj()?;
            lhs = Expr::BinOp(BinOp::Or, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, Diagnostic> {
        if matches!(self.peek().kind, TokenKind::Sym("{")) {
            return Err(Diagnostic::new(
                "E2020",
                FailureClass::ParseSyntax,
                self.span(),
                "':' followed by indented block",
                "'{'",
                "brace blocks are forbidden; use ':' and 4-space indentation",
            ));
        }
        if !matches!(self.peek().kind, TokenKind::Sym(":")) {
            return Err(Diagnostic::new(
                "E2021",
                FailureClass::ParseBlock,
                self.span(),
                "':'",
                format!("{:?}", self.peek().kind),
                "start block with ':' followed by newline and 4-space indent",
            ));
        }
        self.advance();
        self.expect_newline()?;
        if !matches!(self.peek().kind, TokenKind::Indent) {
            return Err(Diagnostic::new(
                "E2022",
                FailureClass::ParseBlock,
                self.span(),
                "indented block body",
                format!("{:?}", self.peek().kind),
                "add at least one indented statement inside the block",
            ));
        }
        self.advance();
        let mut stmts = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
            stmts.push(self.parse_stmt()?);
        }
        if stmts.is_empty() {
            return Err(Diagnostic::new(
                "E2023",
                FailureClass::ParseBlock,
                self.span(),
                "non-empty block",
                "empty block",
                "add at least one statement",
            ));
        }
        if matches!(self.peek().kind, TokenKind::Dedent) {
            self.advance();
        }
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, Diagnostic> {
        match self.peek().kind.clone() {
            TokenKind::Kw(ref k) if k == "mut" => {
                self.advance();
                let name = self.expect_ident()?;
                if matches!(self.peek().kind, TokenKind::Sym(":")) {
                    self.advance();
                    if matches!(self.peek().kind, TokenKind::Newline) {
                        return Err(Diagnostic::new(
                            "E2011",
                            FailureClass::ParseAmbig,
                            self.span(),
                            "type annotation and ':='",
                            alloc::format!("bare label after 'mut {}:'", name),
                            "'mut' cannot precede a label",
                        ));
                    }
                    let ty = self.expect_scalar_type()?;
                    self.expect_sym(":=")?;
                    let init = self.parse_disj()?;
                    self.expect_newline()?;
                    Ok(Stmt::Decl {
                        is_mut: true,
                        name,
                        ty: Some(ty),
                        init: Some(init),
                    })
                } else {
                    self.expect_sym(":=")?;
                    let init = self.parse_disj()?;
                    self.expect_newline()?;
                    Ok(Stmt::Decl {
                        is_mut: true,
                        name,
                        ty: None,
                        init: Some(init),
                    })
                }
            }
            TokenKind::Kw(ref k) if k == "break" => {
                self.advance();
                self.expect_newline()?;
                Ok(Stmt::Break)
            }
            TokenKind::Kw(ref k) if k == "continue" => {
                self.advance();
                self.expect_newline()?;
                Ok(Stmt::Continue)
            }
            TokenKind::Kw(ref k) if k == "return" => {
                self.advance();
                if matches!(self.peek().kind, TokenKind::Newline) {
                    self.advance();
                    Ok(Stmt::Return(None))
                } else {
                    let e = self.parse_disj()?;
                    self.expect_newline()?;
                    Ok(Stmt::Return(Some(e)))
                }
            }
            TokenKind::Kw(ref k) if k == "jump" => {
                self.advance();
                let target = self.expect_ident()?;
                self.expect_newline()?;
                Ok(Stmt::Jump(target))
            }
            TokenKind::Kw(ref k) if k == "while" => {
                self.advance();
                let cond = self.parse_disj()?;
                let body = self.parse_block()?;
                Ok(Stmt::While { cond, body })
            }
            TokenKind::Kw(ref k) if k == "if" => {
                self.advance();
                let cond = self.parse_disj()?;
                let body = self.parse_block()?;
                let mut branches = vec![(cond, body)];
                let mut else_body = None;
                while matches!(&self.peek().kind, TokenKind::Kw(k) if k == "else") {
                    self.advance();
                    if matches!(&self.peek().kind, TokenKind::Kw(k) if k == "if") {
                        self.advance();
                        let c = self.parse_disj()?;
                        let b = self.parse_block()?;
                        branches.push((c, b));
                    } else {
                        else_body = Some(self.parse_block()?);
                        break;
                    }
                }
                Ok(Stmt::If {
                    branches,
                    else_body,
                })
            }
            TokenKind::Ident(ref name) if name == "let" => Err(Diagnostic::new(
                "E2030",
                FailureClass::ParseSyntax,
                self.span(),
                "':=' declaration",
                "'let'",
                "use 'name := expr' instead of 'let'",
            )),
            TokenKind::Ident(ref name) if name == "var" => Err(Diagnostic::new(
                "E2031",
                FailureClass::ParseSyntax,
                self.span(),
                "'mut name := expr' declaration",
                "'var'",
                "use 'mut name := expr' instead of 'var'",
            )),
            TokenKind::Ident(ref name)
                if matches!(name.as_str(), "requires" | "ensures" | "invariant" | "decreases")
                    && !matches!(
                        self.peek_kind(1),
                        Some(TokenKind::Sym(":" | ":=" | "(" | "."))
                    )
                    && !matches!(
                        self.peek_kind(1),
                        Some(TokenKind::Sym(s)) if AssignOp::from_str(s).is_some()
                    ) =>
            {
                let kw = name.clone();
                self.advance();
                let e = self.parse_disj()?;
                self.expect_newline()?;
                match kw.as_str() {
                    "requires" => Ok(Stmt::Requires(e)),
                    "ensures" => Ok(Stmt::Ensures(e)),
                    "invariant" => Ok(Stmt::Invariant(e)),
                    _ => Ok(Stmt::Decreases(e)),
                }
            }
            TokenKind::Ident(ref name)
                if name == "ghost" && matches!(self.peek_kind(1), Some(TokenKind::Ident(_))) =>
            {
                self.advance(); // ghost
                let gname = self.expect_ident()?;
                let ty = if matches!(self.peek().kind, TokenKind::Sym(":")) {
                    self.advance();
                    Some(self.expect_scalar_type()?)
                } else {
                    None
                };
                self.expect_sym(":=")?;
                let init = self.parse_disj()?;
                self.expect_newline()?;
                Ok(Stmt::GhostDecl {
                    name: gname,
                    ty,
                    init,
                })
            }
            TokenKind::Ident(name) => {
                match self.peek_kind(1).cloned() {
                    Some(TokenKind::Sym(":")) => {
                        self.advance(); // ident
                        self.advance(); // :
                        if matches!(self.peek().kind, TokenKind::Newline) {
                            self.advance();
                            Ok(Stmt::Label(name))
                        } else {
                            let ty = self.expect_scalar_type()?;
                            if matches!(self.peek().kind, TokenKind::Newline) {
                                self.advance();
                                Ok(Stmt::Decl {
                                    is_mut: false,
                                    name,
                                    ty: Some(ty),
                                    init: None,
                                })
                            } else if matches!(self.peek().kind, TokenKind::Sym(":=")) {
                                self.advance();
                                let init = self.parse_disj()?;
                                self.expect_newline()?;
                                Ok(Stmt::Decl {
                                    is_mut: false,
                                    name,
                                    ty: Some(ty),
                                    init: Some(init),
                                })
                            } else {
                                Err(Diagnostic::new(
                                    "E2012",
                                    FailureClass::ParseAmbig,
                                    self.span(),
                                    "newline or ':='",
                                    format!("{:?}", self.peek().kind),
                                    "follow type annotation with newline or ':='",
                                ))
                            }
                        }
                    }
                    Some(TokenKind::Sym(":=")) => {
                        self.advance();
                        self.advance();
                        let init = self.parse_disj()?;
                        self.expect_newline()?;
                        Ok(Stmt::Decl {
                            is_mut: false,
                            name,
                            ty: None,
                            init: Some(init),
                        })
                    }
                    Some(TokenKind::Sym(op_s)) => {
                        if let Some(op) = AssignOp::from_str(op_s) {
                            self.advance();
                            self.advance();
                            let val = self.parse_disj()?;
                            self.expect_newline()?;
                            Ok(Stmt::Assign { name, op, val })
                        } else if op_s == "(" || op_s == "." {
                            let callee = self.parse_qual_name()?;
                            self.expect_sym("(")?;
                            let args = self.parse_arg_list()?;
                            self.expect_newline()?;
                            Ok(Stmt::Call { callee, args })
                        } else {
                            Err(Diagnostic::new(
                                "E2032",
                                FailureClass::ParseSyntax,
                                self.span(),
                                "assignment or call operator",
                                format!("'{}'", op_s),
                                "remove unsupported operator",
                            ))
                        }
                    }
                    other => Err(Diagnostic::new(
                        "E2033",
                        FailureClass::ParseSyntax,
                        self.span(),
                        "statement continuation",
                        format!("{:?}", other),
                        "expected ':=', ':', assignment operator, or call",
                    )),
                }
            }
            other => Err(Diagnostic::new(
                "E2034",
                FailureClass::ParseSyntax,
                self.span(),
                "statement",
                format!("{:?}", other),
                "write a valid statement",
            )),
        }
    }

    fn parse_params(&mut self) -> Result<Vec<Param>, Diagnostic> {
        let mut params = Vec::new();
        if matches!(self.peek().kind, TokenKind::Sym(")")) {
            self.advance();
            return Ok(params);
        }
        loop {
            let name = self.expect_ident()?;
            self.expect_sym(":")?;
            let ty = self.expect_scalar_type()?;
            params.push(Param { name, ty });
            match &self.peek().kind {
                TokenKind::Sym(",") => {
                    self.advance();
                }
                TokenKind::Sym(")") => {
                    self.advance();
                    return Ok(params);
                }
                other => {
                    return Err(Diagnostic::new(
                        "E2040",
                        FailureClass::ParseSyntax,
                        self.span(),
                        "',' or ')'",
                        format!("{:?}", other),
                        "close parameter list with ')'",
                    ));
                }
            }
        }
    }

    fn parse_const(&mut self) -> Result<Item, Diagnostic> {
        self.advance(); // const
        let name = self.expect_ident()?;
        let ty = if matches!(self.peek().kind, TokenKind::Sym(":")) {
            self.advance();
            Some(self.expect_scalar_type()?)
        } else {
            None
        };
        self.expect_sym("=")?;
        let val = self.parse_disj()?;
        self.expect_newline()?;
        Ok(Item::Const(ConstDecl { name, ty, val }))
    }

    fn parse_fn(&mut self, is_pub: bool) -> Result<Item, Diagnostic> {
        self.advance(); // fn
        let name = self.expect_ident()?;
        self.expect_sym("(")?;
        let params = self.parse_params()?;
        let ret_ty = if matches!(self.peek().kind, TokenKind::Sym("->")) {
            self.advance();
            Some(self.expect_scalar_type()?)
        } else {
            None
        };
        let body = self.parse_block()?;
        Ok(Item::Fn(FnDecl {
            is_pub,
            name,
            params,
            ret_ty,
            body,
        }))
    }

    fn parse_module(&mut self) -> Result<Module, Diagnostic> {
        let mut items = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Eof) {
            match &self.peek().kind {
                TokenKind::Kw(k) if k == "const" => items.push(self.parse_const()?),
                TokenKind::Kw(k) if k == "pub" => {
                    self.advance();
                    if !matches!(&self.peek().kind, TokenKind::Kw(k2) if k2 == "fn") {
                        return Err(Diagnostic::new(
                            "E2050",
                            FailureClass::ParseSyntax,
                            self.span(),
                            "'fn' after 'pub'",
                            format!("{:?}", self.peek().kind),
                            "only 'pub fn' is supported in M01",
                        ));
                    }
                    items.push(self.parse_fn(true)?);
                }
                TokenKind::Kw(k) if k == "fn" => items.push(self.parse_fn(false)?),
                other => {
                    return Err(Diagnostic::new(
                        "E2051",
                        FailureClass::ParseSyntax,
                        self.span(),
                        "top-level 'const' or 'fn'",
                        format!("{:?}", other),
                        "declare top-level items with 'const', 'fn', or 'pub fn'",
                    ));
                }
            }
        }
        Ok(Module { items })
    }
}

/// Lex and parse a source string into the frozen M01 AST.
pub fn parse_source(src: &str) -> Result<Module, Diagnostic> {
    let lexed = lex(src)?;
    let mut parser = Parser::new(&lexed.tokens);
    parser.parse_module()
}
