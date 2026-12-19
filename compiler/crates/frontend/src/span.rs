use alloc::string::String;
use core::fmt;

/// Byte range and 1-indexed line/column location in a source file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
    pub line: usize,
    pub col: usize,
}

impl Span {
    pub const fn new(start: usize, end: usize, line: usize, col: usize) -> Self {
        Self {
            start,
            end,
            line,
            col,
        }
    }
}

/// Stable failure classes shared with the M01 Lean checker and fixture manifest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureClass {
    LexIndent,
    LexLiteral,
    LexChar,
    ParseBlock,
    ParseSyntax,
    ParseAmbig,
}

impl FailureClass {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LexIndent => "LEX_INDENT",
            Self::LexLiteral => "LEX_LITERAL",
            Self::LexChar => "LEX_CHAR",
            Self::ParseBlock => "PARSE_BLOCK",
            Self::ParseSyntax => "PARSE_SYNTAX",
            Self::ParseAmbig => "PARSE_AMBIG",
        }
    }
}

/// Structured diagnostic with stable ID, failure class, source span, expected
/// condition, observation, and recovery hint.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub id: &'static str,
    pub class: FailureClass,
    pub span: Span,
    pub expected: &'static str,
    pub observed: String,
    pub recovery: &'static str,
}

impl Diagnostic {
    pub fn new(
        id: &'static str,
        class: FailureClass,
        span: Span,
        expected: &'static str,
        observed: impl Into<String>,
        recovery: &'static str,
    ) -> Self {
        Self {
            id,
            class,
            span,
            expected,
            observed: observed.into(),
            recovery,
        }
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "REJECT {} [{}] line {}:{} expected {}; got {} (hint: {})",
            self.class.as_str(),
            self.id,
            self.span.line,
            self.span.col,
            self.expected,
            self.observed,
            self.recovery
        )
    }
}
