use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::ast::is_keyword;
use crate::span::{Diagnostic, FailureClass, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Indent,
    Dedent,
    Newline,
    Eof,
    Ident(String),
    IntLit(u128),
    Kw(String),
    StrLit(String),
    Sym(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    pub line: usize,
    pub col: usize,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LexOutput {
    pub tokens: Vec<Token>,
    pub comments: Vec<Comment>,
}

fn is_ascii_letter(b: u8) -> bool {
    b.is_ascii_alphabetic()
}

fn is_ident_start(b: u8) -> bool {
    is_ascii_letter(b) || b == b'_'
}

fn is_ident_cont(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_digit_for_base(base: u32, b: u8) -> bool {
    match base {
        2 => matches!(b, b'0' | b'1'),
        8 => (b'0'..=b'7').contains(&b),
        16 => b.is_ascii_hexdigit(),
        _ => b.is_ascii_digit(),
    }
}

fn digit_val(b: u8) -> u128 {
    match b {
        b'0'..=b'9' => (b - b'0') as u128,
        b'a'..=b'f' => (10 + (b - b'a')) as u128,
        b'A'..=b'F' => (10 + (b - b'A')) as u128,
        _ => 0,
    }
}

fn scan_digits(
    bytes: &[u8],
    start: usize,
    base: u32,
    line: usize,
    line_start: usize,
) -> Result<(u128, usize), Diagnostic> {
    let col = start - line_start + 1;
    let span = Span::new(start, start, line, col);
    if start >= bytes.len() {
        return Err(Diagnostic::new(
            "E1002",
            FailureClass::LexLiteral,
            span,
            "digit after radix prefix",
            "end of line",
            "add at least one valid digit",
        ));
    }
    if bytes[start] == b'_' {
        return Err(Diagnostic::new(
            "E1003",
            FailureClass::LexLiteral,
            span,
            "digit after radix prefix",
            "'_'",
            "remove leading underscore",
        ));
    }
    if !is_digit_for_base(base, bytes[start]) {
        return Err(Diagnostic::new(
            "E1004",
            FailureClass::LexLiteral,
            span,
            "valid digit for base",
            alloc::format!("'{}'", bytes[start] as char),
            "use digits within the declared radix",
        ));
    }
    let mut i = start;
    let mut acc: u128 = 0;
    let mut prev_under = false;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'_' {
            if prev_under {
                return Err(Diagnostic::new(
                    "E1005",
                    FailureClass::LexLiteral,
                    Span::new(i, i + 1, line, i - line_start + 1),
                    "digit after '_'",
                    "'__'",
                    "use at most one '_' between digits",
                ));
            }
            prev_under = true;
            i += 1;
        } else if is_digit_for_base(base, b) {
            acc = acc
                .checked_mul(base as u128)
                .and_then(|v| v.checked_add(digit_val(b)))
                .ok_or_else(|| {
                    Diagnostic::new(
                        "E1006",
                        FailureClass::LexLiteral,
                        Span::new(start, i + 1, line, col),
                        "integer literal fitting in u128",
                        "overflow",
                        "reduce literal magnitude",
                    )
                })?;
            prev_under = false;
            i += 1;
        } else if is_ident_cont(b) {
            return Err(Diagnostic::new(
                "E1004",
                FailureClass::LexLiteral,
                Span::new(i, i + 1, line, i - line_start + 1),
                "valid digit for base",
                alloc::format!("'{}'", b as char),
                "use digits within the declared radix",
            ));
        } else {
            break;
        }
    }
    if prev_under {
        return Err(Diagnostic::new(
            "E1007",
            FailureClass::LexLiteral,
            Span::new(i - 1, i, line, i - line_start),
            "digit after '_'",
            "trailing '_'",
            "remove trailing underscore",
        ));
    }
    Ok((acc, i))
}

fn lex_line_body(
    raw: &str,
    line_no: usize,
    line_start: usize,
    start_idx: usize,
    tokens: &mut Vec<Token>,
    comments: &mut Vec<Comment>,
) -> Result<(), Diagnostic> {
    let bytes = raw.as_bytes();
    let mut i = start_idx;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b' ' {
            i += 1;
            continue;
        }
        if b == b'\t' {
            return Err(Diagnostic::new(
                "E1001",
                FailureClass::LexIndent,
                Span::new(line_start + i, line_start + i + 1, line_no, i + 1),
                "spaces only",
                "tab character",
                "replace tabs with 4 spaces",
            ));
        }
        if b == b'#' {
            comments.push(Comment {
                line: line_no,
                col: i + 1,
                text: String::from(&raw[i..]),
            });
            break;
        }
        if b == b'"' {
            let start = i;
            i += 1;
            let mut val = String::new();
            let mut closed = false;
            while i < bytes.len() {
                if bytes[i] == b'"' {
                    i += 1;
                    closed = true;
                    break;
                }
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    val.push(bytes[i] as char);
                } else {
                    val.push(bytes[i] as char);
                }
                i += 1;
            }
            if !closed {
                return Err(Diagnostic::new(
                    "E1011",
                    FailureClass::LexLiteral,
                    Span::new(line_start + start, line_start + i, line_no, start + 1),
                    "closing '\"'",
                    "end of line",
                    "close the string literal with '\"'",
                ));
            }
            tokens.push(Token {
                kind: TokenKind::StrLit(val),
                span: Span::new(line_start + start, line_start + i, line_no, start + 1),
            });
            continue;
        }

        let col = i + 1;
        let rem = &bytes[i..];

        // Three-character operators
        if rem.starts_with(b"<<=") {
            tokens.push(Token {
                kind: TokenKind::Sym("<<="),
                span: Span::new(line_start + i, line_start + i + 3, line_no, col),
            });
            i += 3;
            continue;
        }
        if rem.starts_with(b">>=") {
            tokens.push(Token {
                kind: TokenKind::Sym(">>="),
                span: Span::new(line_start + i, line_start + i + 3, line_no, col),
            });
            i += 3;
            continue;
        }

        // Two-character operators
        let two: Option<&'static str> = if rem.starts_with(b":=") {
            Some(":=")
        } else if rem.starts_with(b"->") {
            Some("->")
        } else if rem.starts_with(b"==") {
            Some("==")
        } else if rem.starts_with(b"!=") {
            Some("!=")
        } else if rem.starts_with(b"<=") {
            Some("<=")
        } else if rem.starts_with(b">=") {
            Some(">=")
        } else if rem.starts_with(b"<<") {
            Some("<<")
        } else if rem.starts_with(b">>") {
            Some(">>")
        } else if rem.starts_with(b"+=") {
            Some("+=")
        } else if rem.starts_with(b"-=") {
            Some("-=")
        } else if rem.starts_with(b"*=") {
            Some("*=")
        } else if rem.starts_with(b"/=") {
            Some("/=")
        } else if rem.starts_with(b"%=") {
            Some("%=")
        } else if rem.starts_with(b"&=") {
            Some("&=")
        } else if rem.starts_with(b"|=") {
            Some("|=")
        } else if rem.starts_with(b"^=") {
            Some("^=")
        } else {
            None
        };
        if let Some(op) = two {
            tokens.push(Token {
                kind: TokenKind::Sym(op),
                span: Span::new(line_start + i, line_start + i + 2, line_no, col),
            });
            i += 2;
            continue;
        }

        // Single-character symbols
        let one: Option<&'static str> = match b {
            b'+' => Some("+"),
            b'-' => Some("-"),
            b'*' => Some("*"),
            b'/' => Some("/"),
            b'%' => Some("%"),
            b'&' => Some("&"),
            b'|' => Some("|"),
            b'^' => Some("^"),
            b'~' => Some("~"),
            b'!' => Some("!"),
            b'=' => Some("="),
            b'<' => Some("<"),
            b'>' => Some(">"),
            b'(' => Some("("),
            b')' => Some(")"),
            b',' => Some(","),
            b':' => Some(":"),
            b'.' => Some("."),
            b'[' => Some("["),
            b']' => Some("]"),
            b';' => Some(";"),
            b'{' => Some("{"),
            b'}' => Some("}"),
            _ => None,
        };
        if let Some(op) = one {
            tokens.push(Token {
                kind: TokenKind::Sym(op),
                span: Span::new(line_start + i, line_start + i + 1, line_no, col),
            });
            i += 1;
            continue;
        }

        // Integer literal
        if b.is_ascii_digit() {
            let (base, dstart) = if b == b'0' && i + 1 < bytes.len() {
                match bytes[i + 1] {
                    b'x' | b'X' => (16, i + 2),
                    b'b' | b'B' => (2, i + 2),
                    b'o' | b'O' => (8, i + 2),
                    _ => (10, i),
                }
            } else {
                (10, i)
            };
            let (val, end) = scan_digits(bytes, dstart, base, line_no, 0).map_err(|mut d| {
                d.span.start += line_start;
                d.span.end += line_start;
                d
            })?;
            tokens.push(Token {
                kind: TokenKind::IntLit(val),
                span: Span::new(line_start + i, line_start + end, line_no, col),
            });
            i = end;
            continue;
        }

        // Identifier / keyword
        if is_ident_start(b) {
            let start = i;
            i += 1;
            while i < bytes.len() && is_ident_cont(bytes[i]) {
                i += 1;
            }
            let text = &raw[start..i];
            let kind = if is_keyword(text) {
                TokenKind::Kw(String::from(text))
            } else {
                TokenKind::Ident(String::from(text))
            };
            tokens.push(Token {
                kind,
                span: Span::new(line_start + start, line_start + i, line_no, col),
            });
            continue;
        }

        return Err(Diagnostic::new(
            "E1010",
            FailureClass::LexChar,
            Span::new(line_start + i, line_start + i + 1, line_no, col),
            "valid token character",
            alloc::format!("'{}'", b as char),
            "remove unexpected character",
        ));
    }
    Ok(())
}

