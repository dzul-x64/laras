use alloc::boxed::Box;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::ast::{
    AssignOp, BinOp, ConstDecl, Expr, ExternFnDecl, FnDecl, Item, Module, Param, ScalarType,
    StaticDecl, Stmt, StructDecl, Type, UnOp,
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

    fn parse_type(&mut self) -> Result<Type, Diagnostic> {
        match self.peek().kind.clone() {
            TokenKind::Kw(ref s) => {
                if let Some(ty) = ScalarType::from_str(s) {
                    self.advance();
                    Ok(Type::Scalar(ty))
                } else {
                    Err(Diagnostic::new(
                        "E2010",
                        FailureClass::ParseAmbig,
                        self.span(),
                        "type",
                        format!("keyword '{}'", s),
                        "specify a valid type",
                    ))
                }
            }
            TokenKind::Sym("[") => {
                self.advance();
                let elem = self.parse_type()?;
                self.expect_sym(";")?;
                let len = match self.peek().kind.clone() {
                    TokenKind::IntLit(n) => {
                        self.advance();
                        n
                    }
                    other => {
                        return Err(Diagnostic::new(
                            "E2014",
                            FailureClass::ParseSyntax,
                            self.span(),
                            "array length integer literal",
                            format!("{:?}", other),
                            "specify a constant integer length in '[T; N]'",
                        ));
                    }
                };
                self.expect_sym("]")?;
                Ok(Type::Array(Box::new(elem), len))
            }
            TokenKind::Ident(ref name) if name == "addr" => {
                self.advance();
                Ok(Type::Addr)
            }
            TokenKind::Ident(ref name)
                if name == "Result"
                    && matches!(self.peek_kind(1), Some(TokenKind::Sym("<"))) =>
            {
                self.advance(); // Result
                self.advance(); // <
                let ok_ty = self.parse_type()?;
                self.expect_sym(",")?;
                let err_ty = self.parse_type()?;
                self.expect_sym(">")?;
                Ok(Type::Result(Box::new(ok_ty), Box::new(err_ty)))
            }
            TokenKind::Ident(ref name)
                if (name == "ptr" || name == "slice")
                    && matches!(self.peek_kind(1), Some(TokenKind::Sym("<"))) =>
            {
                let is_ptr = name == "ptr";
                self.advance(); // ptr / slice
                self.advance(); // <
                let is_mut = if matches!(&self.peek().kind, TokenKind::Kw(k) if k == "mut") {
                    self.advance();
                    true
                } else {
                    false
                };
                let inner = self.parse_type()?;
                self.expect_sym(">")?;
                if is_ptr {
                    Ok(Type::Ptr {
                        is_mut,
                        inner: Box::new(inner),
                    })
                } else {
                    Ok(Type::Slice {
                        is_mut,
                        inner: Box::new(inner),
                    })
                }
            }
            TokenKind::Ident(name) => {
                self.advance();
                let mut full_name = name;
                while matches!(self.peek().kind, TokenKind::Sym(".")) {
                    self.advance();
                    full_name.push('.');
                    full_name.push_str(&self.expect_ident()?);
                }
                Ok(Type::Named(full_name))
            }
            other => Err(Diagnostic::new(
                "E2010",
                FailureClass::ParseAmbig,
                self.span(),
                "type",
                format!("{:?}", other),
                "specify a valid type after ':'",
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
            TokenKind::Sym("[") => {
                self.advance();
                let mut elems = Vec::new();
                if matches!(self.peek().kind, TokenKind::Sym("]")) {
                    self.advance();
                    return Ok(Expr::ArrayLit(elems));
                }
                loop {
                    elems.push(self.parse_disj()?);
                    match &self.peek().kind {
                        TokenKind::Sym(",") => {
                            self.advance();
                            if matches!(self.peek().kind, TokenKind::Sym("]")) {
                                self.advance();
                                return Ok(Expr::ArrayLit(elems));
                            }
                        }
                        TokenKind::Sym("]") => {
                            self.advance();
                            return Ok(Expr::ArrayLit(elems));
                        }
                        other => {
                            return Err(Diagnostic::new(
                                "E2008",
                                FailureClass::ParseSyntax,
                                self.span(),
                                "',' or ']'",
                                format!("{:?}", other),
                                "close array literal with ']'",
                            ));
                        }
                    }
                }
            }
            TokenKind::Ident(ref name)
                if (name == "size_of" || name == "align_of")
                    && matches!(self.peek_kind(1), Some(TokenKind::Sym("("))) =>
            {
                let is_size = name == "size_of";
                self.advance();
                self.advance();
                let ty = self.parse_type()?;
                self.expect_sym(")")?;
                if is_size {
                    Ok(Expr::SizeOf(ty))
                } else {
                    Ok(Expr::AlignOf(ty))
                }
            }
            TokenKind::Ident(ref name)
                if name == "offset_of"
                    && matches!(self.peek_kind(1), Some(TokenKind::Sym("("))) =>
            {
                self.advance();
                self.advance();
                let ty = self.parse_type()?;
                self.expect_sym(",")?;
                let field = self.expect_ident()?;
                self.expect_sym(")")?;
                Ok(Expr::OffsetOf(ty, field))
            }
            TokenKind::Ident(name) => {
                self.advance();
                if matches!(self.peek().kind, TokenKind::Sym("(")) {
                    let is_struct_lit = matches!(self.peek_kind(1), Some(TokenKind::Ident(_)))
                        && matches!(self.peek_kind(2), Some(TokenKind::Sym("=")));
                    self.advance(); // '('
                    if is_struct_lit {
                        let mut fields = Vec::new();
                        loop {
                            let fname = self.expect_ident()?;
                            self.expect_sym("=")?;
                            let fval = self.parse_disj()?;
                            fields.push((fname, fval));
                            match &self.peek().kind {
                                TokenKind::Sym(",") => {
                                    self.advance();
                                    if matches!(self.peek().kind, TokenKind::Sym(")")) {
                                        self.advance();
                                        return Ok(Expr::StructLit { name, fields });
                                    }
                                }
                                TokenKind::Sym(")") => {
                                    self.advance();
                                    return Ok(Expr::StructLit { name, fields });
                                }
                                other => {
                                    return Err(Diagnostic::new(
                                        "E2009",
                                        FailureClass::ParseSyntax,
                                        self.span(),
                                        "',' or ')'",
                                        format!("{:?}", other),
                                        "close struct literal with ')'",
                                    ));
                                }
                            }
                        }
                    } else {
                        let args = self.parse_arg_list()?;
                        Ok(Expr::Call(vec![name], args))
                    }
                } else {
                    Ok(Expr::Var(name))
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

    fn parse_postfix(&mut self) -> Result<Expr, Diagnostic> {
        let expr = self.parse_primary()?;
        self.parse_postfix_from(expr)
    }

    fn parse_postfix_from(&mut self, mut expr: Expr) -> Result<Expr, Diagnostic> {
        loop {
            match self.peek().kind {
                TokenKind::Sym("[") => {
                    self.advance();
                    let idx = self.parse_disj()?;
                    self.expect_sym("]")?;
                    expr = Expr::Index(Box::new(expr), Box::new(idx));
                }
                TokenKind::Sym(".") => {
                    self.advance();
                    let field = self.expect_ident()?;
                    if matches!(self.peek().kind, TokenKind::Sym("(")) {
                        if let Some(mut segs) = expr_to_qual_name(&expr) {
                            let is_struct_lit =
                                matches!(self.peek_kind(1), Some(TokenKind::Ident(_)))
                                    && matches!(self.peek_kind(2), Some(TokenKind::Sym("=")));
                            self.advance();
                            segs.push(field);
                            if is_struct_lit {
                                let name = segs.join(".");
                                let mut fields = Vec::new();
                                loop {
                                    let fname = self.expect_ident()?;
                                    self.expect_sym("=")?;
                                    let fval = self.parse_disj()?;
                                    fields.push((fname, fval));
                                    match &self.peek().kind {
                                        TokenKind::Sym(",") => {
                                            self.advance();
                                            if matches!(self.peek().kind, TokenKind::Sym(")")) {
                                                self.advance();
                                                expr = Expr::StructLit { name, fields };
                                                break;
                                            }
                                        }
                                        TokenKind::Sym(")") => {
                                            self.advance();
                                            expr = Expr::StructLit { name, fields };
                                            break;
                                        }
                                        other => {
                                            return Err(Diagnostic::new(
                                                "E2009",
                                                FailureClass::ParseSyntax,
                                                self.span(),
                                                "',' or ')'",
                                                format!("{:?}", other),
                                                "close struct literal with ')'",
                                            ));
                                        }
                                    }
                                }
                                continue;
                            }
                            let args = self.parse_arg_list()?;
                            expr = Expr::Call(segs, args);
                            continue;
                        }
                    }
                    expr = Expr::Field(Box::new(expr), field);
                }
                _ => break,
            }
        }
        Ok(expr)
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
            _ => self.parse_postfix(),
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
                    let ty = self.parse_type()?;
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
            TokenKind::Kw(ref k) if k == "unsafe" => {
                self.advance();
                let body = self.parse_block()?;
                Ok(Stmt::Unsafe(body))
            }
            TokenKind::Kw(ref k) if k == "match" => {
                self.advance();
                let scrutinee = self.parse_disj()?;
                self.expect_sym(":")?;
                self.expect_newline()?;
                if !matches!(self.peek().kind, TokenKind::Indent) {
                    return Err(Diagnostic::new(
                        "E2020",
                        FailureClass::ParseAmbig,
                        self.span(),
                        "indented match arms",
                        format!("{:?}", self.peek().kind),
                        "indent ok(...) and err(...) arms after 'match <expr>:'",
                    ));
                }
                self.advance(); // Indent
                let mut ok_arm: Option<(String, Vec<Stmt>)> = None;
                let mut err_arm: Option<(String, Vec<Stmt>)> = None;
                while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
                    let arm_name = self.expect_ident()?;
                    self.expect_sym("(")?;
                    let bind = self.expect_ident()?;
                    self.expect_sym(")")?;
                    let body = self.parse_block()?;
                    match arm_name.as_str() {
                        "ok" => {
                            if ok_arm.is_some() {
                                return Err(Diagnostic::new(
                                    "E2021",
                                    FailureClass::ParseAmbig,
                                    self.span(),
                                    "unique match arm",
                                    "duplicate ok(...) arm",
                                    "each match statement may have at most one ok(...) arm",
                                ));
                            }
                            ok_arm = Some((bind, body));
                        }
                        "err" => {
                            if err_arm.is_some() {
                                return Err(Diagnostic::new(
                                    "E2022",
                                    FailureClass::ParseAmbig,
                                    self.span(),
                                    "unique match arm",
                                    "duplicate err(...) arm",
                                    "each match statement may have at most one err(...) arm",
                                ));
                            }
                            err_arm = Some((bind, body));
                        }
                        other => {
                            return Err(Diagnostic::new(
                                "E2023",
                                FailureClass::ParseAmbig,
                                self.span(),
                                "'ok' or 'err' match arm",
                                format!("'{}'", other),
                                "Result match supports only ok(...) and err(...) arms",
                            ));
                        }
                    }
                }
                if matches!(self.peek().kind, TokenKind::Dedent) {
                    self.advance();
                }
                Ok(Stmt::Match {
                    scrutinee,
                    ok_arm,
                    err_arm,
                })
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
                    Some(self.parse_type()?)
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
                            let ty = self.parse_type()?;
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
                        } else if op_s == "(" {
                            self.advance();
                            self.advance();
                            let args = self.parse_arg_list()?;
                            self.expect_newline()?;
                            Ok(Stmt::Call {
                                callee: vec![name],
                                args,
                            })
                        } else if op_s == "." || op_s == "[" {
                            self.advance();
                            let target = self.parse_postfix_from(Expr::Var(name))?;
                            if let Expr::Call(callee, args) = target {
                                self.expect_newline()?;
                                Ok(Stmt::Call { callee, args })
                            } else if let TokenKind::Sym(assign_s) = self.peek().kind {
                                if let Some(op) = AssignOp::from_str(assign_s) {
                                    self.advance();
                                    let val = self.parse_disj()?;
                                    self.expect_newline()?;
                                    Ok(Stmt::AssignPlace { target, op, val })
                                } else {
                                    Err(Diagnostic::new(
                                        "E2032",
                                        FailureClass::ParseSyntax,
                                        self.span(),
                                        "assignment operator",
                                        format!("'{}'", assign_s),
                                        "follow place expression with an assignment operator",
                                    ))
                                }
                            } else {
                                Err(Diagnostic::new(
                                    "E2032",
                                    FailureClass::ParseSyntax,
                                    self.span(),
                                    "assignment operator",
                                    format!("{:?}", self.peek().kind),
                                    "follow place expression with an assignment operator",
                                ))
                            }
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
            let ty = self.parse_type()?;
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

    fn parse_struct(&mut self, is_pub: bool) -> Result<Item, Diagnostic> {
        self.advance(); // struct
        let name = self.expect_ident()?;
        self.expect_sym(":")?;
        self.expect_newline()?;
        if !matches!(self.peek().kind, TokenKind::Indent) {
            return Err(Diagnostic::new(
                "E2022",
                FailureClass::ParseBlock,
                self.span(),
                "indented struct body",
                format!("{:?}", self.peek().kind),
                "add at least one indented field inside the struct",
            ));
        }
        self.advance();
        let mut fields = Vec::new();
        while !matches!(self.peek().kind, TokenKind::Dedent | TokenKind::Eof) {
            let fname = self.expect_ident()?;
            self.expect_sym(":")?;
            let fty = self.parse_type()?;
            self.expect_newline()?;
            fields.push((fname, fty));
        }
        if matches!(self.peek().kind, TokenKind::Dedent) {
            self.advance();
        }
        Ok(Item::Struct(StructDecl {
            is_pub,
            name,
            fields,
        }))
    }

    fn parse_import(&mut self) -> Result<Item, Diagnostic> {
        self.advance(); // import
        let mut path = vec![self.expect_ident()?];
        while matches!(self.peek().kind, TokenKind::Sym(".")) {
            self.advance();
            if matches!(self.peek().kind, TokenKind::Sym("*")) {
                return Err(Diagnostic::new(
                    "E2060",
                    FailureClass::ParseSyntax,
                    self.span(),
                    "module segment",
                    "wildcard '*'",
                    "SYNTAX: wildcard import is forbidden",
                ));
            }
            path.push(self.expect_ident()?);
        }
        if matches!(&self.peek().kind, TokenKind::Kw(k) if k == "as") {
            return Err(Diagnostic::new(
                "E2061",
                FailureClass::ParseSyntax,
                self.span(),
                "newline",
                "'as' alias",
                "SYNTAX: import alias is forbidden",
            ));
        }
        self.expect_newline()?;
        Ok(Item::Import(path))
    }

    fn parse_static(&mut self, is_pub: bool) -> Result<Item, Diagnostic> {
        self.advance(); // static
        let is_mut = if matches!(&self.peek().kind, TokenKind::Kw(k) if k == "mut") {
            self.advance();
            true
        } else {
            false
        };
        let name = self.expect_ident()?;
        self.expect_sym(":")?;
        let ty = self.parse_type()?;
        self.expect_sym("=")?;
        let init = self.parse_disj()?;
        self.expect_newline()?;
        Ok(Item::Static(StaticDecl {
            is_pub,
            is_mut,
            name,
            ty,
            init,
        }))
    }

    fn parse_extern_fn(&mut self) -> Result<Item, Diagnostic> {
        self.advance(); // extern
        let abi = match self.peek().kind.clone() {
            TokenKind::StrLit(s) => {
                self.advance();
                s
            }
            other => {
                return Err(Diagnostic::new(
                    "E2062",
                    FailureClass::ParseSyntax,
                    self.span(),
                    "ABI string literal",
                    format!("{:?}", other),
                    "write extern \"sysv64\" fn ...",
                ));
            }
        };
        if !matches!(&self.peek().kind, TokenKind::Kw(k) if k == "fn") {
            return Err(Diagnostic::new(
                "E2063",
                FailureClass::ParseSyntax,
                self.span(),
                "'fn'",
                format!("{:?}", self.peek().kind),
                "expected 'fn' after extern ABI string",
            ));
        }
        self.advance(); // fn
        let name = self.expect_ident()?;
        self.expect_sym("(")?;
        let params = self.parse_params()?;
        let ret_ty = if matches!(self.peek().kind, TokenKind::Sym("->")) {
            self.advance();
            self.parse_type()?
        } else {
            Type::Scalar(ScalarType::Void)
        };
        self.expect_newline()?;
        Ok(Item::ExternFn(ExternFnDecl {
            abi,
            name,
            params,
            ret_ty,
        }))
    }

    fn parse_const(&mut self) -> Result<Item, Diagnostic> {
        self.advance(); // const
        let name = self.expect_ident()?;
        let ty = if matches!(self.peek().kind, TokenKind::Sym(":")) {
            self.advance();
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect_sym("=")?;
        let val = self.parse_disj()?;
        self.expect_newline()?;
        Ok(Item::Const(ConstDecl { name, ty, val }))
    }

    fn parse_fn(
        &mut self,
        is_pub: bool,
        is_raw: bool,
        export_sym: Option<String>,
    ) -> Result<Item, Diagnostic> {
        self.advance(); // fn
        let name = self.expect_ident()?;
        self.expect_sym("(")?;
        let params = self.parse_params()?;
        let ret_ty = if matches!(self.peek().kind, TokenKind::Sym("->")) {
            self.advance();
            Some(self.parse_type()?)
        } else {
            None
        };
        let body = self.parse_block()?;
        Ok(Item::Fn(FnDecl {
            is_pub,
            is_raw,
            export_sym,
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
                TokenKind::Ident(k) if k == "import" => items.push(self.parse_import()?),
                TokenKind::Ident(k) if k == "static" => items.push(self.parse_static(false)?),
                TokenKind::Ident(k) if k == "extern" => items.push(self.parse_extern_fn()?),
                TokenKind::Ident(k) if k == "export" => {
                    self.advance();
                    let sym = match self.peek().kind.clone() {
                        TokenKind::StrLit(s) => {
                            self.advance();
                            s
                        }
                        other => {
                            return Err(Diagnostic::new(
                                "E2064",
                                FailureClass::ParseSyntax,
                                self.span(),
                                "export symbol string literal",
                                format!("{:?}", other),
                                "write export \"sym\" fn ...",
                            ));
                        }
                    };
                    if !matches!(&self.peek().kind, TokenKind::Kw(k2) if k2 == "fn") {
                        return Err(Diagnostic::new(
                            "E2065",
                            FailureClass::ParseSyntax,
                            self.span(),
                            "'fn' after export symbol",
                            format!("{:?}", self.peek().kind),
                            "write export \"sym\" fn ...",
                        ));
                    }
                    items.push(self.parse_fn(false, false, Some(sym))?);
                }
                TokenKind::Ident(k) if k == "raw" => {
                    self.advance();
                    if !matches!(&self.peek().kind, TokenKind::Kw(k2) if k2 == "fn") {
                        return Err(Diagnostic::new(
                            "E2066",
                            FailureClass::ParseSyntax,
                            self.span(),
                            "'fn' after 'raw'",
                            format!("{:?}", self.peek().kind),
                            "write raw fn ...",
                        ));
                    }
                    items.push(self.parse_fn(false, true, None)?);
                }
                TokenKind::Kw(k) if k == "struct" => items.push(self.parse_struct(false)?),
                TokenKind::Kw(k) if k == "const" => items.push(self.parse_const()?),
                TokenKind::Kw(k) if k == "pub" => {
                    self.advance();
                    match &self.peek().kind {
                        TokenKind::Kw(k2) if k2 == "fn" => {
                            items.push(self.parse_fn(true, false, None)?)
                        }
                        TokenKind::Kw(k2) if k2 == "struct" => {
                            items.push(self.parse_struct(true)?)
                        }
                        TokenKind::Ident(k2) if k2 == "static" => {
                            items.push(self.parse_static(true)?)
                        }
                        other => {
                            return Err(Diagnostic::new(
                                "E2050",
                                FailureClass::ParseSyntax,
                                self.span(),
                                "'fn', 'struct', or 'static' after 'pub'",
                                format!("{:?}", other),
                                "use 'pub fn', 'pub struct', or 'pub static'",
                            ));
                        }
                    }
                }
                TokenKind::Kw(k) if k == "fn" => items.push(self.parse_fn(false, false, None)?),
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

fn expr_to_qual_name(e: &Expr) -> Option<Vec<String>> {
    match e {
        Expr::Var(s) => Some(vec![s.clone()]),
        Expr::Field(base, f) => {
            let mut segs = expr_to_qual_name(base)?;
            segs.push(f.clone());
            Some(segs)
        }
        _ => None,
    }
}
