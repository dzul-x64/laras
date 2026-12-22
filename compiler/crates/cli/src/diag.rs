//! One diagnostic structure and one stable code catalog for the v0.6 CLI.
//!
//! Spans are 1-based, columns are UTF-8 byte offsets and the end is exclusive.
//! `SrcSpan` intentionally compares equal to any other span: AST structural
//! equality must ignore spans (DX07), and keeping the span out of `PartialEq`
//! lets the production AST derive equality without a parallel shape walker.

use std::fmt;

#[derive(Clone, Copy, Debug, Default, Hash)]
pub struct SrcSpan {
    pub line: usize,
    pub column: usize,
    pub end_column: usize,
}

impl SrcSpan {
    pub const fn new(line: usize, column: usize, end_column: usize) -> Self {
        Self {
            line,
            column,
            end_column,
        }
    }
}

impl PartialEq for SrcSpan {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for SrcSpan {}

/// Structured payload carried by a `ProjErr` when a source location exists.
#[derive(Clone, Debug)]
pub struct DiagData {
    pub code: &'static str,
    pub span: SrcSpan,
    pub cause: String,
}

/// Stable catalog shared by `laras explain` and structured diagnostics.
pub struct CodeInfo {
    pub code: &'static str,
    pub cause: &'static str,
    pub fix: &'static str,
}

pub const CATALOG: &[CodeInfo] = &[
    CodeInfo {
        code: "WRITE",
        cause: "cannot assign to an immutable binding",
        fix: "declare the binding with 'mut' (mut x := ...) or drop the assignment",
    },
    CodeInfo {
        code: "SCOPE",
        cause: "a match arm payload binding exists only inside that arm",
        fix: "use the binding inside the arm that introduced it, or return from that arm",
    },
    CodeInfo {
        code: "RESULT",
        cause: "a fallible Result value must be matched or transferred exactly once on every normal path",
        fix: "match the Result (ok/err) or transfer it to a Result parameter or return",
    },
];

pub fn lookup(code: &str) -> Option<&'static CodeInfo> {
    CATALOG.iter().find(|c| c.code == code)
}

pub fn explain(code: &str) -> Option<String> {
    lookup(code).map(|c| format!("{}: {}\nfix: {}\n", c.code, c.cause, c.fix))
}

fn escape_into(out: &mut String, s: &str) {
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
}

/// Single-line JSON object, no machine path, no ANSI, schema 1.
pub fn render_json(code: &str, span: SrcSpan, cause: &str) -> String {
    let mut out = String::from("{\"schema\":1,\"severity\":\"error\",\"code\":\"");
    escape_into(&mut out, code);
    out.push_str("\",\"path\":\"src/app/main.laras\",\"line\":");
    out.push_str(&span.line.to_string());
    out.push_str(",\"column\":");
    out.push_str(&span.column.to_string());
    out.push_str(",\"end_line\":");
    out.push_str(&span.line.to_string());
    out.push_str(",\"end_column\":");
    out.push_str(&span.end_column.to_string());
    out.push_str(",\"message\":\"");
    escape_into(&mut out, cause);
    out.push_str("\"}");
    out
}

/// Text form keeps the historical `PROJECT_ERR <code>:` prefix and adds the
/// readable location.
pub fn render_text(code: &str, span: SrcSpan, cause: &str) -> String {
    format!(
        "PROJECT_ERR {}: src/app/main.laras:{}:{}-{}: {}",
        code, span.line, span.column, span.end_column, cause
    )
}

impl fmt::Display for SrcSpan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}-{}", self.line, self.column, self.end_column)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_escapes_and_is_single_line() {
        let s = render_json(
            "WRITE",
            SrcSpan::new(3, 5, 6),
            "quote \" backslash \\ tab \t and \u{1} control",
        );
        assert!(!s.contains('\n'));
        assert!(s.contains("\\\""));
        assert!(s.contains("\\\\"));
        assert!(s.contains("\\t"));
        assert!(s.contains("\\u0001"));
        assert!(s.contains("\"line\":3,\"column\":5,\"end_line\":3,\"end_column\":6"));
        assert!(!s.contains("/home/"));
    }

    #[test]
    fn similar_locations_stay_distinct_in_text() {
        let a = render_text("WRITE", SrcSpan::new(3, 5, 6), "cause");
        let b = render_text("WRITE", SrcSpan::new(3, 15, 16), "cause");
        assert_ne!(a, b);
        assert!(a.starts_with("PROJECT_ERR WRITE: "));
    }

    #[test]
    fn catalog_explains_each_code() {
        for code in ["WRITE", "SCOPE", "RESULT"] {
            let text = explain(code).expect("catalog entry");
            assert!(text.contains(code));
            assert!(text.contains("fix:"));
        }
        assert!(explain("NOPE").is_none());
    }
}