/// Lex a complete source string using strict 4-space indentation rules.
pub fn lex(src: &str) -> Result<LexOutput, Diagnostic> {
    let mut tokens = Vec::new();
    let mut comments = Vec::new();
    let mut indent_stack: Vec<usize> = vec![0];
    let mut line_start = 0usize;

    for (idx, raw_line) in src.split('\n').enumerate() {
        let line_no = idx + 1;
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let bytes = line.as_bytes();
        let mut spaces = 0usize;
        while spaces < bytes.len() && bytes[spaces] == b' ' {
            spaces += 1;
        }
        if spaces < bytes.len() && bytes[spaces] == b'\t' {
            return Err(Diagnostic::new(
                "E1001",
                FailureClass::LexIndent,
                Span::new(line_start + spaces, line_start + spaces + 1, line_no, spaces + 1),
                "4-space indentation (no tabs)",
                "tab character",
                "replace tabs with 4 spaces per indent level",
            ));
        }
        // Blank line
        if spaces == bytes.len() {
            line_start += raw_line.len() + 1;
            continue;
        }
        // Comment-only line (ignored for indentation scope)
        if bytes[spaces] == b'#' {
            comments.push(Comment {
                line: line_no,
                col: spaces + 1,
                text: String::from(&line[spaces..]),
            });
            line_start += raw_line.len() + 1;
            continue;
        }
        if spaces % 4 != 0 {
            return Err(Diagnostic::new(
                "E1008",
                FailureClass::LexIndent,
                Span::new(line_start, line_start + spaces, line_no, spaces + 1),
                "indentation multiple of 4 spaces",
                alloc::format!("{} spaces", spaces),
                "indent with exact multiples of 4 spaces",
            ));
        }

        let top = *indent_stack.last().unwrap_or(&0);
        if spaces > top {
            indent_stack.push(spaces);
            tokens.push(Token {
                kind: TokenKind::Indent,
                span: Span::new(line_start, line_start + spaces, line_no, 1),
            });
        } else if spaces < top {
            while let Some(&cur) = indent_stack.last() {
                if cur == spaces {
                    break;
                }
                if cur > spaces {
                    indent_stack.pop();
                    tokens.push(Token {
                        kind: TokenKind::Dedent,
                        span: Span::new(line_start, line_start + spaces, line_no, 1),
                    });
                } else {
                    return Err(Diagnostic::new(
                        "E1009",
                        FailureClass::LexIndent,
                        Span::new(line_start, line_start + spaces, line_no, spaces + 1),
                        "dedent matching an open indent level",
                        alloc::format!("column {}", spaces),
                        "align dedent to a previous 4-space block column",
                    ));
                }
            }
            if indent_stack.last().copied() != Some(spaces) {
                return Err(Diagnostic::new(
                    "E1009",
                    FailureClass::LexIndent,
                    Span::new(line_start, line_start + spaces, line_no, spaces + 1),
                    "dedent matching an open indent level",
                    alloc::format!("column {}", spaces),
                    "align dedent to a previous 4-space block column",
                ));
            }
        }

        lex_line_body(line, line_no, line_start, spaces, &mut tokens, &mut comments)?;
        tokens.push(Token {
            kind: TokenKind::Newline,
            span: Span::new(line_start + line.len(), line_start + line.len(), line_no, line.len() + 1),
        });
        line_start += raw_line.len() + 1;
    }

    let eof_span = Span::new(src.len(), src.len(), src.lines().count().max(1), 1);
    while indent_stack.len() > 1 {
        indent_stack.pop();
        tokens.push(Token {
            kind: TokenKind::Dedent,
            span: eof_span,
        });
    }
    tokens.push(Token {
        kind: TokenKind::Eof,
        span: eof_span,
    });
    Ok(LexOutput { tokens, comments })
}
