//! LARAS v0.6 Language Abstractions pipeline (`profile=0.6`).
//! Implements named unions, Option<T>, Result<T, E>, exhaustive match,
//! and explicit-type-arg generic functions with cross-module monomorphization
//! and deduplication. Reuses shared `laras_semantic::borrow`, separate `ET_REL`
//! compilation, and static Linux x86-64 ELF validation.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use laras_encode::elf::{emit_elf64_rel_full, validate_elf64_rel_full};
use laras_encode::target::resolve_target;
use laras_frontend::ast::{BinOp, ScalarType, UnOp};
use laras_link::validate_elf64_exec_multi;
use laras_mir::{lower_sir_module_to_mir, validate_mir_module, BASELINE64};
use laras_regalloc::linear::{alloc_fn, validate_alloc, AllocConfig, ValidatedAlloc};
use laras_semantic::borrow::{check_borrow_cfg, BorrowCfg, BorrowCfgNode};
use laras_semantic::types::{in_range, is_int_type, TrapReason};
use laras_sir::ir::{BlockId, SirBlock, SirFn, SirInstr, SirModule, SirTerm, SlotId, StackObjSpec};
use laras_sir::validate_sir_module;

use crate::codegen::{compile_module_object, emit_project_start_stub_obj, ModuleFnMeta};
use crate::diag::SrcSpan;
use crate::project::{
    atomic_publish, collect_snapshot, mangle_fn, verify_lock, write_evidence_copy, CanonicalModId,
    ProjErr,
};
use crate::sysroot::verify_and_collect_sysroot;

pub const MAX_MONO_CHAIN: usize = 64;
pub const MAX_MONO_KEYS: usize = 4096;

const V06_REQUIRED_KEYS: &[&str] = &[
    "profile", "target", "os", "abi", "features", "opt", "root", "kind", "entry", "policy", "dep",
    "native", "caps",
];

// ---------------------------------------------------------------------------
// Manifest
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct V06Manifest {
    pub target: String,
    pub root: String,
}

pub fn parse_v06_manifest(text: &str) -> Result<V06Manifest, ProjErr> {
    if text.contains('\r') {
        return Err(ProjErr::err("MANIFEST", "CRLF line endings forbidden in laras.mod"));
    }
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    let total_lines = text.split('\n').count();
    for (idx, line) in text.split('\n').enumerate() {
        if line.is_empty() {
            if idx + 1 == total_lines {
                continue;
            }
            return Err(ProjErr::err("MANIFEST", format!("blank line at {}", idx + 1)));
        }
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| ProjErr::err("MANIFEST", format!("missing '=' at line {}", idx + 1)))?;
        if !V06_REQUIRED_KEYS.contains(&k) {
            return Err(ProjErr::err("MANIFEST", format!("foreign key '{}' in laras.mod", k)));
        }
        if map.contains_key(k) {
            return Err(ProjErr::err("MANIFEST", format!("duplicate key '{}' in laras.mod", k)));
        }
        map.insert(k.to_string(), v.to_string());
    }
    for &k in V06_REQUIRED_KEYS {
        if !map.contains_key(k) {
            return Err(ProjErr::err("MANIFEST", format!("missing required key '{}'", k)));
        }
    }
    let target = map["target"].clone();
    if target != "baseline64" {
        return Err(ProjErr::policy(format!(
            "ERR_POLICY_DEFERRED_TARGET target '{}' unsupported",
            target
        )));
    }
    if !map["features"].trim().is_empty() {
        return Err(ProjErr::policy("ERR_POLICY features must be empty for profile 0.6"));
    }
    if map["profile"] != "0.6" {
        return Err(ProjErr::err("MANIFEST", format!("unsupported profile '{}'", map["profile"])));
    }
    if map["os"] != "linux" {
        return Err(ProjErr::err("MANIFEST", format!("unsupported os '{}'", map["os"])));
    }
    if map["abi"] != "sysv64" {
        return Err(ProjErr::err("MANIFEST", format!("unsupported abi '{}'", map["abi"])));
    }
    if map["opt"] != "none" {
        return Err(ProjErr::err("MANIFEST", format!("unsupported opt '{}'", map["opt"])));
    }
    if map["policy"] != "experimental" {
        return Err(ProjErr::err("MANIFEST", format!("unsupported policy '{}'", map["policy"])));
    }
    if map["kind"] != "exe" {
        return Err(ProjErr::err("MANIFEST", "profile 0.6 requires kind=exe"));
    }
    if map["entry"] != "app.main" {
        return Err(ProjErr::err("ENTRY", "profile 0.6 requires entry=app.main"));
    }
    if !map["dep"].is_empty() {
        return Err(ProjErr::policy("profile 0.6 forbids external dependencies"));
    }
    if !map["native"].is_empty() {
        return Err(ProjErr::policy("profile 0.6 forbids native libraries"));
    }
    if !map["caps"].is_empty() {
        return Err(ProjErr::policy("profile 0.6 requires empty caps"));
    }
    let root = map["root"].clone();
    if root.is_empty() || root.contains("..") || root.starts_with('/') {
        return Err(ProjErr::err("MANIFEST", "invalid root path"));
    }
    Ok(V06Manifest { target, root })
}

// ---------------------------------------------------------------------------
// Types & Single Shared ADT Layout
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum V6TypeExpr {
    Scalar(ScalarType),
    Named(String),
    QualNamed(String, String), // mod.Type
    Option(Box<V6TypeExpr>),
    Result(Box<V6TypeExpr>, Box<V6TypeExpr>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum V6Type {
    Scalar(ScalarType),
    Union { mod_id: String, name: String },
    Option(Box<V6Type>),
    Result { ok: Box<V6Type>, err: Box<V6Type> },
}

impl PartialOrd for V6Type {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for V6Type {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.mangle().cmp(&other.mangle())
    }
}

impl V6Type {
    pub fn is_adt(&self) -> bool {
        matches!(
            self,
            V6Type::Union { .. } | V6Type::Option(_) | V6Type::Result { .. }
        )
    }

    pub fn is_result(&self) -> bool {
        matches!(self, V6Type::Result { .. })
    }

    /// Structural depth used for growth/cycle detection during monomorphization.
    pub fn depth(&self) -> usize {
        match self {
            V6Type::Scalar(_) | V6Type::Union { .. } => 1,
            V6Type::Option(t) => 1usize.saturating_add(t.depth()),
            V6Type::Result { ok, err } => 1usize.saturating_add(ok.depth().max(err.depth())),
        }
    }

    pub fn mangle(&self) -> String {
        match self {
            V6Type::Scalar(s) => s.as_str().to_string(),
            V6Type::Union { mod_id, name } => format!("u{}_{}", mod_id.replace('.', "_"), name),
            V6Type::Option(t) => format!("opt_{}", t.mangle()),
            V6Type::Result { ok, err } => format!("res_{}__{}", ok.mangle(), err.mangle()),
        }
    }

    pub fn display_name(&self) -> String {
        match self {
            V6Type::Scalar(s) => s.as_str().to_string(),
            V6Type::Union { mod_id, name } => format!("{}.{}", mod_id, name),
            V6Type::Option(t) => format!("Option<{}>", t.display_name()),
            V6Type::Result { ok, err } => format!("Result<{}, {}>", ok.display_name(), err.display_name()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantLayout {
    pub name: String,
    pub tag: u64,
    pub payload: Option<V6Type>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdtLayout {
    pub size: u32,
    pub align: u32,
    pub variants: Vec<VariantLayout>,
}

pub fn round_up_8(n: u64) -> Result<u64, ProjErr> {
    let rem = n % 8;
    if rem == 0 {
        Ok(n)
    } else {
        n.checked_add(8 - rem)
            .ok_or_else(|| ProjErr::err("LAYOUT", "ADT size overflow"))
    }
}

pub fn type_size_bytes(mods: &BTreeMap<String, V6Mod>, ty: &V6Type) -> Result<u64, ProjErr> {
    match ty {
        V6Type::Scalar(ScalarType::Void) => Ok(0),
        V6Type::Scalar(ScalarType::U8) | V6Type::Scalar(ScalarType::Bool) => Ok(1),
        V6Type::Scalar(_) => Ok(8),
        V6Type::Union { .. } | V6Type::Option(_) | V6Type::Result { .. } => {
            Ok(compute_adt_layout(mods, ty)?.size as u64)
        }
    }
}

/// Single shared ADT layout definition used by construction, copy, match, and validation.
/// Layout: tag (u64) at offset 0, active payload at offset 8, total rounded to multiple of 8, align 8.
/// Empty-only union has size 8 bytes.
pub fn compute_adt_layout(mods: &BTreeMap<String, V6Mod>, ty: &V6Type) -> Result<AdtLayout, ProjErr> {
    let raw_variants: Vec<(String, Option<V6Type>)> = match ty {
        V6Type::Option(inner) => vec![
            (String::from("some"), Some((**inner).clone())),
            (String::from("none"), None),
        ],
        V6Type::Result { ok, err } => vec![
            (String::from("ok"), Some((**ok).clone())),
            (String::from("err"), Some((**err).clone())),
        ],
        V6Type::Union { mod_id, name } => {
            let m = mods
                .get(mod_id)
                .ok_or_else(|| ProjErr::err("TYPE", format!("unknown module '{}'", mod_id)))?;
            let ud = m
                .unions
                .get(name)
                .ok_or_else(|| ProjErr::err("TYPE", format!("unknown union '{}.{}'", mod_id, name)))?;
            let mut vs = Vec::with_capacity(ud.variants.len());
            for v in &ud.variants {
                let pty = match &v.payload {
                    Some(te) => Some(resolve_type_expr(mods, mod_id, &BTreeMap::new(), te)?),
                    None => None,
                };
                vs.push((v.name.clone(), pty));
            }
            vs
        }
        _ => return Err(ProjErr::err("LAYOUT", "compute_adt_layout called on non-ADT")),
    };

    let mut max_payload: u64 = 0;
    let mut variants = Vec::with_capacity(raw_variants.len());
    for (idx, (name, payload)) in raw_variants.into_iter().enumerate() {
        if let Some(ref pty) = payload {
            let sz = type_size_bytes(mods, pty)?;
            if sz > max_payload {
                max_payload = sz;
            }
        }
        variants.push(VariantLayout {
            name,
            tag: idx as u64,
            payload,
        });
    }

    let raw_total = 8u64
        .checked_add(max_payload)
        .ok_or_else(|| ProjErr::err("LAYOUT", "ADT layout size overflow"))?;
    let total = round_up_8(raw_total)?;
    let size_u32 = u32::try_from(total)
        .map_err(|_| ProjErr::err("LAYOUT", "ADT layout exceeds u32 size limit"))?;
    Ok(AdtLayout {
        size: size_u32,
        align: 8,
        variants,
    })
}

/// Validates a raw tag against the variant count before any payload access.
pub fn validate_adt_tag(tag: u64, variant_count: usize) -> Result<usize, &'static str> {
    if variant_count == 0 {
        return Err("TAG: union has zero variants");
    }
    if tag >= variant_count as u64 {
        return Err("TAG: discriminant out of domain");
    }
    Ok(tag as usize)
}

// ---------------------------------------------------------------------------
// AST & Module structures
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct V6Variant {
    pub name: String,
    pub payload: Option<V6TypeExpr>,
    pub line: SrcSpan,
}

#[derive(Clone, Debug, PartialEq)]
pub struct V6UnionDecl {
    is_pub: bool,
    name: String,
    variants: Vec<V6Variant>,
}

#[derive(Clone, Debug, PartialEq)]
struct V6FnDecl {
    is_pub: bool,
    name: String,
    type_params: Vec<String>,
    params: Vec<(String, V6TypeExpr)>,
    ret_ty: Option<V6TypeExpr>,
    body: Vec<V6Stmt>,
}

#[derive(Clone, Debug, PartialEq)]
enum V6Expr {
    IntLit(i128),
    BoolLit(bool),
    Var { name: String, span: SrcSpan },
    Some(Box<V6Expr>),
    NoneLit,
    Ok(Box<V6Expr>),
    Err(Box<V6Expr>),
    Ctor {
        mod_alias: Option<String>,
        union_name: String,
        variant: String,
        payload: Option<Box<V6Expr>>,
    },
    Call {
        callee_mod: Option<String>,
        fn_name: String,
        type_args: Vec<V6TypeExpr>,
        args: Vec<V6Expr>,
    },
    Cast(Box<V6Expr>, V6TypeExpr),
    Unary(UnOp, Box<V6Expr>),
    Binary(BinOp, Box<V6Expr>, Box<V6Expr>),
}

#[derive(Clone, Debug, PartialEq)]
struct MatchArm {
    variant: String,
    bind: Option<String>,
    body: Vec<V6Stmt>,
    line: SrcSpan,
}

#[derive(Clone, Debug, PartialEq)]
enum V6Stmt {
    Decl {
        is_mut: bool,
        name: String,
        name_span: SrcSpan,
        ty: Option<V6TypeExpr>,
        init: V6Expr,
        line: SrcSpan,
    },
    Assign {
        name: String,
        name_span: SrcSpan,
        val: V6Expr,
        line: SrcSpan,
    },
    Return(Option<V6Expr>, SrcSpan),
    If {
        branches: Vec<(V6Expr, Vec<V6Stmt>, SrcSpan)>,
        else_body: Option<(Vec<V6Stmt>, SrcSpan)>,
        line: SrcSpan,
    },
    While {
        cond: V6Expr,
        body: Vec<V6Stmt>,
        line: SrcSpan,
    },
    Break(SrcSpan),
    Continue(SrcSpan),
    Match {
        scrutinee: V6Expr,
        arms: Vec<MatchArm>,
        line: SrcSpan,
    },
    Expr(V6Expr, SrcSpan),
}

/// Source comment trivia kept for the formatter. `inline` marks a comment that
/// followed code on the same line; `level` is the block depth of a standalone
/// comment, derived from the lexer's own indentation stack so trailing comments
/// are not re-attributed to the next node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    pub line: usize,
    pub level: usize,
    pub text: String,
    pub inline: bool,
}

/// Source order of top-level items (maps alone would reorder the file).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct V6ItemRef {
    pub kind: V6ItemKind,
    pub line: SrcSpan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum V6ItemKind {
    Import(String),
    Const(String),
    Union(String),
    Fn(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct V6Mod {
    pub id: String,
    pub canon_id: CanonicalModId,
    pub imports: BTreeSet<String>,
    pub consts: BTreeMap<String, (bool, V6TypeExpr, i128)>,
    pub unions: BTreeMap<String, V6UnionDecl>,
    pub fns: BTreeMap<String, V6FnDecl>,
    pub comments: Vec<Comment>,
    pub item_order: Vec<V6ItemRef>,
}

// ---------------------------------------------------------------------------
// Lexer (with contextual `>>` splitting support in type arg lists)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
enum TokKind {
    Ident(String),
    Int(i128),
    Newline,
    Indent,
    Dedent,
    Colon,
    ColonEq,
    Eq,
    EqEq,
    BangEq,
    Lt,
    LtEq,
    Gt,
    GtEq,
    LtLt,
    GtGt,
    Plus,
    Minus,
    Arrow,
    Star,
    Slash,
    Percent,
    Amp,
    AmpAmp,
    Pipe,
    PipePipe,
    Caret,
    Bang,
    LParen,
    RParen,
    Comma,
    Dot,
    Eof,
}

#[derive(Clone, Debug)]
struct Tok {
    kind: TokKind,
    line: usize,
    col: usize,
    end: usize,
}

fn lex_v6(src: &str) -> Result<(Vec<Tok>, Vec<Comment>), ProjErr> {
    let mut toks = Vec::new();
    let mut comments: Vec<Comment> = Vec::new();
    let mut indents: Vec<usize> = vec![0];
    let mut paren_depth: usize = 0;

    for (line_idx, raw_line) in src.lines().enumerate() {
        let line_no = line_idx + 1;
        let line = raw_line.trim_end_matches('\r');
        // Split comment trivia from code; the formatter needs the trivia.
        let hash = line.find('#');
        let slash = line.find("//");
        let cut = match (hash, slash) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        let (code, comment) = match cut {
            Some(i) => (&line[..i], Some(&line[i..])),
            None => (line, None),
        };
        if let Some(text) = comment {
            let spaces = line.bytes().take_while(|b| *b == b' ').count();
            // Depth from the lexer's own stack: exact matches win, a comment
            // deeper than the current block belongs to the upcoming block,
            // and a comment above the current top belongs to the enclosing one.
            let level = match indents.iter().position(|&v| v == spaces) {
                Some(i) => i,
                None => indents.iter().take_while(|&&v| v < spaces).count(),
            };
            comments.push(Comment {
                line: line_no,
                level,
                text: text.trim_end().to_string(),
                inline: !code.trim().is_empty(),
            });
        }
        let trimmed = code.trim();
        if trimmed.is_empty() {
            continue;
        }
        if paren_depth == 0 {
            let spaces = code.bytes().take_while(|b| *b == b' ').count();
            if code.as_bytes().get(spaces) == Some(&b'\t') {
                return Err(ProjErr::err("PARSE", format!("tabs not allowed at line {}", line_no)));
            }
            let cur = *indents.last().unwrap();
            if spaces > cur {
                indents.push(spaces);
                toks.push(Tok {
                    kind: TokKind::Indent,
                    line: line_no,
                    col: 0,
                    end: 0,
                });
            } else if spaces < cur {
                while let Some(&top) = indents.last() {
                    if top > spaces {
                        indents.pop();
                        toks.push(Tok {
                            kind: TokKind::Dedent,
                            line: line_no,
                            col: 0,
                            end: 0,
                        });
                    } else {
                        break;
                    }
                }
                if *indents.last().unwrap() != spaces {
                    return Err(ProjErr::err("PARSE", format!("bad indentation at line {}", line_no)));
                }
            }
        }

        let bytes = code.as_bytes();
        let mut i = code.bytes().take_while(|b| *b == b' ').count();
        while i < bytes.len() {
            let b = bytes[i];
            if b == b' ' || b == b'\t' {
                i += 1;
                continue;
            }
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let s = &code[start..i];
                toks.push(Tok {
                    kind: TokKind::Ident(s.to_string()),
                    line: line_no,
                    col: start + 1,
                    end: i + 1,
                });
                continue;
            }
            if b.is_ascii_digit() {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let s = code[start..i].replace('_', "");
                let val = if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
                    i128::from_str_radix(h, 16)
                } else {
                    s.parse::<i128>()
                }
                .map_err(|_| ProjErr::err("PARSE", format!("invalid int '{}' at line {}", s, line_no)))?;
                toks.push(Tok {
                    kind: TokKind::Int(val),
                    line: line_no,
                    col: start + 1,
                    end: i + 1,
                });
                continue;
            }
            let start = i;
            let two = if i + 1 < bytes.len() {
                Some((b, bytes[i + 1]))
            } else {
                None
            };
            let kind = match two {
                Some((b':', b'=')) => {
                    i += 2;
                    TokKind::ColonEq
                }
                Some((b'=', b'=')) => {
                    i += 2;
                    TokKind::EqEq
                }
                Some((b'!', b'=')) => {
                    i += 2;
                    TokKind::BangEq
                }
                Some((b'<', b'=')) => {
                    i += 2;
                    TokKind::LtEq
                }
                Some((b'>', b'=')) => {
                    i += 2;
                    TokKind::GtEq
                }
                Some((b'<', b'<')) => {
                    i += 2;
                    TokKind::LtLt
                }
                Some((b'>', b'>')) => {
                    i += 2;
                    TokKind::GtGt
                }
                Some((b'-', b'>')) => {
                    i += 2;
                    TokKind::Arrow
                }
                Some((b'&', b'&')) => {
                    i += 2;
                    TokKind::AmpAmp
                }
                Some((b'|', b'|')) => {
                    i += 2;
                    TokKind::PipePipe
                }
                _ => {
                    i += 1;
                    match b {
                        b':' => TokKind::Colon,
                        b'=' => TokKind::Eq,
                        b'<' => TokKind::Lt,
                        b'>' => TokKind::Gt,
                        b'+' => TokKind::Plus,
                        b'-' => TokKind::Minus,
                        b'*' => TokKind::Star,
                        b'/' => TokKind::Slash,
                        b'%' => TokKind::Percent,
                        b'&' => TokKind::Amp,
                        b'|' => TokKind::Pipe,
                        b'^' => TokKind::Caret,
                        b'!' => TokKind::Bang,
                        b'(' => {
                            paren_depth += 1;
                            TokKind::LParen
                        }
                        b')' => {
                            paren_depth = paren_depth.saturating_sub(1);
                            TokKind::RParen
                        }
                        b',' => TokKind::Comma,
                        b'.' => TokKind::Dot,
                        other => {
                            return Err(ProjErr::err(
                                "PARSE",
                                format!("unexpected char '{}' at line {}", other as char, line_no),
                            ));
                        }
                    }
                }
            };
            toks.push(Tok {
                kind,
                line: line_no,
                col: start + 1,
                end: i + 1,
            });
        }
        if paren_depth == 0 {
            toks.push(Tok {
                kind: TokKind::Newline,
                line: line_no,
                col: 0,
                end: 0,
            });
        }
    }

    while indents.len() > 1 {
        indents.pop();
        toks.push(Tok {
            kind: TokKind::Dedent,
            line: 0,
            col: 0,
            end: 0,
        });
    }
    toks.push(Tok {
        kind: TokKind::Eof,
        line: 0,
        col: 0,
        end: 0,
    });
    Ok((toks, comments))
}

// ---------------------------------------------------------------------------
// Parser
// ---------------------------------------------------------------------------

struct V6Parser {
    toks: Vec<Tok>,
    pos: usize,
    pending_gt: bool, // contextual split of `>>` into `>` + `>` in type arg lists
    comments: Vec<Comment>,
}

impl V6Parser {
    fn new(toks: Vec<Tok>, comments: Vec<Comment>) -> Self {
        Self {
            toks,
            pos: 0,
            pending_gt: false,
            comments,
        }
    }

    fn cur_span(&self) -> SrcSpan {
        match self.toks.get(self.pos) {
            Some(t) => SrcSpan::new(t.line, t.col.max(1), t.end.max(t.col + 1)),
            None => SrcSpan::default(),
        }
    }

    fn expect_ident_span(&mut self) -> Result<(String, SrcSpan), ProjErr> {
        let span = self.cur_span();
        match self.bump() {
            TokKind::Ident(s) => Ok((s, span)),
            other => Err(ProjErr::err(
                "PARSE",
                format!("expected identifier, got {:?} at line {}", other, self.line()),
            )),
        }
    }

    fn peek(&self) -> &TokKind {
        if self.pending_gt {
            return &TokKind::Gt;
        }
        self.toks.get(self.pos).map(|t| &t.kind).unwrap_or(&TokKind::Eof)
    }

    fn line(&self) -> usize {
        self.toks.get(self.pos).map(|t| t.line).unwrap_or(0)
    }

    fn bump(&mut self) -> TokKind {
        if self.pending_gt {
            self.pending_gt = false;
            return TokKind::Gt;
        }
        let k = self.peek().clone();
        if self.pos < self.toks.len() {
            self.pos += 1;
        }
        k
    }

    /// Consumes a closing `>` in type argument context, splitting `>>` contextually.
    fn expect_type_gt(&mut self) -> Result<(), ProjErr> {
        if self.pending_gt {
            self.pending_gt = false;
            return Ok(());
        }
        match self.peek().clone() {
            TokKind::Gt => {
                self.bump();
                Ok(())
            }
            TokKind::GtGt => {
                self.pos += 1;
                self.pending_gt = true;
                Ok(())
            }
            other => Err(ProjErr::err(
                "PARSE",
                format!("expected '>' in type args, got {:?} at line {}", other, self.line()),
            )),
        }
    }

    fn expect_ident(&mut self) -> Result<String, ProjErr> {
        match self.bump() {
            TokKind::Ident(s) => Ok(s),
            other => Err(ProjErr::err(
                "PARSE",
                format!("expected identifier, got {:?} at line {}", other, self.line()),
            )),
        }
    }

    fn expect(&mut self, want: TokKind) -> Result<(), ProjErr> {
        let got = self.bump();
        if got == want {
            Ok(())
        } else {
            Err(ProjErr::err(
                "PARSE",
                format!("expected {:?}, got {:?} at line {}", want, got, self.line()),
            ))
        }
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek(), TokKind::Newline) {
            self.bump();
        }
    }

    fn eat_kw(&mut self, kw: &str) -> bool {
        if let TokKind::Ident(s) = self.peek() {
            if s == kw {
                self.bump();
                return true;
            }
        }
        false
    }

    fn parse_type(&mut self) -> Result<V6TypeExpr, ProjErr> {
        let first = self.expect_ident()?;
        match first.as_str() {
            "u8" => Ok(V6TypeExpr::Scalar(ScalarType::U8)),
            "u64" => Ok(V6TypeExpr::Scalar(ScalarType::U64)),
            "bool" => Ok(V6TypeExpr::Scalar(ScalarType::Bool)),
            "void" => Ok(V6TypeExpr::Scalar(ScalarType::Void)),
            "Option" => {
                self.expect(TokKind::Lt)?;
                let inner = self.parse_type()?;
                self.expect_type_gt()?;
                Ok(V6TypeExpr::Option(Box::new(inner)))
            }
            "Result" => {
                self.expect(TokKind::Lt)?;
                let ok_t = self.parse_type()?;
                self.expect(TokKind::Comma)?;
                let err_t = self.parse_type()?;
                self.expect_type_gt()?;
                Ok(V6TypeExpr::Result(Box::new(ok_t), Box::new(err_t)))
            }
            _ => {
                if matches!(self.peek(), TokKind::Dot) {
                    self.bump();
                    let second = self.expect_ident()?;
                    Ok(V6TypeExpr::QualNamed(first, second))
                } else {
                    Ok(V6TypeExpr::Named(first))
                }
            }
        }
    }

    fn try_parse_type_args(&mut self) -> Option<Vec<V6TypeExpr>> {
        if !matches!(self.peek(), TokKind::Lt) {
            return None;
        }
        let saved_pos = self.pos;
        let saved_pgt = self.pending_gt;
        self.bump(); // consume '<'
        let mut targs = Vec::new();
        loop {
            match self.parse_type() {
                Ok(t) => targs.push(t),
                Err(_) => {
                    self.pos = saved_pos;
                    self.pending_gt = saved_pgt;
                    return None;
                }
            }
            if matches!(self.peek(), TokKind::Comma) {
                self.bump();
                continue;
            }
            break;
        }
        if self.expect_type_gt().is_err() {
            self.pos = saved_pos;
            self.pending_gt = saved_pgt;
            return None;
        }
        // Must be followed by '(' to be a generic call site.
        if matches!(self.peek(), TokKind::LParen) {
            Some(targs)
        } else {
            self.pos = saved_pos;
            self.pending_gt = saved_pgt;
            None
        }
    }

    fn parse_module(
        &mut self,
        mod_id: &str,
        canon_id: CanonicalModId,
    ) -> Result<V6Mod, ProjErr> {
        let mut m = V6Mod {
            id: mod_id.to_string(),
            canon_id,
            imports: BTreeSet::new(),
            consts: BTreeMap::new(),
            unions: BTreeMap::new(),
            fns: BTreeMap::new(),
            comments: Vec::new(),
            item_order: Vec::new(),
        };
        self.skip_newlines();
        while !matches!(self.peek(), TokKind::Eof) {
            let item_line = SrcSpan::new(self.line(), 0, 0);
            if self.eat_kw("import") {
                let imp = self.expect_ident()?;
                m.imports.insert(imp.clone());
                m.item_order.push(V6ItemRef {
                    kind: V6ItemKind::Import(imp),
                    line: item_line,
                });
                self.skip_newlines();
                continue;
            }
            let is_pub = self.eat_kw("pub");
            if self.eat_kw("union") {
                let name = self.expect_ident()?;
                self.expect(TokKind::Colon)?;
                self.skip_newlines();
                self.expect(TokKind::Indent)?;
                let mut variants = Vec::new();
                while !matches!(self.peek(), TokKind::Dedent | TokKind::Eof) {
                    let vline = self.cur_span();
                    let vname = self.expect_ident()?;
                    let payload = if matches!(self.peek(), TokKind::LParen) {
                        self.bump();
                        let t = self.parse_type()?;
                        self.expect(TokKind::RParen)?;
                        Some(t)
                    } else {
                        None
                    };
                    variants.push(V6Variant {
                        name: vname,
                        payload,
                        line: vline,
                    });
                    self.skip_newlines();
                }
                self.expect(TokKind::Dedent)?;
                if variants.is_empty() {
                    return Err(ProjErr::err("PARSE", format!("union '{}' has no variants", name)));
                }
                if m.unions.contains_key(&name) {
                    return Err(ProjErr::err("NAME", format!("duplicate union '{}'", name)));
                }
                m.unions.insert(name.clone(), V6UnionDecl { is_pub, name: name.clone(), variants });
                m.item_order.push(V6ItemRef {
                    kind: V6ItemKind::Union(name),
                    line: item_line,
                });
            } else if self.eat_kw("const") {
                let name = self.expect_ident()?;
                self.expect(TokKind::Colon)?;
                let ty = self.parse_type()?;
                self.expect(TokKind::Eq)?;
                let neg = if matches!(self.peek(), TokKind::Minus) {
                    self.bump();
                    true
                } else {
                    false
                };
                let val = match self.bump() {
                    TokKind::Int(n) => if neg { -n } else { n },
                    other => {
                        return Err(ProjErr::err(
                            "PARSE",
                            format!("expected integer const, got {:?}", other),
                        ));
                    }
                };
                m.consts.insert(name.clone(), (is_pub, ty, val));
                m.item_order.push(V6ItemRef {
                    kind: V6ItemKind::Const(name),
                    line: item_line,
                });
            } else if self.eat_kw("fn") {
                let name = self.expect_ident()?;
                let mut type_params = Vec::new();
                if matches!(self.peek(), TokKind::Lt) {
                    self.bump();
                    loop {
                        type_params.push(self.expect_ident()?);
                        if matches!(self.peek(), TokKind::Comma) {
                            self.bump();
                            continue;
                        }
                        break;
                    }
                    self.expect_type_gt()?;
                }
                self.expect(TokKind::LParen)?;
                let mut params = Vec::new();
                if !matches!(self.peek(), TokKind::RParen) {
                    loop {
                        let pn = self.expect_ident()?;
                        self.expect(TokKind::Colon)?;
                        let pt = self.parse_type()?;
                        params.push((pn, pt));
                        if matches!(self.peek(), TokKind::Comma) {
                            self.bump();
                            continue;
                        }
                        break;
                    }
                }
                self.expect(TokKind::RParen)?;
                let ret_ty = if matches!(self.peek(), TokKind::Arrow) {
                    self.bump();
                    Some(self.parse_type()?)
                } else {
                    None
                };
                self.expect(TokKind::Colon)?;
                let body = self.parse_block()?;
                if m.fns.contains_key(&name) {
                    return Err(ProjErr::err("NAME", format!("duplicate fn '{}'", name)));
                }
                m.fns.insert(
                    name.clone(),
                    V6FnDecl {
                        is_pub,
                        name: name.clone(),
                        type_params,
                        params,
                        ret_ty,
                        body,
                    },
                );
                m.item_order.push(V6ItemRef {
                    kind: V6ItemKind::Fn(name),
                    line: item_line,
                });
            } else {
                return Err(ProjErr::err(
                    "PARSE",
                    format!("unexpected top-level token {:?} at line {}", self.peek(), self.line()),
                ));
            }
            self.skip_newlines();
        }
        m.comments = std::mem::take(&mut self.comments);
        Ok(m)
    }

    fn parse_block(&mut self) -> Result<Vec<V6Stmt>, ProjErr> {
        self.skip_newlines();
        self.expect(TokKind::Indent)?;
        let mut stmts = Vec::new();
        while !matches!(self.peek(), TokKind::Dedent | TokKind::Eof) {
            stmts.push(self.parse_stmt()?);
            self.skip_newlines();
        }
        self.expect(TokKind::Dedent)?;
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<V6Stmt, ProjErr> {
        let line = SrcSpan::new(self.line(), 0, 0);
        if self.eat_kw("return") {
            if matches!(self.peek(), TokKind::Newline | TokKind::Dedent | TokKind::Eof) {
                return Ok(V6Stmt::Return(None, line));
            }
            return Ok(V6Stmt::Return(Some(self.parse_expr()?), line));
        }
        if self.eat_kw("break") {
            return Ok(V6Stmt::Break(line));
        }
        if self.eat_kw("continue") {
            return Ok(V6Stmt::Continue(line));
        }
        if self.eat_kw("if") {
            let cond = self.parse_expr()?;
            self.expect(TokKind::Colon)?;
            let body = self.parse_block()?;
            let mut branches = vec![(cond, body, line)];
            self.skip_newlines();
            while matches!(self.peek(), TokKind::Ident(s) if s == "elif") {
                let eline = SrcSpan::new(self.line(), 0, 0);
                self.bump();
                let c = self.parse_expr()?;
                self.expect(TokKind::Colon)?;
                let b = self.parse_block()?;
                branches.push((c, b, eline));
                self.skip_newlines();
            }
            let else_body = if matches!(self.peek(), TokKind::Ident(s) if s == "else") {
                let eline = SrcSpan::new(self.line(), 0, 0);
                self.bump();
                self.expect(TokKind::Colon)?;
                Some((self.parse_block()?, eline))
            } else {
                None
            };
            return Ok(V6Stmt::If {
                branches,
                else_body,
                line,
            });
        }
        if self.eat_kw("while") {
            let cond = self.parse_expr()?;
            self.expect(TokKind::Colon)?;
            let body = self.parse_block()?;
            return Ok(V6Stmt::While { cond, body, line });
        }
        if self.eat_kw("match") {
            let scrutinee = self.parse_expr()?;
            self.expect(TokKind::Colon)?;
            self.skip_newlines();
            self.expect(TokKind::Indent)?;
            let mut arms = Vec::new();
            while !matches!(self.peek(), TokKind::Dedent | TokKind::Eof) {
                let arm_line = SrcSpan::new(self.line(), 0, 0);
                let variant = self.expect_ident()?;
                let bind = if matches!(self.peek(), TokKind::LParen) {
                    self.bump();
                    let b = self.expect_ident()?;
                    self.expect(TokKind::RParen)?;
                    Some(b)
                } else {
                    None
                };
                self.expect(TokKind::Colon)?;
                let body = self.parse_block()?;
                arms.push(MatchArm {
                    variant,
                    bind,
                    body,
                    line: arm_line,
                });
                self.skip_newlines();
            }
            self.expect(TokKind::Dedent)?;
            return Ok(V6Stmt::Match {
                scrutinee,
                arms,
                line,
            });
        }
        if self.eat_kw("mut") {
            let (name, name_span) = self.expect_ident_span()?;
            let ty = if matches!(self.peek(), TokKind::Colon) {
                self.bump();
                Some(self.parse_type()?)
            } else {
                None
            };
            self.expect(TokKind::ColonEq)?;
            let init = self.parse_expr()?;
            return Ok(V6Stmt::Decl {
                is_mut: true,
                name,
                name_span,
                ty,
                init,
                line,
            });
        }
        // Lookahead for `name :=`, `name: T :=`, `name =`.
        if let TokKind::Ident(_) = self.peek() {
            let saved = self.pos;
            let (name, name_span) = self.expect_ident_span()?;
            if matches!(self.peek(), TokKind::ColonEq) {
                self.bump();
                let init = self.parse_expr()?;
                return Ok(V6Stmt::Decl {
                    is_mut: false,
                    name,
                    name_span,
                    ty: None,
                    init,
                    line,
                });
            }
            if matches!(self.peek(), TokKind::Colon) {
                self.bump();
                let ty = self.parse_type()?;
                self.expect(TokKind::ColonEq)?;
                let init = self.parse_expr()?;
                return Ok(V6Stmt::Decl {
                    is_mut: false,
                    name,
                    name_span,
                    ty: Some(ty),
                    init,
                    line,
                });
            }
            if matches!(self.peek(), TokKind::Eq) {
                self.bump();
                let val = self.parse_expr()?;
                return Ok(V6Stmt::Assign {
                    name,
                    name_span,
                    val,
                    line,
                });
            }
            self.pos = saved;
        }
        Ok(V6Stmt::Expr(self.parse_expr()?, line))
    }

    fn parse_expr(&mut self) -> Result<V6Expr, ProjErr> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<V6Expr, ProjErr> {
        let mut lhs = self.parse_and()?;
        while matches!(self.peek(), TokKind::PipePipe) || matches!(self.peek(), TokKind::Ident(s) if s == "or") {
            self.bump();
            let rhs = self.parse_and()?;
            lhs = V6Expr::Binary(BinOp::Or, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<V6Expr, ProjErr> {
        let mut lhs = self.parse_bitor()?;
        while matches!(self.peek(), TokKind::AmpAmp) || matches!(self.peek(), TokKind::Ident(s) if s == "and") {
            self.bump();
            let rhs = self.parse_bitor()?;
            lhs = V6Expr::Binary(BinOp::And, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_bitor(&mut self) -> Result<V6Expr, ProjErr> {
        let mut lhs = self.parse_bitxor()?;
        while matches!(self.peek(), TokKind::Pipe) {
            self.bump();
            let rhs = self.parse_bitxor()?;
            lhs = V6Expr::Binary(BinOp::BitOr, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_bitxor(&mut self) -> Result<V6Expr, ProjErr> {
        let mut lhs = self.parse_bitand()?;
        while matches!(self.peek(), TokKind::Caret) {
            self.bump();
            let rhs = self.parse_bitand()?;
            lhs = V6Expr::Binary(BinOp::BitXor, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_bitand(&mut self) -> Result<V6Expr, ProjErr> {
        let mut lhs = self.parse_eq()?;
        while matches!(self.peek(), TokKind::Amp) {
            self.bump();
            let rhs = self.parse_eq()?;
            lhs = V6Expr::Binary(BinOp::BitAnd, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_eq(&mut self) -> Result<V6Expr, ProjErr> {
        let mut lhs = self.parse_cmp()?;
        loop {
            let op = match self.peek() {
                TokKind::EqEq => BinOp::Eq,
                TokKind::BangEq => BinOp::Ne,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_cmp()?;
            lhs = V6Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_cmp(&mut self) -> Result<V6Expr, ProjErr> {
        let mut lhs = self.parse_shift()?;
        loop {
            let op = match self.peek() {
                TokKind::Lt => BinOp::Lt,
                TokKind::LtEq => BinOp::Le,
                TokKind::Gt => BinOp::Gt,
                TokKind::GtEq => BinOp::Ge,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_shift()?;
            lhs = V6Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_shift(&mut self) -> Result<V6Expr, ProjErr> {
        let mut lhs = self.parse_add()?;
        loop {
            let op = match self.peek() {
                TokKind::LtLt => BinOp::Shl,
                TokKind::GtGt => BinOp::Shr,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_add()?;
            lhs = V6Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_add(&mut self) -> Result<V6Expr, ProjErr> {
        let mut lhs = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                TokKind::Plus => BinOp::Add,
                TokKind::Minus => BinOp::Sub,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_mul()?;
            lhs = V6Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_mul(&mut self) -> Result<V6Expr, ProjErr> {
        let mut lhs = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                TokKind::Star => BinOp::Mul,
                TokKind::Slash => BinOp::Div,
                TokKind::Percent => BinOp::Rem,
                _ => break,
            };
            self.bump();
            let rhs = self.parse_unary()?;
            lhs = V6Expr::Binary(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<V6Expr, ProjErr> {
        if matches!(self.peek(), TokKind::Minus) {
            self.bump();
            return Ok(V6Expr::Unary(UnOp::Neg, Box::new(self.parse_unary()?)));
        }
        if matches!(self.peek(), TokKind::Bang) || matches!(self.peek(), TokKind::Ident(s) if s == "not") {
            self.bump();
            return Ok(V6Expr::Unary(UnOp::LogNot, Box::new(self.parse_unary()?)));
        }
        self.parse_cast()
    }

    fn parse_cast(&mut self) -> Result<V6Expr, ProjErr> {
        let mut e = self.parse_primary()?;
        while self.eat_kw("as") {
            let ty = self.parse_type()?;
            e = V6Expr::Cast(Box::new(e), ty);
        }
        Ok(e)
    }

    fn parse_call_args(&mut self) -> Result<Vec<V6Expr>, ProjErr> {
        self.expect(TokKind::LParen)?;
        let mut args = Vec::new();
        if !matches!(self.peek(), TokKind::RParen) {
            loop {
                args.push(self.parse_expr()?);
                if matches!(self.peek(), TokKind::Comma) {
                    self.bump();
                    continue;
                }
                break;
            }
        }
        self.expect(TokKind::RParen)?;
        Ok(args)
    }

    fn parse_primary(&mut self) -> Result<V6Expr, ProjErr> {
        let tok_span = self.cur_span();
        match self.bump() {
            TokKind::Int(n) => Ok(V6Expr::IntLit(n)),
            TokKind::LParen => {
                let e = self.parse_expr()?;
                self.expect(TokKind::RParen)?;
                Ok(e)
            }
            TokKind::Ident(name) => match name.as_str() {
                "true" => Ok(V6Expr::BoolLit(true)),
                "false" => Ok(V6Expr::BoolLit(false)),
                "none" => Ok(V6Expr::NoneLit),
                "some" => {
                    let args = self.parse_call_args()?;
                    if args.len() != 1 {
                        return Err(ProjErr::err("ARITY", "some() expects exactly 1 argument"));
                    }
                    Ok(V6Expr::Some(Box::new(args.into_iter().next().unwrap())))
                }
                "ok" => {
                    let args = self.parse_call_args()?;
                    if args.len() != 1 {
                        return Err(ProjErr::err("ARITY", "ok() expects exactly 1 argument"));
                    }
                    Ok(V6Expr::Ok(Box::new(args.into_iter().next().unwrap())))
                }
                "err" => {
                    let args = self.parse_call_args()?;
                    if args.len() != 1 {
                        return Err(ProjErr::err("ARITY", "err() expects exactly 1 argument"));
                    }
                    Ok(V6Expr::Err(Box::new(args.into_iter().next().unwrap())))
                }
                _ => {
                    // Qualified: `a.b...`
                    if matches!(self.peek(), TokKind::Dot) {
                        self.bump();
                        let second = self.expect_ident()?;
                        if matches!(self.peek(), TokKind::Dot) {
                            // `mod.Union.Variant[(payload)]`
                            self.bump();
                            let variant = self.expect_ident()?;
                            let payload = if matches!(self.peek(), TokKind::LParen) {
                                let args = self.parse_call_args()?;
                                if args.len() != 1 {
                                    return Err(ProjErr::err("ARITY", "variant expects 1 payload"));
                                }
                                Some(Box::new(args.into_iter().next().unwrap()))
                            } else {
                                None
                            };
                            return Ok(V6Expr::Ctor {
                                mod_alias: Some(name),
                                union_name: second,
                                variant,
                                payload,
                            });
                        }
                        if let Some(targs) = self.try_parse_type_args() {
                            let args = self.parse_call_args()?;
                            return Ok(V6Expr::Call {
                                callee_mod: Some(name),
                                fn_name: second,
                                type_args: targs,
                                args,
                            });
                        }
                        if matches!(self.peek(), TokKind::LParen) {
                            let args = self.parse_call_args()?;
                            // Could be `Union.Variant(x)` or `mod.fn(x)` — resolved in semantic checker.
                            return Ok(V6Expr::Call {
                                callee_mod: Some(name),
                                fn_name: second,
                                type_args: Vec::new(),
                                args,
                            });
                        }
                        // Bare `Union.Variant`
                        return Ok(V6Expr::Ctor {
                            mod_alias: None,
                            union_name: name,
                            variant: second,
                            payload: None,
                        });
                    }
                    if let Some(targs) = self.try_parse_type_args() {
                        let args = self.parse_call_args()?;
                        return Ok(V6Expr::Call {
                            callee_mod: None,
                            fn_name: name,
                            type_args: targs,
                            args,
                        });
                    }
                    if matches!(self.peek(), TokKind::LParen) {
                        let args = self.parse_call_args()?;
                        return Ok(V6Expr::Call {
                            callee_mod: None,
                            fn_name: name,
                            type_args: Vec::new(),
                            args,
                        });
                    }
                    Ok(V6Expr::Var {
                        name,
                        span: tok_span,
                    })
                }
            },
            other => Err(ProjErr::err(
                "PARSE",
                format!("unexpected token {:?} in expr at line {}", other, self.line()),
            )),
        }
    }
}

pub fn parse_v6_source(
    mod_id: &str,
    canon_id: CanonicalModId,
    src: &str,
) -> Result<V6Mod, ProjErr> {
    let (toks, comments) = lex_v6(src)?;
    let mut p = V6Parser::new(toks, comments);
    p.parse_module(mod_id, canon_id)
}

// ---------------------------------------------------------------------------
// Type resolution & compatibility
// ---------------------------------------------------------------------------

fn resolve_type_expr(
    mods: &BTreeMap<String, V6Mod>,
    cur_mod: &str,
    subst: &BTreeMap<String, V6Type>,
    te: &V6TypeExpr,
) -> Result<V6Type, ProjErr> {
    match te {
        V6TypeExpr::Scalar(s) => Ok(V6Type::Scalar(*s)),
        V6TypeExpr::Option(inner) => Ok(V6Type::Option(Box::new(resolve_type_expr(
            mods, cur_mod, subst, inner,
        )?))),
        V6TypeExpr::Result(ok, err) => Ok(V6Type::Result {
            ok: Box::new(resolve_type_expr(mods, cur_mod, subst, ok)?),
            err: Box::new(resolve_type_expr(mods, cur_mod, subst, err)?),
        }),
        V6TypeExpr::Named(name) => {
            if let Some(t) = subst.get(name) {
                return Ok(t.clone());
            }
            if mods.get(cur_mod).map_or(false, |m| m.unions.contains_key(name)) {
                return Ok(V6Type::Union {
                    mod_id: cur_mod.to_string(),
                    name: name.clone(),
                });
            }
            Err(ProjErr::err("TYPE", format!("unknown type '{}'", name)))
        }
        V6TypeExpr::QualNamed(mname, tname) => {
            let cur = mods
                .get(cur_mod)
                .ok_or_else(|| ProjErr::err("NAME", format!("unknown module '{}'", cur_mod)))?;
            if mname != cur_mod && !cur.imports.contains(mname) {
                return Err(ProjErr::err("NAME", format!("module '{}' not imported", mname)));
            }
            let target = mods
                .get(mname)
                .ok_or_else(|| ProjErr::err("NAME", format!("unknown module '{}'", mname)))?;
            let ud = target
                .unions
                .get(tname)
                .ok_or_else(|| ProjErr::err("TYPE", format!("unknown union '{}.{}'", mname, tname)))?;
            if mname != cur_mod && !ud.is_pub {
                return Err(ProjErr::err("VIS", format!("union '{}.{}' is private", mname, tname)));
            }
            Ok(V6Type::Union {
                mod_id: mname.clone(),
                name: tname.clone(),
            })
        }
    }
}

fn types_compat(got: &V6Type, want: &V6Type, expr: Option<&V6Expr>) -> bool {
    if got == want {
        return true;
    }
    if let (V6Type::Scalar(ScalarType::U64), V6Type::Scalar(ws), Some(V6Expr::IntLit(n))) =
        (got, want, expr)
    {
        if is_int_type(*ws) && in_range(*ws, *n) {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Monomorphization Worklist, Dedup & Limit Enforcement
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MonoKey {
    pub mod_id: String,
    pub fn_name: String,
    pub type_args: Vec<V6Type>,
}

pub fn mangle_mono(canon: &CanonicalModId, fn_name: &str, type_args: &[V6Type]) -> String {
    if type_args.is_empty() {
        mangle_fn(canon, fn_name)
    } else {
        let mut s = mangle_fn(canon, fn_name);
        s.push_str("__G");
        for ta in type_args {
            s.push('_');
            s.push_str(&ta.mangle());
        }
        s
    }
}

/// Checks active instantiation chain depth, unique key cap, and unbounded type growth.
/// Returns `Ok(())` if allowed, or `Err(PROJECT_ERR EXPANSION ...)` before allocation.
pub fn check_mono_limits(
    key: &MonoKey,
    stack: &[MonoKey],
    cache_len: usize,
    is_new_key: bool,
) -> Result<(), ProjErr> {
    if is_new_key && cache_len >= MAX_MONO_KEYS {
        return Err(ProjErr::err(
            "EXPANSION",
            format!("unique generic instance limit ({}) exceeded", MAX_MONO_KEYS),
        ));
    }
    if stack.contains(key) {
        // Same-key recursion is permitted; do not re-expand.
        return Ok(());
    }
    // Check unbounded type growth: same (mod_id, fn_name) already active with strictly smaller depth.
    let new_max_depth = key.type_args.iter().map(V6Type::depth).max().unwrap_or(0);
    for active in stack {
        if active.mod_id == key.mod_id && active.fn_name == key.fn_name {
            let old_max_depth = active.type_args.iter().map(V6Type::depth).max().unwrap_or(0);
            if new_max_depth > old_max_depth {
                return Err(ProjErr::err(
                    "EXPANSION",
                    format!(
                        "unbounded generic type expansion in {}.{}",
                        key.mod_id, key.fn_name
                    ),
                ));
            }
        }
    }
    if stack.len() >= MAX_MONO_CHAIN {
        return Err(ProjErr::err(
            "EXPANSION",
            format!("active generic instantiation chain limit ({}) exceeded", MAX_MONO_CHAIN),
        ));
    }
    Ok(())
}

#[derive(Clone, Debug)]
struct MonoInstance {
    key: MonoKey,
    sym: String,
    subst: BTreeMap<String, V6Type>,
    params: Vec<(String, V6Type)>,
    ret_ty: V6Type,
}

struct MonoEngine<'a> {
    mods: &'a BTreeMap<String, V6Mod>,
    cache: BTreeMap<MonoKey, MonoInstance>,
    worklist: VecDeque<MonoKey>,
}

impl<'a> MonoEngine<'a> {
    fn new(mods: &'a BTreeMap<String, V6Mod>) -> Self {
        Self {
            mods,
            cache: BTreeMap::new(),
            worklist: VecDeque::new(),
        }
    }

    fn resolve_fn_decl(
        &self,
        cur_mod: &str,
        callee_mod: Option<&str>,
        fn_name: &str,
    ) -> Result<(String, &'a V6FnDecl), ProjErr> {
        let target_mod = callee_mod.unwrap_or(cur_mod);
        if let Some(cm) = callee_mod {
            if cm != cur_mod && !self.mods[cur_mod].imports.contains(cm) {
                return Err(ProjErr::err("NAME", format!("module '{}' not imported", cm)));
            }
        }
        let m = self
            .mods
            .get(target_mod)
            .ok_or_else(|| ProjErr::err("NAME", format!("unknown module '{}'", target_mod)))?;
        let fd = m
            .fns
            .get(fn_name)
            .ok_or_else(|| ProjErr::err("NAME", format!("unknown fn '{}.{}'", target_mod, fn_name)))?;
        if target_mod != cur_mod && !fd.is_pub {
            return Err(ProjErr::err("VIS", format!("fn '{}.{}' is private", target_mod, fn_name)));
        }
        Ok((target_mod.to_string(), fd))
    }

    fn register_instance(
        &mut self,
        key: MonoKey,
        stack: &[MonoKey],
    ) -> Result<MonoInstance, ProjErr> {
        let is_new = !self.cache.contains_key(&key);
        check_mono_limits(&key, stack, self.cache.len(), is_new)?;
        if let Some(inst) = self.cache.get(&key) {
            return Ok(inst.clone());
        }
        let fd = &self.mods[&key.mod_id].fns[&key.fn_name];
        if fd.type_params.len() != key.type_args.len() {
            return Err(ProjErr::err(
                "ARITY",
                format!(
                    "fn '{}' expects {} type args, got {}",
                    fd.name,
                    fd.type_params.len(),
                    key.type_args.len()
                ),
            ));
        }
        let mut subst = BTreeMap::new();
        for (tp, ta) in fd.type_params.iter().zip(key.type_args.iter()) {
            subst.insert(tp.clone(), ta.clone());
        }
        let mut params = Vec::with_capacity(fd.params.len());
        for (pn, pt) in &fd.params {
            params.push((pn.clone(), resolve_type_expr(self.mods, &key.mod_id, &subst, pt)?));
        }
        let ret_ty = match &fd.ret_ty {
            Some(rt) => resolve_type_expr(self.mods, &key.mod_id, &subst, rt)?,
            None => V6Type::Scalar(ScalarType::Void),
        };
        let sym = mangle_mono(&self.mods[&key.mod_id].canon_id, &key.fn_name, &key.type_args);
        let inst = MonoInstance {
            key: key.clone(),
            sym,
            subst,
            params,
            ret_ty,
        };
        self.cache.insert(key.clone(), inst.clone());
        self.worklist.push_back(key);
        Ok(inst)
    }

    fn run_check(&mut self, entry_key: MonoKey) -> Result<(), ProjErr> {
        let _ = self.register_instance(entry_key.clone(), &[])?;
        self.check_recursive(&entry_key, &mut Vec::new())
    }

    fn check_recursive(&mut self, key: &MonoKey, stack: &mut Vec<MonoKey>) -> Result<(), ProjErr> {
        if stack.contains(key) {
            return Ok(());
        }
        let inst = self.cache[key].clone();
        let fd = &self.mods[&key.mod_id].fns[&key.fn_name];
        stack.push(key.clone());

        let mut checker = V6Checker::new(self, &inst, stack);
        let res = checker.check_fn(&fd.body);
        stack.pop();
        res
    }
}

// ---------------------------------------------------------------------------
// Semantic Checker (exhaustiveness, scope, immutability, shared borrow CFG)
// ---------------------------------------------------------------------------

struct V6Checker<'a, 'b> {
    engine: &'a mut MonoEngine<'b>,
    cur_mod: String,
    subst: BTreeMap<String, V6Type>,
    ret_ty: V6Type,
    stack: &'a mut Vec<MonoKey>,
    vars: BTreeMap<String, (usize, V6Type, bool)>,
    next_bid: usize,
    nodes: Vec<BorrowCfgNode>,
    loop_stack: Vec<(usize, Vec<usize>)>,
    param_ids: Vec<usize>,
    bid_spans: BTreeMap<usize, SrcSpan>,
}

impl<'a, 'b> V6Checker<'a, 'b> {
    fn new(
        engine: &'a mut MonoEngine<'b>,
        inst: &MonoInstance,
        stack: &'a mut Vec<MonoKey>,
    ) -> Self {
        let mut vars = BTreeMap::new();
        let mut next_bid = 1usize;
        let mut entry = BorrowCfgNode::default();
        let mut param_ids = Vec::new();
        for (pn, pty) in &inst.params {
            let id = next_bid;
            next_bid += 1;
            if pty.is_result() {
                entry.creates_result.push(id);
            }
            vars.insert(pn.clone(), (id, pty.clone(), false));
            param_ids.push(id);
        }
        Self {
            engine,
            cur_mod: inst.key.mod_id.clone(),
            subst: inst.subst.clone(),
            ret_ty: inst.ret_ty.clone(),
            stack,
            vars,
            next_bid,
            nodes: vec![entry],
            loop_stack: Vec::new(),
            param_ids,
            bid_spans: BTreeMap::new(),
        }
    }

    fn alloc_bid(&mut self) -> usize {
        let b = self.next_bid;
        self.next_bid += 1;
        b
    }

    fn push_node(&mut self, node: BorrowCfgNode) -> usize {
        let idx = self.nodes.len();
        self.nodes.push(node);
        idx
    }

    /// Records that `bid` is matched/moved exactly once at `node`. A second
    /// transfer of the same binding inside one expression node is a double
    /// consumption that set-based dataflow would otherwise hide.
    fn handle_result(&self, node: &mut BorrowCfgNode, bid: usize) -> Result<(), ProjErr> {
        if node.handles_result.contains(&bid) {
            return Err(ProjErr::err(
                "RESULT",
                "RESULT: Result value already matched or moved",
            ));
        }
        node.handles_result.push(bid);
        Ok(())
    }

    fn check_fn(&mut self, body: &[V6Stmt]) -> Result<(), ProjErr> {
        let (end_preds, terminated) = self.check_stmts(body, vec![0])?;
        if !terminated && !end_preds.is_empty() {
            let mut exit = BorrowCfgNode::default();
            exit.is_normal_exit = true;
            let eidx = self.push_node(exit);
            for p in end_preds {
                self.nodes[p].succs.push(eidx);
            }
        }
        let cfg = BorrowCfg {
            entry: Some(0),
            nodes: self.nodes.clone(),
            param_ids: self.param_ids.clone(),
        };
        if let Err(e) = check_borrow_cfg(&cfg) {
            let msg = e.msg;
            let cat: &'static str = if msg.starts_with("RESULT") {
                "RESULT"
            } else if msg.starts_with("LIFETIME") {
                "LIFETIME"
            } else {
                "BORROW"
            };
            let cause = msg
                .strip_prefix(&format!("{}: ", cat))
                .unwrap_or(&msg)
                .to_string();
            if let Some(b) = e.binding {
                if let Some(span) = self.bid_spans.get(&b) {
                    return Err(ProjErr::at(cat, cause, *span));
                }
            }
            return Err(ProjErr::err(cat, msg));
        }
        Ok(())
    }

    fn check_stmts(
        &mut self,
        stmts: &[V6Stmt],
        mut cur_preds: Vec<usize>,
    ) -> Result<(Vec<usize>, bool), ProjErr> {
        for s in stmts {
            match s {
                V6Stmt::Decl {
                    is_mut,
                    name,
                    name_span,
                    ty,
                    init,
                    ..
                } => {
                    let mut node = BorrowCfgNode::default();
                    let expected = match ty {
                        Some(te) => Some(resolve_type_expr(
                            self.engine.mods,
                            &self.cur_mod,
                            &self.subst,
                            te,
                        )?),
                        None => None,
                    };
                    let rty = self.check_expr(init, expected.as_ref(), &mut node)?;
                    let bind_ty = match expected {
                        Some(want) => {
                            if !types_compat(&rty, &want, Some(init)) {
                                return Err(ProjErr::err(
                                    "TYPE",
                                    format!(
                                        "declaration type mismatch: expected {}, got {}",
                                        want.display_name(),
                                        rty.display_name()
                                    ),
                                ));
                            }
                            want
                        }
                        None => rty,
                    };
                    let bid = self.alloc_bid();
                    self.bid_spans.insert(bid, *name_span);
                    node.defs.push(bid);
                    if bind_ty.is_result() {
                        if let V6Expr::Var { name: src, .. } = init {
                            if let Some((src_bid, sty, _)) = self.vars.get(src) {
                                if sty.is_result() {
                                    self.handle_result(&mut node, *src_bid)?;
                                }
                            }
                        }
                        node.creates_result.push(bid);
                    }
                    let idx = self.push_node(node);
                    for p in cur_preds {
                        self.nodes[p].succs.push(idx);
                    }
                    cur_preds = vec![idx];
                    self.vars.insert(name.clone(), (bid, bind_ty, *is_mut));
                }
                V6Stmt::Assign {
                    name,
                    name_span,
                    val,
                    ..
                } => {
                    let mut node = BorrowCfgNode::default();
                    let Some((bid, vty, is_mut)) = self.vars.get(name).cloned() else {
                        return Err(ProjErr::err("SCOPE", format!("unknown variable '{}'", name)));
                    };
                    if !is_mut {
                        return Err(ProjErr::at(
                            "WRITE",
                            format!("cannot assign to immutable variable '{}'", name),
                            *name_span,
                        ));
                    }
                    let rty = self.check_expr(val, Some(&vty), &mut node)?;
                    if !types_compat(&rty, &vty, Some(val)) {
                        return Err(ProjErr::err(
                            "TYPE",
                            format!(
                                "assignment type mismatch: expected {}, got {}",
                                vty.display_name(),
                                rty.display_name()
                            ),
                        ));
                    }
                    node.defs.push(bid);
                    if vty.is_result() {
                        if let V6Expr::Var { name: src, .. } = val {
                            if let Some((src_bid, sty, _)) = self.vars.get(src) {
                                if sty.is_result() && *src_bid != bid {
                                    self.handle_result(&mut node, *src_bid)?;
                                    node.creates_result.push(bid);
                                }
                            } else {
                                node.creates_result.push(bid);
                            }
                        } else {
                            node.creates_result.push(bid);
                        }
                    }
                    let idx = self.push_node(node);
                    for p in cur_preds {
                        self.nodes[p].succs.push(idx);
                    }
                    cur_preds = vec![idx];
                }
                V6Stmt::Return(opt_e, _) => {
                    let mut node = BorrowCfgNode::default();
                    if let Some(e) = opt_e {
                        let ety = self.check_expr(e, Some(&self.ret_ty.clone()), &mut node)?;
                        if !types_compat(&ety, &self.ret_ty, Some(e)) {
                            return Err(ProjErr::err(
                                "TYPE",
                                format!(
                                    "return type mismatch: expected {}, got {}",
                                    self.ret_ty.display_name(),
                                    ety.display_name()
                                ),
                            ));
                        }
                        if self.ret_ty.is_result() {
                            if let V6Expr::Var { name: src, .. } = e {
                                if let Some((src_bid, sty, _)) = self.vars.get(src) {
                                    if sty.is_result() {
                                        self.handle_result(&mut node, *src_bid)?;
                                    }
                                }
                            }
                        }
                    }
                    node.is_normal_exit = true;
                    let idx = self.push_node(node);
                    for p in cur_preds {
                        self.nodes[p].succs.push(idx);
                    }
                    return Ok((Vec::new(), true));
                }
                V6Stmt::If { branches, else_body, .. } => {
                    let mut join_preds = Vec::new();
                    let mut branch_preds = cur_preds;
                    for (cond, body, _) in branches {
                        let mut cnode = BorrowCfgNode::default();
                        let cty = self.check_expr(
                            cond,
                            Some(&V6Type::Scalar(ScalarType::Bool)),
                            &mut cnode,
                        )?;
                        if cty != V6Type::Scalar(ScalarType::Bool) {
                            return Err(ProjErr::err("TYPE", "if condition must be bool"));
                        }
                        let cidx = self.push_node(cnode);
                        for p in branch_preds {
                            self.nodes[p].succs.push(cidx);
                        }
                        let saved = self.vars.clone();
                        let (bp, bt) = self.check_stmts(body, vec![cidx])?;
                        self.vars = saved;
                        if !bt {
                            join_preds.extend(bp);
                        }
                        branch_preds = vec![cidx];
                    }
                    if let Some((eb, _)) = else_body {
                        let saved = self.vars.clone();
                        let (ep, et) = self.check_stmts(eb, branch_preds)?;
                        self.vars = saved;
                        if !et {
                            join_preds.extend(ep);
                        }
                    } else {
                        join_preds.extend(branch_preds);
                    }
                    if join_preds.is_empty() {
                        return Ok((Vec::new(), true));
                    }
                    cur_preds = join_preds;
                }
                V6Stmt::While { cond, body, .. } => {
                    let mut cnode = BorrowCfgNode::default();
                    let cty = self.check_expr(
                        cond,
                        Some(&V6Type::Scalar(ScalarType::Bool)),
                        &mut cnode,
                    )?;
                    if cty != V6Type::Scalar(ScalarType::Bool) {
                        return Err(ProjErr::err("TYPE", "while condition must be bool"));
                    }
                    let cidx = self.push_node(cnode);
                    for p in cur_preds {
                        self.nodes[p].succs.push(cidx);
                    }
                    self.loop_stack.push((cidx, Vec::new()));
                    let saved = self.vars.clone();
                    let (bp, bt) = self.check_stmts(body, vec![cidx])?;
                    self.vars = saved;
                    let (_, break_preds) = self.loop_stack.pop().unwrap();
                    if !bt {
                        for p in bp {
                            self.nodes[p].succs.push(cidx);
                        }
                    }
                    cur_preds = vec![cidx];
                    cur_preds.extend(break_preds);
                }
                V6Stmt::Continue(_) => {
                    let Some(&(hdr, _)) = self.loop_stack.last() else {
                        return Err(ProjErr::err("CTRL", "continue outside loop"));
                    };
                    for p in cur_preds {
                        self.nodes[p].succs.push(hdr);
                    }
                    return Ok((Vec::new(), true));
                }
                V6Stmt::Break(_) => {
                    if self.loop_stack.is_empty() {
                        return Err(ProjErr::err("CTRL", "break outside loop"));
                    }
                    let top = self.loop_stack.last_mut().unwrap();
                    top.1.extend(cur_preds);
                    return Ok((Vec::new(), true));
                }
                V6Stmt::Match { scrutinee, arms, .. } => {
                    let mut snode = BorrowCfgNode::default();
                    let sty = self.check_expr(scrutinee, None, &mut snode)?;
                    if !sty.is_adt() {
                        return Err(ProjErr::err("TYPE", "match scrutinee must be union, Option, or Result"));
                    }
                    if sty.is_result() {
                        if let V6Expr::Var { name: vn, .. } = scrutinee {
                            if let Some((bid, _, _)) = self.vars.get(vn) {
                                self.handle_result(&mut snode, *bid)?;
                            }
                        }
                    }
                    let layout = compute_adt_layout(self.engine.mods, &sty)?;
                    let sidx = self.push_node(snode);
                    for p in cur_preds {
                        self.nodes[p].succs.push(sidx);
                    }
                    let mut seen: BTreeSet<String> = BTreeSet::new();
                    let mut join_preds = Vec::new();
                    for arm in arms {
                        if !seen.insert(arm.variant.clone()) {
                            return Err(ProjErr::err(
                                "DUPLICATE",
                                format!("duplicate match arm '{}'", arm.variant),
                            ));
                        }
                        let Some(vl) = layout.variants.iter().find(|v| v.name == arm.variant) else {
                            return Err(ProjErr::err(
                                "TYPE",
                                format!("unknown variant '{}' for {}", arm.variant, sty.display_name()),
                            ));
                        };
                        let saved = self.vars.clone();
                        let mut anode = BorrowCfgNode::default();
                        match (&vl.payload, &arm.bind) {
                            (Some(pty), Some(bname)) => {
                                let bid = self.alloc_bid();
                                anode.defs.push(bid);
                                if pty.is_result() {
                                    anode.creates_result.push(bid);
                                }
                                self.vars.insert(bname.clone(), (bid, pty.clone(), false));
                            }
                            (None, None) => {}
                            (Some(_), None) => {
                                return Err(ProjErr::err(
                                    "TYPE",
                                    format!("variant '{}' requires a payload binding", arm.variant),
                                ));
                            }
                            (None, Some(_)) => {
                                return Err(ProjErr::err(
                                    "TYPE",
                                    format!("variant '{}' carries no payload", arm.variant),
                                ));
                            }
                        }
                        let aidx = self.push_node(anode);
                        self.nodes[sidx].succs.push(aidx);
                        let (ap, at) = self.check_stmts(&arm.body, vec![aidx])?;
                        self.vars = saved;
                        if !at {
                            join_preds.extend(ap);
                        }
                    }
                    for v in &layout.variants {
                        if !seen.contains(&v.name) {
                            return Err(ProjErr::err(
                                "EXHAUSTIVE",
                                format!("missing match arm '{}' for {}", v.name, sty.display_name()),
                            ));
                        }
                    }
                    if join_preds.is_empty() {
                        return Ok((Vec::new(), true));
                    }
                    cur_preds = join_preds;
                }
                V6Stmt::Expr(e, _) => {
                    let mut node = BorrowCfgNode::default();
                    let ety = self.check_expr(e, None, &mut node)?;
                    if ety.is_result() {
                        return Err(ProjErr::err("RESULT", "fallible Result value discarded"));
                    }
                    let idx = self.push_node(node);
                    for p in cur_preds {
                        self.nodes[p].succs.push(idx);
                    }
                    cur_preds = vec![idx];
                }
            }
        }
        Ok((cur_preds, false))
    }

    fn check_expr(
        &mut self,
        e: &V6Expr,
        expected: Option<&V6Type>,
        node: &mut BorrowCfgNode,
    ) -> Result<V6Type, ProjErr> {
        match e {
            V6Expr::IntLit(n) => {
                if let Some(V6Type::Scalar(ws)) = expected {
                    if is_int_type(*ws) {
                        if !in_range(*ws, *n) {
                            return Err(ProjErr::err(
                                "TYPE",
                                format!("integer literal {} out of range for {}", n, ws.as_str()),
                            ));
                        }
                        return Ok(V6Type::Scalar(*ws));
                    }
                }
                if !in_range(ScalarType::U64, *n) {
                    return Err(ProjErr::err("TYPE", format!("integer literal {} out of range for u64", n)));
                }
                Ok(V6Type::Scalar(ScalarType::U64))
            }
            V6Expr::BoolLit(_) => Ok(V6Type::Scalar(ScalarType::Bool)),
            V6Expr::Var { name, span } => {
                if let Some((bid, ty, _)) = self.vars.get(name) {
                    node.uses.push(*bid);
                    return Ok(ty.clone());
                }
                if let Some((_, cty, _)) = self.engine.mods[&self.cur_mod].consts.get(name) {
                    return resolve_type_expr(self.engine.mods, &self.cur_mod, &self.subst, cty);
                }
                Err(ProjErr::at(
                    "SCOPE",
                    format!("unknown variable '{}'", name),
                    *span,
                ))
            }
            V6Expr::Some(inner) => {
                let inner_exp = match expected {
                    Some(V6Type::Option(t)) => Some(t.as_ref()),
                    _ => None,
                };
                let it = self.check_expr(inner, inner_exp, node)?;
                let final_t = match inner_exp {
                    Some(want) if types_compat(&it, want, Some(inner)) => want.clone(),
                    Some(want) => {
                        return Err(ProjErr::err(
                            "TYPE",
                            format!("some() expected {}, got {}", want.display_name(), it.display_name()),
                        ));
                    }
                    None => it,
                };
                Ok(V6Type::Option(Box::new(final_t)))
            }
            V6Expr::NoneLit => match expected {
                Some(V6Type::Option(t)) => Ok(V6Type::Option(t.clone())),
                _ => Err(ProjErr::err("TYPE", "none requires Option<T> type context")),
            },
            V6Expr::Ok(inner) => match expected {
                Some(V6Type::Result { ok, err }) => {
                    let it = self.check_expr(inner, Some(ok.as_ref()), node)?;
                    if !types_compat(&it, ok, Some(inner)) {
                        return Err(ProjErr::err(
                            "TYPE",
                            format!("ok() expected {}, got {}", ok.display_name(), it.display_name()),
                        ));
                    }
                    Ok(V6Type::Result {
                        ok: ok.clone(),
                        err: err.clone(),
                    })
                }
                _ => Err(ProjErr::err("TYPE", "ok() requires Result<T, E> type context")),
            },
            V6Expr::Err(inner) => match expected {
                Some(V6Type::Result { ok, err }) => {
                    let it = self.check_expr(inner, Some(err.as_ref()), node)?;
                    if !types_compat(&it, err, Some(inner)) {
                        return Err(ProjErr::err(
                            "TYPE",
                            format!("err() expected {}, got {}", err.display_name(), it.display_name()),
                        ));
                    }
                    Ok(V6Type::Result {
                        ok: ok.clone(),
                        err: err.clone(),
                    })
                }
                _ => Err(ProjErr::err("TYPE", "err() requires Result<T, E> type context")),
            },
            V6Expr::Ctor {
                mod_alias,
                union_name,
                variant,
                payload,
            } => self.check_ctor(mod_alias.as_deref(), union_name, variant, payload.as_deref(), node),
            V6Expr::Call {
                callee_mod,
                fn_name,
                type_args,
                args,
            } => {
                // Disambiguate `Union.Variant(x)` when no type args are given.
                if type_args.is_empty() {
                    if let Some(um) = callee_mod.as_deref() {
                        if self.engine.mods[&self.cur_mod].unions.contains_key(um) {
                            let p = if args.len() == 1 {
                                Some(&args[0])
                            } else if args.is_empty() {
                                None
                            } else {
                                return Err(ProjErr::err("ARITY", "variant expects at most 1 payload"));
                            };
                            return self.check_ctor(None, um, fn_name, p, node);
                        }
                    }
                }
                let (target_mod, fd) =
                    self.engine.resolve_fn_decl(&self.cur_mod, callee_mod.as_deref(), fn_name)?;
                if fd.type_params.len() != type_args.len() {
                    return Err(ProjErr::err(
                        "ARITY",
                        format!(
                            "fn '{}' expects {} type args, got {}",
                            fd.name,
                            fd.type_params.len(),
                            type_args.len()
                        ),
                    ));
                }
                let mut resolved_targs = Vec::with_capacity(type_args.len());
                for ta in type_args {
                    resolved_targs.push(resolve_type_expr(
                        self.engine.mods,
                        &self.cur_mod,
                        &self.subst,
                        ta,
                    )?);
                }
                let key = MonoKey {
                    mod_id: target_mod,
                    fn_name: fn_name.clone(),
                    type_args: resolved_targs,
                };
                let inst = self.engine.register_instance(key.clone(), self.stack)?;
                if args.len() != inst.params.len() {
                    return Err(ProjErr::err(
                        "ARITY",
                        format!(
                            "fn '{}' expects {} args, got {}",
                            fn_name,
                            inst.params.len(),
                            args.len()
                        ),
                    ));
                }
                for (arg, (_, pty)) in args.iter().zip(inst.params.iter()) {
                    let aty = self.check_expr(arg, Some(pty), node)?;
                    if !types_compat(&aty, pty, Some(arg)) {
                        return Err(ProjErr::err(
                            "TYPE",
                            format!(
                                "call arg type mismatch for '{}': expected {}, got {}",
                                fn_name,
                                pty.display_name(),
                                aty.display_name()
                            ),
                        ));
                    }
                    if pty.is_result() {
                        if let V6Expr::Var { name: vname, .. } = arg {
                            if let Some((vbid, vty, _)) = self.vars.get(vname) {
                                if vty.is_result() {
                                    self.handle_result(node, *vbid)?;
                                }
                            }
                        }
                    }
                }
                self.engine.check_recursive(&key, self.stack)?;
                Ok(inst.ret_ty)
            }
            V6Expr::Cast(inner, te) => {
                let target = resolve_type_expr(self.engine.mods, &self.cur_mod, &self.subst, te)?;
                let src = self.check_expr(inner, None, node)?;
                match (&src, &target) {
                    (V6Type::Scalar(ScalarType::Bool), V6Type::Scalar(t)) if is_int_type(*t) => {
                        Err(ProjErr::err("TYPE", "cannot convert bool to integer"))
                    }
                    (V6Type::Scalar(s), V6Type::Scalar(t))
                        if is_int_type(*s) && is_int_type(*t) =>
                    {
                        Ok(target)
                    }
                    (a, b) if a == b => Ok(target),
                    _ => Err(ProjErr::err(
                        "TYPE",
                        format!("invalid cast from {} to {}", src.display_name(), target.display_name()),
                    )),
                }
            }
            V6Expr::Unary(op, inner) => {
                let it = self.check_expr(inner, None, node)?;
                match op {
                    UnOp::Neg => {
                        if matches!(it, V6Type::Scalar(s) if is_int_type(s)) {
                            Ok(it)
                        } else {
                            Err(ProjErr::err("TYPE", "unary '-' requires integer"))
                        }
                    }
                    UnOp::LogNot | UnOp::BitNot => {
                        if it == V6Type::Scalar(ScalarType::Bool) {
                            Ok(it)
                        } else {
                            Err(ProjErr::err("TYPE", "unary '!' requires bool"))
                        }
                    }
                }
            }
            V6Expr::Binary(op, lhs, rhs) => {
                let lt = self.check_expr(lhs, None, node)?;
                let rt = self.check_expr(rhs, Some(&lt), node)?;
                if !types_compat(&rt, &lt, Some(rhs)) && !types_compat(&lt, &rt, Some(lhs)) {
                    return Err(ProjErr::err("TYPE", "binary operand type mismatch"));
                }
                match op {
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        Ok(V6Type::Scalar(ScalarType::Bool))
                    }
                    BinOp::And | BinOp::Or => {
                        if lt != V6Type::Scalar(ScalarType::Bool) {
                            return Err(ProjErr::err("TYPE", "logical op requires bool"));
                        }
                        Ok(V6Type::Scalar(ScalarType::Bool))
                    }
                    _ => Ok(lt),
                }
            }
        }
    }

    fn check_ctor(
        &mut self,
        mod_alias: Option<&str>,
        union_name: &str,
        variant: &str,
        payload: Option<&V6Expr>,
        node: &mut BorrowCfgNode,
    ) -> Result<V6Type, ProjErr> {
        let target_mod = mod_alias.unwrap_or(&self.cur_mod);
        if let Some(ma) = mod_alias {
            if ma != self.cur_mod && !self.engine.mods[&self.cur_mod].imports.contains(ma) {
                return Err(ProjErr::err("NAME", format!("module '{}' not imported", ma)));
            }
        }
        let m = self
            .engine
            .mods
            .get(target_mod)
            .ok_or_else(|| ProjErr::err("NAME", format!("unknown module '{}'", target_mod)))?;
        let ud = m
            .unions
            .get(union_name)
            .ok_or_else(|| ProjErr::err("TYPE", format!("unknown union '{}'", union_name)))?;
        if target_mod != self.cur_mod && !ud.is_pub {
            return Err(ProjErr::err("VIS", format!("union '{}.{}' is private", target_mod, union_name)));
        }
        let uty = V6Type::Union {
            mod_id: target_mod.to_string(),
            name: union_name.to_string(),
        };
        let layout = compute_adt_layout(self.engine.mods, &uty)?;
        let Some(vl) = layout.variants.iter().find(|v| v.name == variant) else {
            return Err(ProjErr::err(
                "TYPE",
                format!("unknown variant '{}.{}'", union_name, variant),
            ));
        };
        match (&vl.payload, payload) {
            (Some(pty), Some(pe)) => {
                let got = self.check_expr(pe, Some(pty), node)?;
                if !types_compat(&got, pty, Some(pe)) {
                    return Err(ProjErr::err(
                        "TYPE",
                        format!(
                            "variant '{}.{}' payload mismatch: expected {}, got {}",
                            union_name,
                            variant,
                            pty.display_name(),
                            got.display_name()
                        ),
                    ));
                }
            }
            (None, None) => {}
            (Some(_), None) => {
                return Err(ProjErr::err(
                    "ARITY",
                    format!("variant '{}.{}' requires payload", union_name, variant),
                ));
            }
            (None, Some(_)) => {
                return Err(ProjErr::err(
                    "ARITY",
                    format!("variant '{}.{}' takes no payload", union_name, variant),
                ));
            }
        }
        Ok(uty)
    }
}

// ---------------------------------------------------------------------------
// SIR Lowering (dedicated ADT stack objects, active-payload-only copy, tag bounds check)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum V6Val {
    Scalar(SlotId, ScalarType),
    AdtObj(usize, V6Type), // dedicated stack obj holding tag + payload
}

struct V6Lower<'a> {
    mods: &'a BTreeMap<String, V6Mod>,
    cache: &'a BTreeMap<MonoKey, MonoInstance>,
    cur_mod: String,
    subst: BTreeMap<String, V6Type>,
    sret_slot: Option<SlotId>,
    ret_ty: V6Type,
    next_slot: SlotId,
    slot_types: Vec<(SlotId, ScalarType)>,
    stack_objs: Vec<StackObjSpec>,
    blocks: Vec<SirBlock>,
    cur_bb: BlockId,
    cur_instrs: Vec<SirInstr>,
    vars: BTreeMap<String, (V6Val, V6Type)>,
    loop_stack: Vec<(BlockId, BlockId)>,
    orig: usize,
}

impl<'a> V6Lower<'a> {
    fn new(mods: &'a BTreeMap<String, V6Mod>, cache: &'a BTreeMap<MonoKey, MonoInstance>, inst: &MonoInstance) -> Self {
        Self {
            mods,
            cache,
            cur_mod: inst.key.mod_id.clone(),
            subst: inst.subst.clone(),
            sret_slot: None,
            ret_ty: inst.ret_ty.clone(),
            next_slot: 0,
            slot_types: Vec::new(),
            stack_objs: Vec::new(),
            blocks: Vec::new(),
            cur_bb: 0,
            cur_instrs: Vec::new(),
            vars: BTreeMap::new(),
            loop_stack: Vec::new(),
            orig: 1,
        }
    }

    fn slot(&mut self, ty: ScalarType) -> SlotId {
        let s = self.next_slot;
        self.next_slot += 1;
        self.slot_types.push((s, ty));
        s
    }

    fn stack_obj(&mut self, size: u32, align: u32) -> usize {
        let id = self.stack_objs.len();
        self.stack_objs.push(StackObjSpec { id, size, align });
        id
    }

    fn emit(&mut self, ins: SirInstr) {
        self.cur_instrs.push(ins);
    }

    fn new_bb(&mut self) -> BlockId {
        let id = self.blocks.len() + 1000 + self.orig;
        self.orig += 1;
        id
    }

    fn finish_bb(&mut self, term: SirTerm) {
        let instrs = std::mem::take(&mut self.cur_instrs);
        self.blocks.push(SirBlock {
            id: self.cur_bb,
            instrs,
            term,
        });
    }

    fn start_bb(&mut self, id: BlockId) {
        self.cur_bb = id;
        self.cur_instrs = Vec::new();
    }

    fn const_u64(&mut self, v: u64) -> SlotId {
        let s = self.slot(ScalarType::U64);
        self.emit(SirInstr::ConstInt {
            dst: s,
            ty: ScalarType::U64,
            val: v as i128,
            orig: 0,
        });
        s
    }

    fn const_bool(&mut self, v: bool) -> SlotId {
        let s = self.slot(ScalarType::Bool);
        self.emit(SirInstr::ConstBool {
            dst: s,
            val: v,
            orig: 0,
        });
        s
    }

    fn trap_bb(&mut self, reason: TrapReason) -> BlockId {
        let bb = self.new_bb();
        self.blocks.push(SirBlock {
            id: bb,
            instrs: Vec::new(),
            term: SirTerm::Trap { reason, orig: 0 },
        });
        bb
    }

    fn addr_of(&mut self, obj_id: usize) -> SlotId {
        let p = self.slot(ScalarType::U64);
        self.emit(SirInstr::AddrOfLocal {
            dst: p,
            obj_id,
            orig: 0,
        });
        p
    }

    fn bool_to_u64(&mut self, b: SlotId) -> SlotId {
        let obj = self.stack_obj(8, 8);
        let addr = self.addr_of(obj);
        let then_bb = self.new_bb();
        let else_bb = self.new_bb();
        let done_bb = self.new_bb();
        self.finish_bb(SirTerm::Branch {
            cond: b,
            then_bb,
            else_bb,
            orig: 0,
        });
        self.start_bb(then_bb);
        let one = self.const_u64(1);
        self.emit(SirInstr::StoreMem {
            addr,
            offset: 0,
            src: one,
            ty: ScalarType::U64,
            orig: 0,
        });
        self.finish_bb(SirTerm::Goto {
            target: done_bb,
            orig: 0,
        });
        self.start_bb(else_bb);
        let zero = self.const_u64(0);
        self.emit(SirInstr::StoreMem {
            addr,
            offset: 0,
            src: zero,
            ty: ScalarType::U64,
            orig: 0,
        });
        self.finish_bb(SirTerm::Goto {
            target: done_bb,
            orig: 0,
        });
        self.start_bb(done_bb);
        let out = self.slot(ScalarType::U64);
        self.emit(SirInstr::LoadMem {
            dst: out,
            addr,
            offset: 0,
            ty: ScalarType::U64,
            orig: 0,
        });
        out
    }

    fn as_u64(&mut self, v: V6Val) -> Result<SlotId, ProjErr> {
        match v {
            V6Val::Scalar(s, ScalarType::U64) => Ok(s),
            V6Val::Scalar(s, ScalarType::U8) => {
                let d = self.slot(ScalarType::U64);
                let ok = self.new_bb();
                let trap = self.trap_bb(TrapReason::ConvOverflow);
                self.finish_bb(SirTerm::CheckedCast {
                    dst: d,
                    src: s,
                    dst_ty: ScalarType::U64,
                    ok_next: ok,
                    trap_bb: trap,
                    orig: 0,
                });
                self.start_bb(ok);
                Ok(d)
            }
            _ => Err(ProjErr::err("LOWER", "expected integer scalar")),
        }
    }

    fn as_bool(&mut self, v: V6Val) -> Result<SlotId, ProjErr> {
        match v {
            V6Val::Scalar(s, ScalarType::Bool) => Ok(s),
            _ => Err(ProjErr::err("LOWER", "expected bool scalar")),
        }
    }

    /// Recursively copies ONLY the active variant's payload from `src_addr` to `dst_addr`.
    /// Never reads inactive bytes.
    fn emit_copy_adt(
        &mut self,
        dst_addr: SlotId,
        src_addr: SlotId,
        ty: &V6Type,
    ) -> Result<(), ProjErr> {
        let layout = compute_adt_layout(self.mods, ty)?;
        let tag = self.slot(ScalarType::U64);
        self.emit(SirInstr::LoadMem {
            dst: tag,
            addr: src_addr,
            offset: 0,
            ty: ScalarType::U64,
            orig: 0,
        });
        let vcount = self.const_u64(layout.variants.len() as u64);
        let ok_tag = self.new_bb();
        let bad_tag = self.trap_bb(TrapReason::Bounds);
        self.finish_bb(SirTerm::CheckedBounds {
            idx: tag,
            len: vcount,
            ok_next: ok_tag,
            trap_bb: bad_tag,
            orig: 0,
        });
        self.start_bb(ok_tag);
        self.emit(SirInstr::StoreMem {
            addr: dst_addr,
            offset: 0,
            src: tag,
            ty: ScalarType::U64,
            orig: 0,
        });
        let done_bb = self.new_bb();
        for vl in &layout.variants {
            let tv = self.const_u64(vl.tag);
            let is_v = self.slot(ScalarType::Bool);
            self.emit(SirInstr::PureBin {
                dst: is_v,
                op: BinOp::Eq,
                lhs: tag,
                rhs: tv,
                op_ty: ScalarType::U64,
                orig: 0,
            });
            let then_bb = self.new_bb();
            let next_bb = self.new_bb();
            self.finish_bb(SirTerm::Branch {
                cond: is_v,
                then_bb,
                else_bb: next_bb,
                orig: 0,
            });
            self.start_bb(then_bb);
            if let Some(ref pty) = vl.payload {
                if pty.is_adt() {
                    let off = self.const_u64(8);
                    let sp = self.slot(ScalarType::U64);
                    let dp = self.slot(ScalarType::U64);
                    self.emit(SirInstr::WrapBin {
                        dst: sp,
                        op_name: String::from("add"),
                        lhs: src_addr,
                        rhs: off,
                        ty: ScalarType::U64,
                        orig: 0,
                    });
                    self.emit(SirInstr::WrapBin {
                        dst: dp,
                        op_name: String::from("add"),
                        lhs: dst_addr,
                        rhs: off,
                        ty: ScalarType::U64,
                        orig: 0,
                    });
                    self.emit_copy_adt(dp, sp, pty)?;
                } else if *pty != V6Type::Scalar(ScalarType::Void) {
                    let w = self.slot(ScalarType::U64);
                    self.emit(SirInstr::LoadMem {
                        dst: w,
                        addr: src_addr,
                        offset: 8,
                        ty: ScalarType::U64,
                        orig: 0,
                    });
                    self.emit(SirInstr::StoreMem {
                        addr: dst_addr,
                        offset: 8,
                        src: w,
                        ty: ScalarType::U64,
                        orig: 0,
                    });
                }
            }
            self.finish_bb(SirTerm::Goto {
                target: done_bb,
                orig: 0,
            });
            self.start_bb(next_bb);
        }
        self.finish_bb(SirTerm::Trap {
            reason: TrapReason::Bounds,
            orig: 0,
        });
        self.start_bb(done_bb);
        Ok(())
    }

    fn emit_construct_adt(
        &mut self,
        ty: &V6Type,
        variant: &str,
        payload: Option<V6Val>,
    ) -> Result<V6Val, ProjErr> {
        let layout = compute_adt_layout(self.mods, ty)?;
        let vl = layout
            .variants
            .iter()
            .find(|v| v.name == variant)
            .ok_or_else(|| ProjErr::err("LOWER", format!("unknown variant '{}'", variant)))?;
        let obj = self.stack_obj(layout.size, layout.align);
        let addr = self.addr_of(obj);
        let tag = self.const_u64(vl.tag);
        self.emit(SirInstr::StoreMem {
            addr,
            offset: 0,
            src: tag,
            ty: ScalarType::U64,
            orig: 0,
        });
        if let (Some(pv), Some(pty)) = (payload, &vl.payload) {
            match pv {
                V6Val::AdtObj(pobj, _) => {
                    let src_p = self.addr_of(pobj);
                    let off = self.const_u64(8);
                    let dp = self.slot(ScalarType::U64);
                    self.emit(SirInstr::WrapBin {
                        dst: dp,
                        op_name: String::from("add"),
                        lhs: addr,
                        rhs: off,
                        ty: ScalarType::U64,
                        orig: 0,
                    });
                    self.emit_copy_adt(dp, src_p, pty)?;
                }
                V6Val::Scalar(s, ScalarType::Bool) => {
                    let w = self.bool_to_u64(s);
                    self.emit(SirInstr::StoreMem {
                        addr,
                        offset: 8,
                        src: w,
                        ty: ScalarType::U64,
                        orig: 0,
                    });
                }
                other => {
                    let w = self.as_u64(other)?;
                    self.emit(SirInstr::StoreMem {
                        addr,
                        offset: 8,
                        src: w,
                        ty: ScalarType::U64,
                        orig: 0,
                    });
                }
            }
        }
        Ok(V6Val::AdtObj(obj, ty.clone()))
    }

    fn materialize_binding(&mut self, val: V6Val, vty: &V6Type) -> Result<V6Val, ProjErr> {
        match val {
            V6Val::AdtObj(src_obj, _) => {
                let layout = compute_adt_layout(self.mods, vty)?;
                let dst_obj = self.stack_obj(layout.size, layout.align);
                let src_p = self.addr_of(src_obj);
                let dst_p = self.addr_of(dst_obj);
                self.emit_copy_adt(dst_p, src_p, vty)?;
                Ok(V6Val::AdtObj(dst_obj, vty.clone()))
            }
            V6Val::Scalar(s, st) => {
                if st == ScalarType::Void {
                    return Ok(V6Val::Scalar(s, st));
                }
                let dst_ty = match vty {
                    V6Type::Scalar(ts) => *ts,
                    _ => st,
                };
                let src = if st == dst_ty {
                    s
                } else if dst_ty == ScalarType::U8 && st == ScalarType::U64 {
                    let d = self.slot(ScalarType::U8);
                    let ok = self.new_bb();
                    let trap = self.trap_bb(TrapReason::ConvOverflow);
                    self.finish_bb(SirTerm::CheckedCast {
                        dst: d,
                        src: s,
                        dst_ty: ScalarType::U8,
                        ok_next: ok,
                        trap_bb: trap,
                        orig: 0,
                    });
                    self.start_bb(ok);
                    d
                } else {
                    s
                };
                let dst = self.slot(dst_ty);
                self.emit(SirInstr::Copy {
                    dst,
                    src,
                    orig: 0,
                });
                Ok(V6Val::Scalar(dst, dst_ty))
            }
        }
    }

    fn assign_binding(&mut self, target: &V6Val, rhs: V6Val, vty: &V6Type) -> Result<(), ProjErr> {
        match (target, rhs) {
            (V6Val::AdtObj(dst_obj, _), V6Val::AdtObj(src_obj, _)) => {
                let src_p = self.addr_of(src_obj);
                let dst_p = self.addr_of(*dst_obj);
                self.emit_copy_adt(dst_p, src_p, vty)
            }
            (V6Val::Scalar(dst, ScalarType::U64), rhs) => {
                let src = self.as_u64(rhs)?;
                self.emit(SirInstr::Copy {
                    dst: *dst,
                    src,
                    orig: 0,
                });
                Ok(())
            }
            (V6Val::Scalar(dst, ScalarType::Bool), rhs) => {
                let src = self.as_bool(rhs)?;
                self.emit(SirInstr::Copy {
                    dst: *dst,
                    src,
                    orig: 0,
                });
                Ok(())
            }
            (V6Val::Scalar(dst, ScalarType::U8), V6Val::Scalar(s, ScalarType::U8)) => {
                self.emit(SirInstr::Copy {
                    dst: *dst,
                    src: s,
                    orig: 0,
                });
                Ok(())
            }
            (V6Val::Scalar(dst, ScalarType::U8), V6Val::Scalar(s, ScalarType::U64)) => {
                let d = self.slot(ScalarType::U8);
                let ok = self.new_bb();
                let trap = self.trap_bb(TrapReason::ConvOverflow);
                self.finish_bb(SirTerm::CheckedCast {
                    dst: d,
                    src: s,
                    dst_ty: ScalarType::U8,
                    ok_next: ok,
                    trap_bb: trap,
                    orig: 0,
                });
                self.start_bb(ok);
                self.emit(SirInstr::Copy {
                    dst: *dst,
                    src: d,
                    orig: 0,
                });
                Ok(())
            }
            _ => Err(ProjErr::err("LOWER", "v0.6 assignment representation mismatch")),
        }
    }

    fn lower_expr(&mut self, e: &V6Expr, expected: Option<&V6Type>) -> Result<V6Val, ProjErr> {
        match e {
            V6Expr::IntLit(n) => {
                if let Some(V6Type::Scalar(ScalarType::U8)) = expected {
                    let s = self.slot(ScalarType::U8);
                    self.emit(SirInstr::ConstInt {
                        dst: s,
                        ty: ScalarType::U8,
                        val: *n,
                        orig: 0,
                    });
                    return Ok(V6Val::Scalar(s, ScalarType::U8));
                }
                let s = self.const_u64(*n as u64);
                Ok(V6Val::Scalar(s, ScalarType::U64))
            }
            V6Expr::BoolLit(b) => {
                let s = self.const_bool(*b);
                Ok(V6Val::Scalar(s, ScalarType::Bool))
            }
            V6Expr::Var { name, .. } => {
                if let Some((v, _)) = self.vars.get(name).cloned() {
                    return Ok(v);
                }
                if let Some((_, _, cv)) = self.mods[&self.cur_mod].consts.get(name) {
                    let s = self.const_u64(*cv as u64);
                    return Ok(V6Val::Scalar(s, ScalarType::U64));
                }
                Err(ProjErr::err("LOWER", format!("unknown var '{}'", name)))
            }
            V6Expr::Some(inner) => {
                let ty = expected
                    .cloned()
                    .ok_or_else(|| ProjErr::err("LOWER", "missing Option type context for some()"))?;
                let inner_t = match &ty {
                    V6Type::Option(t) => t.as_ref().clone(),
                    _ => return Err(ProjErr::err("LOWER", "expected Option type")),
                };
                let pv = self.lower_expr(inner, Some(&inner_t))?;
                self.emit_construct_adt(&ty, "some", Some(pv))
            }
            V6Expr::NoneLit => {
                let ty = expected
                    .cloned()
                    .ok_or_else(|| ProjErr::err("LOWER", "missing Option type context for none"))?;
                self.emit_construct_adt(&ty, "none", None)
            }
            V6Expr::Ok(inner) => {
                let ty = expected
                    .cloned()
                    .ok_or_else(|| ProjErr::err("LOWER", "missing Result type context for ok()"))?;
                let ok_t = match &ty {
                    V6Type::Result { ok, .. } => ok.as_ref().clone(),
                    _ => return Err(ProjErr::err("LOWER", "expected Result type")),
                };
                let pv = self.lower_expr(inner, Some(&ok_t))?;
                self.emit_construct_adt(&ty, "ok", Some(pv))
            }
            V6Expr::Err(inner) => {
                let ty = expected
                    .cloned()
                    .ok_or_else(|| ProjErr::err("LOWER", "missing Result type context for err()"))?;
                let err_t = match &ty {
                    V6Type::Result { err, .. } => err.as_ref().clone(),
                    _ => return Err(ProjErr::err("LOWER", "expected Result type")),
                };
                let pv = self.lower_expr(inner, Some(&err_t))?;
                self.emit_construct_adt(&ty, "err", Some(pv))
            }
            V6Expr::Ctor {
                mod_alias,
                union_name,
                variant,
                payload,
            } => {
                let tmod = mod_alias.as_deref().unwrap_or(&self.cur_mod).to_string();
                let uty = V6Type::Union {
                    mod_id: tmod,
                    name: union_name.clone(),
                };
                let layout = compute_adt_layout(self.mods, &uty)?;
                let vl = layout
                    .variants
                    .iter()
                    .find(|v| v.name == *variant)
                    .ok_or_else(|| ProjErr::err("LOWER", "unknown variant"))?;
                let pv = match (payload.as_deref(), &vl.payload) {
                    (Some(pe), Some(pty)) => Some(self.lower_expr(pe, Some(pty))?),
                    _ => None,
                };
                self.emit_construct_adt(&uty, variant, pv)
            }
            V6Expr::Call {
                callee_mod,
                fn_name,
                type_args,
                args,
            } => {
                if type_args.is_empty() {
                    if let Some(um) = callee_mod.as_deref() {
                        if self.mods[&self.cur_mod].unions.contains_key(um) {
                            let uty = V6Type::Union {
                                mod_id: self.cur_mod.clone(),
                                name: um.to_string(),
                            };
                            let layout = compute_adt_layout(self.mods, &uty)?;
                            let vl = layout
                                .variants
                                .iter()
                                .find(|v| v.name == *fn_name)
                                .ok_or_else(|| ProjErr::err("LOWER", "unknown variant"))?;
                            let pv = match (args.first(), &vl.payload) {
                                (Some(pe), Some(pty)) => Some(self.lower_expr(pe, Some(pty))?),
                                _ => None,
                            };
                            return self.emit_construct_adt(&uty, fn_name, pv);
                        }
                    }
                }
                let tmod = callee_mod.as_deref().unwrap_or(&self.cur_mod).to_string();
                let mut rtargs = Vec::with_capacity(type_args.len());
                for ta in type_args {
                    rtargs.push(resolve_type_expr(self.mods, &self.cur_mod, &self.subst, ta)?);
                }
                let key = MonoKey {
                    mod_id: tmod,
                    fn_name: fn_name.clone(),
                    type_args: rtargs,
                };
                let inst = self
                    .cache
                    .get(&key)
                    .ok_or_else(|| ProjErr::err("LOWER", format!("missing mono instance {}", fn_name)))?;
                let mut call_args = Vec::new();
                let sret_obj = if inst.ret_ty.is_adt() {
                    let layout = compute_adt_layout(self.mods, &inst.ret_ty)?;
                    let obj = self.stack_obj(layout.size, layout.align);
                    let p = self.addr_of(obj);
                    call_args.push(p);
                    Some((obj, inst.ret_ty.clone()))
                } else {
                    None
                };
                for (arg, (_, pty)) in args.iter().zip(inst.params.iter()) {
                    let av = self.lower_expr(arg, Some(pty))?;
                    match av {
                        V6Val::AdtObj(obj, _) => {
                            let p = self.addr_of(obj);
                            call_args.push(p);
                        }
                        V6Val::Scalar(s, ScalarType::Bool) => {
                            let w = self.bool_to_u64(s);
                            call_args.push(w);
                        }
                        other => {
                            let s = self.as_u64(other)?;
                            call_args.push(s);
                        }
                    }
                }
                if let Some((obj, rty)) = sret_obj {
                    self.emit(SirInstr::Call {
                        dst: None,
                        callee: inst.sym.clone(),
                        args: call_args,
                        orig: 0,
                    });
                    Ok(V6Val::AdtObj(obj, rty))
                } else if inst.ret_ty == V6Type::Scalar(ScalarType::Void) {
                    self.emit(SirInstr::Call {
                        dst: None,
                        callee: inst.sym.clone(),
                        args: call_args,
                        orig: 0,
                    });
                    let z = self.const_u64(0);
                    Ok(V6Val::Scalar(z, ScalarType::Void))
                } else {
                    let dst = self.slot(ScalarType::U64);
                    self.emit(SirInstr::Call {
                        dst: Some(dst),
                        callee: inst.sym.clone(),
                        args: call_args,
                        orig: 0,
                    });
                    if inst.ret_ty == V6Type::Scalar(ScalarType::Bool) {
                        let b = self.slot(ScalarType::Bool);
                        let z = self.const_u64(0);
                        self.emit(SirInstr::PureBin {
                            dst: b,
                            op: BinOp::Ne,
                            lhs: dst,
                            rhs: z,
                            op_ty: ScalarType::U64,
                            orig: 0,
                        });
                        Ok(V6Val::Scalar(b, ScalarType::Bool))
                    } else if inst.ret_ty == V6Type::Scalar(ScalarType::U8) {
                        let d = self.slot(ScalarType::U8);
                        let ok = self.new_bb();
                        let trap = self.trap_bb(TrapReason::ConvOverflow);
                        self.finish_bb(SirTerm::CheckedCast {
                            dst: d,
                            src: dst,
                            dst_ty: ScalarType::U8,
                            ok_next: ok,
                            trap_bb: trap,
                            orig: 0,
                        });
                        self.start_bb(ok);
                        Ok(V6Val::Scalar(d, ScalarType::U8))
                    } else {
                        Ok(V6Val::Scalar(dst, ScalarType::U64))
                    }
                }
            }
            V6Expr::Cast(inner, te) => {
                let target = resolve_type_expr(self.mods, &self.cur_mod, &self.subst, te)?;
                let iv = self.lower_expr(inner, None)?;
                match (iv, target) {
                    (V6Val::Scalar(s, ScalarType::U8), V6Type::Scalar(ScalarType::U64)) => {
                        let d = self.slot(ScalarType::U64);
                        let ok = self.new_bb();
                        let trap = self.trap_bb(TrapReason::ConvOverflow);
                        self.finish_bb(SirTerm::CheckedCast {
                            dst: d,
                            src: s,
                            dst_ty: ScalarType::U64,
                            ok_next: ok,
                            trap_bb: trap,
                            orig: 0,
                        });
                        self.start_bb(ok);
                        Ok(V6Val::Scalar(d, ScalarType::U64))
                    }
                    (V6Val::Scalar(s, ScalarType::U64), V6Type::Scalar(ScalarType::U8)) => {
                        let d = self.slot(ScalarType::U8);
                        let ok = self.new_bb();
                        let trap = self.trap_bb(TrapReason::ConvOverflow);
                        self.finish_bb(SirTerm::CheckedCast {
                            dst: d,
                            src: s,
                            dst_ty: ScalarType::U8,
                            ok_next: ok,
                            trap_bb: trap,
                            orig: 0,
                        });
                        self.start_bb(ok);
                        Ok(V6Val::Scalar(d, ScalarType::U8))
                    }
                    (v, _) => Ok(v),
                }
            }
            V6Expr::Unary(op, inner) => {
                let iv = self.lower_expr(inner, None)?;
                match op {
                    UnOp::Neg => {
                        let s = self.as_u64(iv)?;
                        let z = self.const_u64(0);
                        let d = self.slot(ScalarType::U64);
                        self.emit(SirInstr::WrapBin {
                            dst: d,
                            op_name: String::from("sub"),
                            lhs: z,
                            rhs: s,
                            ty: ScalarType::U64,
                            orig: 0,
                        });
                        Ok(V6Val::Scalar(d, ScalarType::U64))
                    }
                    UnOp::LogNot | UnOp::BitNot => {
                        let b = self.as_bool(iv)?;
                        let f = self.const_bool(false);
                        let d = self.slot(ScalarType::Bool);
                        self.emit(SirInstr::PureBin {
                            dst: d,
                            op: BinOp::Eq,
                            lhs: b,
                            rhs: f,
                            op_ty: ScalarType::Bool,
                            orig: 0,
                        });
                        Ok(V6Val::Scalar(d, ScalarType::Bool))
                    }
                }
            }
            V6Expr::Binary(op, lhs, rhs) => {
                let lv = self.lower_expr(lhs, None)?;
                let rv = self.lower_expr(rhs, None)?;
                match op {
                    BinOp::And | BinOp::Or => {
                        let l = self.as_bool(lv)?;
                        let r = self.as_bool(rv)?;
                        let d = self.slot(ScalarType::Bool);
                        self.emit(SirInstr::PureBin {
                            dst: d,
                            op: *op,
                            lhs: l,
                            rhs: r,
                            op_ty: ScalarType::Bool,
                            orig: 0,
                        });
                        Ok(V6Val::Scalar(d, ScalarType::Bool))
                    }
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        let (l, r, oty) = match (&lv, &rv) {
                            (V6Val::Scalar(ls, ScalarType::Bool), V6Val::Scalar(rs, ScalarType::Bool)) => {
                                (*ls, *rs, ScalarType::Bool)
                            }
                            _ => (self.as_u64(lv)?, self.as_u64(rv)?, ScalarType::U64),
                        };
                        let d = self.slot(ScalarType::Bool);
                        self.emit(SirInstr::PureBin {
                            dst: d,
                            op: *op,
                            lhs: l,
                            rhs: r,
                            op_ty: oty,
                            orig: 0,
                        });
                        Ok(V6Val::Scalar(d, ScalarType::Bool))
                    }
                    _ => {
                        let l = self.as_u64(lv)?;
                        let r = self.as_u64(rv)?;
                        let d = self.slot(ScalarType::U64);
                        self.emit(SirInstr::PureBin {
                            dst: d,
                            op: *op,
                            lhs: l,
                            rhs: r,
                            op_ty: ScalarType::U64,
                            orig: 0,
                        });
                        Ok(V6Val::Scalar(d, ScalarType::U64))
                    }
                }
            }
        }
    }

    fn lower_stmts(&mut self, stmts: &[V6Stmt]) -> Result<bool, ProjErr> {
        for s in stmts {
            match s {
                V6Stmt::Decl { name, ty, init, .. } => {
                    let expected = match ty {
                        Some(te) => Some(resolve_type_expr(
                            self.mods,
                            &self.cur_mod,
                            &self.subst,
                            te,
                        )?),
                        None => None,
                    };
                    let v = self.lower_expr(init, expected.as_ref())?;
                    let vty = match expected {
                        Some(t) => t,
                        None => match &v {
                            V6Val::AdtObj(_, t) => t.clone(),
                            V6Val::Scalar(_, s) => V6Type::Scalar(*s),
                        },
                    };
                    let stored = self.materialize_binding(v, &vty)?;
                    self.vars.insert(name.clone(), (stored, vty));
                }
                V6Stmt::Assign { name, val, .. } => {
                    let (target, vty) = self
                        .vars
                        .get(name)
                        .cloned()
                        .ok_or_else(|| ProjErr::err("LOWER", format!("unknown variable '{}'", name)))?;
                    let rhs = self.lower_expr(val, Some(&vty))?;
                    self.assign_binding(&target, rhs, &vty)?;
                }
                V6Stmt::Return(opt_e, _) => {
                    if let Some(e) = opt_e {
                        let rty = self.ret_ty.clone();
                        let v = self.lower_expr(e, Some(&rty))?;
                        if let Some(sret) = self.sret_slot {
                            match v {
                                V6Val::AdtObj(src_obj, _) => {
                                    let src_p = self.addr_of(src_obj);
                                    self.emit_copy_adt(sret, src_p, &rty)?;
                                }
                                _ => {
                                    return Err(ProjErr::err("LOWER", "expected ADT return value"));
                                }
                            }
                            self.finish_bb(SirTerm::Ret { val: None, orig: 0 });
                        } else {
                            let s = match v {
                                V6Val::Scalar(b, ScalarType::Bool) => {
                                    self.bool_to_u64(b)
                                }
                                other => self.as_u64(other)?,
                            };
                            self.finish_bb(SirTerm::Ret {
                                val: Some(s),
                                orig: 0,
                            });
                        }
                    } else {
                        self.finish_bb(SirTerm::Ret { val: None, orig: 0 });
                    }
                    return Ok(true);
                }
                V6Stmt::If { branches, else_body, .. } => {
                    let join_bb = self.new_bb();
                    let mut all_term = true;
                    for (cond, body, _) in branches {
                        let cv = self.lower_expr(cond, Some(&V6Type::Scalar(ScalarType::Bool)))?;
                        let c = self.as_bool(cv)?;
                        let then_bb = self.new_bb();
                        let next_bb = self.new_bb();
                        self.finish_bb(SirTerm::Branch {
                            cond: c,
                            then_bb,
                            else_bb: next_bb,
                            orig: 0,
                        });
                        self.start_bb(then_bb);
                        let saved = self.vars.clone();
                        let t = self.lower_stmts(body)?;
                        self.vars = saved;
                        if !t {
                            all_term = false;
                            self.finish_bb(SirTerm::Goto {
                                target: join_bb,
                                orig: 0,
                            });
                        }
                        self.start_bb(next_bb);
                    }
                    if let Some((eb, _)) = else_body {
                        let saved = self.vars.clone();
                        let t = self.lower_stmts(eb)?;
                        self.vars = saved;
                        if !t {
                            all_term = false;
                            self.finish_bb(SirTerm::Goto {
                                target: join_bb,
                                orig: 0,
                            });
                        }
                    } else {
                        all_term = false;
                        self.finish_bb(SirTerm::Goto {
                            target: join_bb,
                            orig: 0,
                        });
                    }
                    if all_term {
                        return Ok(true);
                    }
                    self.start_bb(join_bb);
                }
                V6Stmt::While { cond, body, .. } => {
                    let hdr_bb = self.new_bb();
                    let body_bb = self.new_bb();
                    let exit_bb = self.new_bb();
                    self.finish_bb(SirTerm::Goto {
                        target: hdr_bb,
                        orig: 0,
                    });
                    self.start_bb(hdr_bb);
                    let cv = self.lower_expr(cond, Some(&V6Type::Scalar(ScalarType::Bool)))?;
                    let c = self.as_bool(cv)?;
                    self.finish_bb(SirTerm::Branch {
                        cond: c,
                        then_bb: body_bb,
                        else_bb: exit_bb,
                        orig: 0,
                    });
                    self.loop_stack.push((hdr_bb, exit_bb));
                    self.start_bb(body_bb);
                    let saved = self.vars.clone();
                    let t = self.lower_stmts(body)?;
                    self.vars = saved;
                    self.loop_stack.pop();
                    if !t {
                        self.finish_bb(SirTerm::Goto {
                            target: hdr_bb,
                            orig: 0,
                        });
                    }
                    self.start_bb(exit_bb);
                }
                V6Stmt::Continue(_) => {
                    if let Some(&(hdr, _)) = self.loop_stack.last() {
                        self.finish_bb(SirTerm::Goto {
                            target: hdr,
                            orig: 0,
                        });
                        return Ok(true);
                    }
                }
                V6Stmt::Break(_) => {
                    if let Some(&(_, exit)) = self.loop_stack.last() {
                        self.finish_bb(SirTerm::Goto {
                            target: exit,
                            orig: 0,
                        });
                        return Ok(true);
                    }
                }
                V6Stmt::Match { scrutinee, arms, .. } => {
                    let sv = self.lower_expr(scrutinee, None)?;
                    let (src_obj, sty) = match sv {
                        V6Val::AdtObj(obj, ty) => (obj, ty),
                        _ => return Err(ProjErr::err("LOWER", "match scrutinee must be ADT")),
                    };
                    let layout = compute_adt_layout(self.mods, &sty)?;
                    let src_addr = self.addr_of(src_obj);
                    let tag = self.slot(ScalarType::U64);
                    self.emit(SirInstr::LoadMem {
                        dst: tag,
                        addr: src_addr,
                        offset: 0,
                        ty: ScalarType::U64,
                        orig: 0,
                    });
                    let vcount = self.const_u64(layout.variants.len() as u64);
                    let ok_tag = self.new_bb();
                    let bad_tag = self.trap_bb(TrapReason::Bounds);
                    self.finish_bb(SirTerm::CheckedBounds {
                        idx: tag,
                        len: vcount,
                        ok_next: ok_tag,
                        trap_bb: bad_tag,
                        orig: 0,
                    });
                    self.start_bb(ok_tag);
                    let join_bb = self.new_bb();
                    let mut all_term = true;
                    for arm in arms {
                        let vl = layout
                            .variants
                            .iter()
                            .find(|v| v.name == arm.variant)
                            .ok_or_else(|| ProjErr::err("LOWER", "unknown match variant"))?;
                        let tv = self.const_u64(vl.tag);
                        let is_v = self.slot(ScalarType::Bool);
                        self.emit(SirInstr::PureBin {
                            dst: is_v,
                            op: BinOp::Eq,
                            lhs: tag,
                            rhs: tv,
                            op_ty: ScalarType::U64,
                            orig: 0,
                        });
                        let then_bb = self.new_bb();
                        let next_bb = self.new_bb();
                        self.finish_bb(SirTerm::Branch {
                            cond: is_v,
                            then_bb,
                            else_bb: next_bb,
                            orig: 0,
                        });
                        self.start_bb(then_bb);
                        let saved = self.vars.clone();
                        if let (Some(bname), Some(pty)) = (&arm.bind, &vl.payload) {
                            let val = if pty.is_adt() {
                                let playout = compute_adt_layout(self.mods, pty)?;
                                let dst_obj = self.stack_obj(playout.size, playout.align);
                                let dst_p = self.addr_of(dst_obj);
                                let off = self.const_u64(8);
                                let sp = self.slot(ScalarType::U64);
                                self.emit(SirInstr::WrapBin {
                                    dst: sp,
                                    op_name: String::from("add"),
                                    lhs: src_addr,
                                    rhs: off,
                                    ty: ScalarType::U64,
                                    orig: 0,
                                });
                                self.emit_copy_adt(dst_p, sp, pty)?;
                                V6Val::AdtObj(dst_obj, pty.clone())
                            } else if *pty == V6Type::Scalar(ScalarType::Bool) {
                                let w = self.slot(ScalarType::U64);
                                self.emit(SirInstr::LoadMem {
                                    dst: w,
                                    addr: src_addr,
                                    offset: 8,
                                    ty: ScalarType::U64,
                                    orig: 0,
                                });
                                let b = self.slot(ScalarType::Bool);
                                let z = self.const_u64(0);
                                self.emit(SirInstr::PureBin {
                                    dst: b,
                                    op: BinOp::Ne,
                                    lhs: w,
                                    rhs: z,
                                    op_ty: ScalarType::U64,
                                    orig: 0,
                                });
                                V6Val::Scalar(b, ScalarType::Bool)
                            } else if *pty == V6Type::Scalar(ScalarType::U8) {
                                let w = self.slot(ScalarType::U64);
                                self.emit(SirInstr::LoadMem {
                                    dst: w,
                                    addr: src_addr,
                                    offset: 8,
                                    ty: ScalarType::U64,
                                    orig: 0,
                                });
                                let d = self.slot(ScalarType::U8);
                                let ok = self.new_bb();
                                let trap = self.trap_bb(TrapReason::ConvOverflow);
                                self.finish_bb(SirTerm::CheckedCast {
                                    dst: d,
                                    src: w,
                                    dst_ty: ScalarType::U8,
                                    ok_next: ok,
                                    trap_bb: trap,
                                    orig: 0,
                                });
                                self.start_bb(ok);
                                V6Val::Scalar(d, ScalarType::U8)
                            } else {
                                let w = self.slot(ScalarType::U64);
                                self.emit(SirInstr::LoadMem {
                                    dst: w,
                                    addr: src_addr,
                                    offset: 8,
                                    ty: ScalarType::U64,
                                    orig: 0,
                                });
                                V6Val::Scalar(w, ScalarType::U64)
                            };
                            self.vars.insert(bname.clone(), (val, pty.clone()));
                        }
                        let t = self.lower_stmts(&arm.body)?;
                        self.vars = saved;
                        if !t {
                            all_term = false;
                            self.finish_bb(SirTerm::Goto {
                                target: join_bb,
                                orig: 0,
                            });
                        }
                        self.start_bb(next_bb);
                    }
                    self.finish_bb(SirTerm::Trap {
                        reason: TrapReason::Bounds,
                        orig: 0,
                    });
                    if all_term {
                        return Ok(true);
                    }
                    self.start_bb(join_bb);
                }
                V6Stmt::Expr(e, _) => {
                    let _ = self.lower_expr(e, None)?;
                }
            }
        }
        Ok(false)
    }
}

fn lower_v6_mod_instances(
    mods: &BTreeMap<String, V6Mod>,
    cache: &BTreeMap<MonoKey, MonoInstance>,
    mod_id: &str,
) -> Result<(SirModule, Vec<ModuleFnMeta>), ProjErr> {
    let mut sir_fns = Vec::new();
    let mut metas = Vec::new();
    for (key, inst) in cache {
        if key.mod_id != mod_id {
            continue;
        }
        let fd = &mods[mod_id].fns[&key.fn_name];
        let mut lb = V6Lower::new(mods, cache, inst);
        let mut params = Vec::new();
        if inst.ret_ty.is_adt() {
            let sret = lb.slot(ScalarType::U64);
            params.push((sret, ScalarType::U64));
            lb.sret_slot = Some(sret);
        }
        for (pn, pty) in &inst.params {
            if pty.is_adt() {
                let ptr = lb.slot(ScalarType::U64);
                params.push((ptr, ScalarType::U64));
                let layout = compute_adt_layout(mods, pty)?;
                let obj = lb.stack_obj(layout.size, layout.align);
                let dst_p = lb.addr_of(obj);
                lb.emit_copy_adt(dst_p, ptr, pty)?;
                lb.vars
                    .insert(pn.clone(), (V6Val::AdtObj(obj, pty.clone()), pty.clone()));
            } else {
                let ps = lb.slot(ScalarType::U64);
                params.push((ps, ScalarType::U64));
                let val = if *pty == V6Type::Scalar(ScalarType::Bool) {
                    let b = lb.slot(ScalarType::Bool);
                    let z = lb.const_u64(0);
                    lb.emit(SirInstr::PureBin {
                        dst: b,
                        op: BinOp::Ne,
                        lhs: ps,
                        rhs: z,
                        op_ty: ScalarType::U64,
                        orig: 0,
                    });
                    V6Val::Scalar(b, ScalarType::Bool)
                } else if *pty == V6Type::Scalar(ScalarType::U8) {
                    let d = lb.slot(ScalarType::U8);
                    let ok = lb.new_bb();
                    let trap = lb.trap_bb(TrapReason::ConvOverflow);
                    lb.finish_bb(SirTerm::CheckedCast {
                        dst: d,
                        src: ps,
                        dst_ty: ScalarType::U8,
                        ok_next: ok,
                        trap_bb: trap,
                        orig: 0,
                    });
                    lb.start_bb(ok);
                    V6Val::Scalar(d, ScalarType::U8)
                } else {
                    V6Val::Scalar(ps, ScalarType::U64)
                };
                lb.vars.insert(pn.clone(), (val, pty.clone()));
            }
        }
        let terminated = lb.lower_stmts(&fd.body)?;
        if !terminated {
            if inst.ret_ty == V6Type::Scalar(ScalarType::Void) {
                lb.finish_bb(SirTerm::Ret { val: None, orig: 0 });
            } else {
                return Err(ProjErr::err(
                    "LOWER",
                    format!("function '{}' missing return on path", inst.sym),
                ));
            }
        }
        let sir_ret = if inst.ret_ty == V6Type::Scalar(ScalarType::Void) || inst.ret_ty.is_adt() {
            ScalarType::Void
        } else {
            ScalarType::U64
        };
        sir_fns.push(SirFn {
            name: inst.sym.clone(),
            params,
            ret_ty: sir_ret,
            slot_types: lb.slot_types,
            stack_objs: lb.stack_objs,
            entry: 0,
            blocks: lb.blocks,
        });
        metas.push(ModuleFnMeta {
            mir_fn_name: inst.sym.clone(),
            elf_sym: inst.sym.clone(),
            global: true,
        });
    }
    Ok((SirModule { fns: sir_fns }, metas))
}

// ---------------------------------------------------------------------------
// Module Graph Loading & Project Entrypoint
// ---------------------------------------------------------------------------

fn load_v6_graph(
    manifest: &V06Manifest,
    snapshot: &BTreeMap<String, Vec<u8>>,
) -> Result<(BTreeMap<String, V6Mod>, Vec<String>), ProjErr> {
    let mut mods: BTreeMap<String, V6Mod> = BTreeMap::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    queue.push_back(String::from("app"));

    while let Some(mod_id) = queue.pop_front() {
        if mods.contains_key(&mod_id) {
            continue;
        }
        let prefix = format!("{}/{}/", manifest.root, mod_id);
        let mut sources = Vec::new();
        for (rel, bytes) in snapshot {
            if rel.starts_with(&prefix) && rel.ends_with(".laras") {
                sources.push((rel.clone(), bytes.clone()));
            }
        }
        if sources.is_empty() {
            return Err(ProjErr::err(
                "NAME",
                format!("module '{}' has no source files under {}", mod_id, prefix),
            ));
        }
        let mut combined = String::new();
        for (_, bytes) in &sources {
            let txt = std::str::from_utf8(bytes)
                .map_err(|_| ProjErr::err("PARSE", "source is not valid UTF-8"))?;
            combined.push_str(txt);
            combined.push('\n');
        }
        let canon = CanonicalModId {
            pkg: String::from("root"),
            segments: vec![mod_id.clone()],
        };
        let parsed = parse_v6_source(&mod_id, canon, &combined)?;
        for imp in &parsed.imports {
            if !mods.contains_key(imp) {
                queue.push_back(imp.clone());
            }
        }
        mods.insert(mod_id, parsed);
    }

    let order: Vec<String> = mods.keys().cloned().collect();
    Ok((mods, order))
}

pub fn run_v06_project(
    manifest_dir: &Path,
    manifest_text: &str,
    sysroot_opt: Option<&Path>,
    out_opt: Option<&Path>,
    do_build: bool,
) -> Result<(), ProjErr> {
    let manifest = parse_v06_manifest(manifest_text)?;
    let sysroot = sysroot_opt
        .ok_or_else(|| ProjErr::err("CLI", "profile 0.6 requires --sysroot DIR"))?;
    let sysroot_files = verify_and_collect_sysroot(sysroot)?;
    let mut snapshot: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    collect_snapshot(manifest_dir, manifest_dir, &mut snapshot)?;
    for (k, v) in sysroot_files {
        if snapshot.insert(k.clone(), v).is_some() {
            return Err(ProjErr::err(
                "SYSROOT",
                format!("logical sysroot name '{}' collides with project file", k),
            ));
        }
    }
    let ld_path = verify_lock(manifest_dir, &snapshot, &[], &[])?;

    let (mods, order) = load_v6_graph(&manifest, &snapshot)?;
    if !mods.get("app").map_or(false, |m| m.fns.contains_key("main")) {
        return Err(ProjErr::err("ENTRY", "missing app.main"));
    }

    let entry_key = MonoKey {
        mod_id: String::from("app"),
        fn_name: String::from("main"),
        type_args: Vec::new(),
    };
    let mut engine = MonoEngine::new(&mods);
    engine.run_check(entry_key)?;

    if !do_build {
        return Ok(());
    }

    let target = resolve_target(&manifest.target)
        .map_err(|e| ProjErr::policy(format!("target error: {:?}", e)))?;
    let stage = env::temp_dir().join(format!("laras_v06_{}", std::process::id()));
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage)
        .map_err(|e| ProjErr::err("IO", format!("cannot create stage dir: {}", e)))?;

    let mut ld_inputs: Vec<PathBuf> = Vec::new();
    let cfg = AllocConfig::default();

    for mod_id in &order {
        let (sir, fn_metas) = lower_v6_mod_instances(&mods, &engine.cache, mod_id)?;
        if sir.fns.is_empty() {
            continue;
        }
        validate_sir_module(&sir).map_err(|e| ProjErr::err("SIR", format!("{:?}", e)))?;
        let mir = lower_sir_module_to_mir(&sir)
            .map_err(|e| ProjErr::err("MIR", format!("{}", e)))?;
        validate_mir_module(BASELINE64, &mir)
            .map_err(|e| ProjErr::err("MIR", format!("{:?}", e)))?;
        let mut allocs: Vec<ValidatedAlloc> = Vec::with_capacity(mir.fns.len());
        for f in &mir.fns {
            let res = alloc_fn(&cfg, f)
                .map_err(|e| ProjErr::err("REGALLOC", format!("{}: {:?}", f.name, e)))?;
            let val = validate_alloc(&cfg, f, &res)
                .map_err(|e| ProjErr::err("REGALLOC", format!("{}: {:?}", f.name, e)))?;
            allocs.push(val);
        }
        let triples: Vec<_> = mir
            .fns
            .iter()
            .zip(allocs.iter())
            .zip(fn_metas.iter())
            .map(|((f, a), m)| (f, a, m))
            .collect();
        let obj_spec = compile_module_object(&target, &triples, &[], &[])
            .map_err(|e| ProjErr::err("CODEGEN", format!("{}", e)))?;
        let obj_bytes = emit_elf64_rel_full(&obj_spec);
        validate_elf64_rel_full(&obj_bytes)
            .map_err(|e| ProjErr::err("ELF_REL", format!("{:?}", e)))?;
        let obj_path = stage.join(format!("mod__{}.o", mods[mod_id].canon_id.encode()));
        fs::write(&obj_path, &obj_bytes)
            .map_err(|e| ProjErr::err("IO", format!("write {}: {}", obj_path.display(), e)))?;
        ld_inputs.push(obj_path);
    }

    let entry_sym = mangle_fn(&mods["app"].canon_id, "main");
    let stub_spec = emit_project_start_stub_obj(&entry_sym);
    let stub_bytes = emit_elf64_rel_full(&stub_spec);
    validate_elf64_rel_full(&stub_bytes)
        .map_err(|e| ProjErr::err("ELF_REL", format!("start stub: {:?}", e)))?;
    let stub_path = stage.join("stub___start.o");
    fs::write(&stub_path, &stub_bytes)
        .map_err(|e| ProjErr::err("IO", format!("write stub___start.o: {}", e)))?;
    ld_inputs.insert(0, stub_path);

    if let Ok(ev) = env::var("LARAS_EVIDENCE_DIR") {
        if !ev.is_empty() {
            write_evidence_copy(Path::new(&ev), &ld_inputs);
        }
    }

    let exe_path = stage.join("out.elf");
    let output = Command::new(&ld_path)
        .arg("-static")
        .arg("-e")
        .arg("_start")
        .arg("-o")
        .arg(&exe_path)
        .args(&ld_inputs)
        .output()
        .map_err(|e| ProjErr::err("LINK", format!("failed to invoke ld: {}", e)))?;
    if !output.status.success() {
        let _ = fs::remove_dir_all(&stage);
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(ProjErr::err("LINK", format!("ld failed: {}", stderr.trim())));
    }

    let exe_bytes = fs::read(&exe_path)
        .map_err(|e| ProjErr::err("IO", format!("read linked exe: {}", e)))?;
    validate_elf64_exec_multi(&exe_bytes)
        .map_err(|e| ProjErr::err("LINK", format!("ELF validation failed: {:?}", e)))?;

    atomic_publish(out_opt.unwrap(), &exe_bytes, true)?;
    let _ = fs::remove_dir_all(&stage);
    Ok(())
}

// ---------------------------------------------------------------------------
// Canonical formatter for profile 0.6 (comment trivia preserved)
// ---------------------------------------------------------------------------

fn bin_prec(op: BinOp) -> u8 {
    match op {
        BinOp::Or => 1,
        BinOp::And => 2,
        BinOp::BitOr => 3,
        BinOp::BitXor => 4,
        BinOp::BitAnd => 5,
        BinOp::Eq | BinOp::Ne => 6,
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => 7,
        BinOp::Shl | BinOp::Shr => 8,
        BinOp::Add | BinOp::Sub => 9,
        BinOp::Mul | BinOp::Div | BinOp::Rem => 10,
    }
}

fn expr_prec(e: &V6Expr) -> u8 {
    match e {
        V6Expr::Binary(op, _, _) => bin_prec(*op),
        V6Expr::Unary(..) => 11,
        V6Expr::Cast(..) => 12,
        _ => 13,
    }
}

fn fmt_expr_min(e: &V6Expr, min: u8) -> String {
    let s = fmt_expr(e);
    if expr_prec(e) < min {
        format!("({})", s)
    } else {
        s
    }
}

fn fmt_ty(t: &V6TypeExpr) -> String {
    match t {
        V6TypeExpr::Scalar(s) => s.as_str().to_string(),
        V6TypeExpr::Named(n) => n.clone(),
        V6TypeExpr::QualNamed(m, n) => format!("{}.{}", m, n),
        V6TypeExpr::Option(i) => format!("Option<{}>", fmt_ty(i)),
        V6TypeExpr::Result(a, b) => format!("Result<{}, {}>", fmt_ty(a), fmt_ty(b)),
    }
}

fn fmt_expr(e: &V6Expr) -> String {
    match e {
        V6Expr::IntLit(n) => n.to_string(),
        V6Expr::BoolLit(b) => b.to_string(),
        V6Expr::Var { name, .. } => name.clone(),
        V6Expr::Some(i) => format!("some({})", fmt_expr(i)),
        V6Expr::NoneLit => String::from("none"),
        V6Expr::Ok(i) => format!("ok({})", fmt_expr(i)),
        V6Expr::Err(i) => format!("err({})", fmt_expr(i)),
        V6Expr::Ctor {
            mod_alias,
            union_name,
            variant,
            payload,
        } => {
            let mut s = String::new();
            if let Some(m) = mod_alias {
                s.push_str(m);
                s.push('.');
            }
            s.push_str(union_name);
            s.push('.');
            s.push_str(variant);
            if let Some(p) = payload {
                s.push('(');
                s.push_str(&fmt_expr(p));
                s.push(')');
            }
            s
        }
        V6Expr::Call {
            callee_mod,
            fn_name,
            type_args,
            args,
        } => {
            let mut s = String::new();
            if let Some(m) = callee_mod {
                s.push_str(m);
                s.push('.');
            }
            s.push_str(fn_name);
            if !type_args.is_empty() {
                s.push('<');
                for (i, t) in type_args.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&fmt_ty(t));
                }
                s.push('>');
            }
            s.push('(');
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    s.push_str(", ");
                }
                s.push_str(&fmt_expr(a));
            }
            s.push(')');
            s
        }
        V6Expr::Cast(inner, ty) => {
            format!("{} as {}", fmt_expr_min(inner, 12), fmt_ty(ty))
        }
        V6Expr::Unary(op, inner) => {
            let operand = fmt_expr_min(inner, 11);
            match op {
                UnOp::Neg => format!("-{}", operand),
                UnOp::LogNot => format!("not {}", operand),
                UnOp::BitNot => format!("not {}", operand),
            }
        }
        V6Expr::Binary(op, l, r) => {
            let p = bin_prec(*op);
            format!(
                "{} {} {}",
                fmt_expr_min(l, p),
                op.as_str(),
                fmt_expr_min(r, p + 1)
            )
        }
    }
}

fn stmt_line(s: &V6Stmt) -> usize {
    match s {
        V6Stmt::Decl { line, .. }
        | V6Stmt::Assign { line, .. }
        | V6Stmt::If { line, .. }
        | V6Stmt::While { line, .. }
        | V6Stmt::Match { line, .. } => line.line,
        V6Stmt::Return(_, l) | V6Stmt::Break(l) | V6Stmt::Continue(l) | V6Stmt::Expr(_, l) => {
            l.line
        }
    }
}

struct V6Formatter<'a> {
    comments: &'a [Comment],
    ci: usize,
    out: String,
}

impl<'a> V6Formatter<'a> {
    fn new(comments: &'a [Comment]) -> Self {
        Self {
            comments,
            ci: 0,
            out: String::new(),
        }
    }

    fn line(&mut self, indent: usize, text: &str) {
        for _ in 0..indent {
            self.out.push_str("    ");
        }
        self.out.push_str(text.trim_end());
        self.out.push('\n');
    }

    /// Emits standalone comments that precede `src_line` at the depth the
    /// lexer recorded for each comment (never inferred from the next node).
    fn drain_before(&mut self, src_line: usize) {
        while self.ci < self.comments.len() && self.comments[self.ci].line < src_line {
            let c = &self.comments[self.ci];
            let (level, text) = (c.level, c.text.clone());
            self.line(level, &text);
            self.ci += 1;
        }
    }

    /// Emits one statement/header line, then its same-line comment exactly once.
    fn emit_line(&mut self, indent: usize, text: &str, src_line: usize) {
        let mut t = text.to_string();
        let mut after: Option<Comment> = None;
        if src_line > 0 && self.ci < self.comments.len() && self.comments[self.ci].line == src_line {
            let c = self.comments[self.ci].clone();
            self.ci += 1;
            if c.inline {
                t.push_str("  ");
                t.push_str(&c.text);
            } else {
                // Guard: a standalone comment can never share a code line.
                after = Some(c);
            }
        }
        self.line(indent, &t);
        if let Some(c) = after {
            self.line(c.level, &c.text);
        }
    }

    fn fmt_stmts(&mut self, stmts: &[V6Stmt], indent: usize) {
        for s in stmts {
            let line = stmt_line(s);
            self.drain_before(line);
            match s {
                V6Stmt::Decl {
                    is_mut,
                    name,
                    ty,
                    init,
                    ..
                } => {
                    let mut t = String::new();
                    if *is_mut {
                        t.push_str("mut ");
                    }
                    t.push_str(name);
                    if let Some(te) = ty {
                        t.push_str(": ");
                        t.push_str(&fmt_ty(te));
                    }
                    t.push_str(" := ");
                    t.push_str(&fmt_expr(init));
                    self.emit_line(indent, &t, line);
                }
                V6Stmt::Assign { name, val, .. } => {
                    let t = format!("{} = {}", name, fmt_expr(val));
                    self.emit_line(indent, &t, line);
                }
                V6Stmt::Return(e, _) => {
                    let t = match e {
                        Some(e) => format!("return {}", fmt_expr(e)),
                        None => String::from("return"),
                    };
                    self.emit_line(indent, &t, line);
                }
                V6Stmt::Break(_) => self.emit_line(indent, "break", line),
                V6Stmt::Continue(_) => self.emit_line(indent, "continue", line),
                V6Stmt::Expr(e, _) => {
                    let t = fmt_expr(e);
                    self.emit_line(indent, &t, line);
                }
                V6Stmt::If {
                    branches,
                    else_body,
                    ..
                } => {
                    for (i, (cond, body, bl)) in branches.iter().enumerate() {
                        self.drain_before(bl.line);
                        let kw = if i == 0 { "if" } else { "elif" };
                        let h = format!("{} {}:", kw, fmt_expr(cond));
                        self.emit_line(indent, &h, bl.line);
                        self.fmt_stmts(body, indent + 1);
                    }
                    if let Some((eb, el)) = else_body {
                        self.drain_before(el.line);
                        self.emit_line(indent, "else:", el.line);
                        self.fmt_stmts(eb, indent + 1);
                    }
                }
                V6Stmt::While { cond, body, .. } => {
                    let h = format!("while {}:", fmt_expr(cond));
                    self.emit_line(indent, &h, line);
                    self.fmt_stmts(body, indent + 1);
                }
                V6Stmt::Match { scrutinee, arms, .. } => {
                    let h = format!("match {}:", fmt_expr(scrutinee));
                    self.emit_line(indent, &h, line);
                    for arm in arms {
                        let al = arm.line.line;
                        self.drain_before(al);
                        let ah = match &arm.bind {
                            Some(b) => format!("{}({}):", arm.variant, b),
                            None => format!("{}:", arm.variant),
                        };
                        self.emit_line(indent + 1, &ah, al);
                        self.fmt_stmts(&arm.body, indent + 2);
                    }
                }
            }
        }
    }
}

/// Canonical profile 0.6 formatting: LF, four-space indent, one final LF,
/// no trailing whitespace, comments kept in relative order.
pub fn format_v6_mod(m: &V6Mod) -> String {
    let mut f = V6Formatter::new(&m.comments);
    for item in &m.item_order {
        let il = item.line.line;
        f.drain_before(il);
        match &item.kind {
            V6ItemKind::Import(name) => f.emit_line(0, &format!("import {}", name), il),
            V6ItemKind::Const(name) => {
                let (is_pub, ty, val) = m.consts.get(name).expect("const in order list");
                let mut t = String::new();
                if *is_pub {
                    t.push_str("pub ");
                }
                t.push_str(&format!("const {}: {} = {}", name, fmt_ty(ty), val));
                f.emit_line(0, &t, il);
            }
            V6ItemKind::Union(name) => {
                let u = m.unions.get(name).expect("union in order list");
                let mut t = String::new();
                if u.is_pub {
                    t.push_str("pub ");
                }
                t.push_str(&format!("union {}:", u.name));
                f.emit_line(0, &t, il);
                for v in &u.variants {
                    f.drain_before(v.line.line);
                    let vt = match &v.payload {
                        Some(pty) => format!("{}({})", v.name, fmt_ty(pty)),
                        None => v.name.clone(),
                    };
                    f.emit_line(1, &vt, v.line.line);
                }
            }
            V6ItemKind::Fn(name) => {
                let fd = m.fns.get(name).expect("fn in order list");
                let mut h = String::new();
                if fd.is_pub {
                    h.push_str("pub ");
                }
                h.push_str("fn ");
                h.push_str(&fd.name);
                if !fd.type_params.is_empty() {
                    h.push('<');
                    h.push_str(&fd.type_params.join(", "));
                    h.push('>');
                }
                h.push('(');
                for (i, (pn, pt)) in fd.params.iter().enumerate() {
                    if i > 0 {
                        h.push_str(", ");
                    }
                    h.push_str(pn);
                    h.push_str(": ");
                    h.push_str(&fmt_ty(pt));
                }
                h.push(')');
                if let Some(rt) = &fd.ret_ty {
                    h.push_str(" -> ");
                    h.push_str(&fmt_ty(rt));
                }
                h.push(':');
                f.emit_line(0, &h, il);
                f.fmt_stmts(&fd.body, 1);
            }
        }
    }
    while f.ci < f.comments.len() {
        let c = f.comments[f.ci].clone();
        if c.inline && f.out.ends_with('\n') && f.out.len() > 1 {
            // Last resort: keep an unattached inline comment on its line.
            f.out.pop();
            f.out.push_str("  ");
            f.out.push_str(&c.text);
            f.out.push('\n');
        } else {
            f.line(c.level, &c.text);
        }
        f.ci += 1;
    }
    f.out
}

/// Production AST equality with spans and comment trivia ignored.
pub fn ast_eq_ignoring_spans(a: &V6Mod, b: &V6Mod) -> bool {
    let mut a = a.clone();
    let mut b = b.clone();
    a.comments.clear();
    b.comments.clear();
    a == b
}

// ---------------------------------------------------------------------------
// Internal Unit Tests (limits, tags, layout, cycles, >> parsing, scope)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_key(m: &str, f: &str, ta: Vec<V6Type>) -> MonoKey {
        MonoKey {
            mod_id: m.to_string(),
            fn_name: f.to_string(),
            type_args: ta,
        }
    }

    #[test]
    fn tag_validator_first_last_oob() {
        assert_eq!(validate_adt_tag(0, 3), Ok(0));
        assert_eq!(validate_adt_tag(2, 3), Ok(2));
        assert!(validate_adt_tag(3, 3).is_err());
        assert!(validate_adt_tag(u64::MAX, 3).is_err());
        assert!(validate_adt_tag(0, 0).is_err());
    }

    #[test]
    fn mono_limits_exact_chain_and_unique_keys() {
        let k64: Vec<MonoKey> = (0..MAX_MONO_CHAIN)
            .map(|i| mk_key("app", &format!("f{}", i), vec![V6Type::Scalar(ScalarType::U64)]))
            .collect();
        // Depth 63 -> 64th allowed
        let k_last = mk_key("app", "flast", vec![V6Type::Scalar(ScalarType::U64)]);
        assert!(check_mono_limits(&k_last, &k64[..MAX_MONO_CHAIN - 1], 0, true).is_ok());
        // Depth 64 -> 65th rejected with EXPANSION
        let err = check_mono_limits(&k_last, &k64, 0, true).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR EXPANSION"), "got: {}", err.msg);

        // Unique key limit: 4096th (cache_len == 4095) allowed, 4097th rejected
        assert!(check_mono_limits(&k_last, &[], MAX_MONO_KEYS - 1, true).is_ok());
        let err2 = check_mono_limits(&k_last, &[], MAX_MONO_KEYS, true).unwrap_err();
        assert!(err2.msg.contains("PROJECT_ERR EXPANSION"), "got: {}", err2.msg);
    }

    #[test]
    fn mono_same_key_recursion_ok_growth_rejected() {
        let base = mk_key("app", "f", vec![V6Type::Scalar(ScalarType::U64)]);
        let grown = mk_key(
            "app",
            "f",
            vec![V6Type::Option(Box::new(V6Type::Scalar(ScalarType::U64)))],
        );
        // Same-key recursion allowed
        assert!(check_mono_limits(&base, &[base.clone()], 1, false).is_ok());
        // Strictly growing type rejected with EXPANSION
        let err = check_mono_limits(&grown, &[base], 1, true).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR EXPANSION"), "got: {}", err.msg);
    }

    #[test]
    fn layout_empty_union_is_8_bytes() {
        let src = "union Tag:\n    a\n    b\n";
        let m = parse_v6_source(
            "app",
            CanonicalModId {
                pkg: String::from("root"),
                segments: vec![String::from("app")],
            },
            src,
        )
        .unwrap();
        let mut mods = BTreeMap::new();
        mods.insert("app".to_string(), m);
        let uty = V6Type::Union {
            mod_id: "app".to_string(),
            name: "Tag".to_string(),
        };
        let layout = compute_adt_layout(&mods, &uty).unwrap();
        assert_eq!(layout.size, 8);
        assert_eq!(layout.align, 8);
        assert_eq!(layout.variants.len(), 2);
        assert_eq!(layout.variants[0].tag, 0);
        assert_eq!(layout.variants[1].tag, 1);
    }

    #[test]
    fn nested_type_gt_gt_and_shift_operator_coexist() {
        let src = r#"fn ident<T>(x: T) -> T:
    return x
pub fn main() -> u64:
    a: Option<Option<u64>> := some(some(84))
    match ident<Option<Option<u64>>>(a):
        some(inner):
            match inner:
                some(v):
                    return v >> 1
                none:
                    return 0
        none:
            return 0
"#;
        let m = parse_v6_source(
            "app",
            CanonicalModId {
                pkg: String::from("root"),
                segments: vec![String::from("app")],
            },
            src,
        )
        .unwrap();
        let mut mods = BTreeMap::new();
        mods.insert("app".to_string(), m);
        let mut eng = MonoEngine::new(&mods);
        eng.run_check(mk_key("app", "main", vec![])).expect("nested >> and shift >> must parse & check");
    }

    #[test]
    fn match_arm_scope_isolated() {
        let src = r#"union Item:
    value(u64)
    empty
pub fn main() -> u64:
    a := Item.value(42)
    match a:
        value(n):
            return n
        empty:
            return n
"#;
        let m = parse_v6_source(
            "app",
            CanonicalModId {
                pkg: String::from("root"),
                segments: vec![String::from("app")],
            },
            src,
        )
        .unwrap();
        let mut mods = BTreeMap::new();
        mods.insert("app".to_string(), m);
        let mut eng = MonoEngine::new(&mods);
        let err = eng.run_check(mk_key("app", "main", vec![])).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR SCOPE"), "got: {}", err.msg);
    }

    fn check_src(src: &str) -> Result<(), ProjErr> {
        let m = parse_v6_source(
            "app",
            CanonicalModId {
                pkg: String::from("root"),
                segments: vec![String::from("app")],
            },
            src,
        )?;
        let mut mods = BTreeMap::new();
        mods.insert("app".to_string(), m);
        let mut eng = MonoEngine::new(&mods);
        eng.run_check(mk_key("app", "main", vec![]))
    }

    #[test]
    fn f01_result_param_must_be_handled() {
        let src = r#"fn take(r: Result<u64, u8>) -> u64:
    return 42
pub fn main() -> u64:
    return take(err(7))
"#;
        let err = check_src(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn f01_result_payload_only_binds_active_arm() {
        let dropped = r#"pub fn main() -> u64:
    box: Option<Result<u64, u8>> := some(err(42))
    match box:
        some(r):
            return 42
        none:
            return 91
"#;
        let err = check_src(dropped).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR RESULT"), "got: {}", err.msg);
        let handled = r#"pub fn main() -> u64:
    box: Option<Result<u64, u8>> := some(ok(42))
    match box:
        some(r):
            match r:
                ok(n):
                    return n
                err(e):
                    return e as u64
        none:
            return 91
"#;
        assert!(check_src(handled).is_ok());
    }

    #[test]
    fn f01_double_transfer_rejected_at_second_use() {
        let src = r#"fn take(r: Result<u64, u8>) -> u64:
    match r:
        ok(n):
            return n
        err(e):
            return e as u64
pub fn main() -> u64:
    x: Result<u64, u8> := ok(42)
    y := take(x)
    return take(x)
"#;
        let err = check_src(src).unwrap_err();
        assert!(
            err.msg.contains("PROJECT_ERR RESULT") && err.msg.contains("already matched or moved"),
            "got: {}",
            err.msg
        );
    }

    #[test]
    fn f01_double_transfer_same_call_rejected() {
        let src = r#"fn pair(a: Result<u64, u8>, b: Result<u64, u8>) -> u64:
    match a:
        ok(n):
            match b:
                ok(m):
                    return n
                err(e):
                    return e as u64
        err(e):
            match b:
                ok(m):
                    return m
                err(f):
                    return f as u64
pub fn main() -> u64:
    x: Result<u64, u8> := ok(1)
    return pair(x, x)
"#;
        let err = check_src(src).unwrap_err();
        assert!(
            err.msg.contains("PROJECT_ERR RESULT") && err.msg.contains("already matched or moved"),
            "got: {}",
            err.msg
        );
    }

    #[test]
    fn f01_transfer_in_exclusive_branches_ok() {
        let src = r#"fn take(r: Result<u64, u8>) -> u64:
    match r:
        ok(n):
            return n
        err(e):
            return e as u64
pub fn main() -> u64:
    x: Result<u64, u8> := ok(42)
    if true:
        y := take(x)
        return y
    else:
        z := take(x)
        return z
"#;
        assert!(check_src(src).is_ok());
    }

    #[test]
    fn f01_generic_result_transfer_ok() {
        let src = r#"fn ident<T>(v: T) -> T:
    return v
pub fn main() -> u64:
    x: Result<u64, u8> := ok(42)
    r := ident<Result<u64, u8>>(x)
    match r:
        ok(n):
            return n
        err(e):
            return e as u64
"#;
        assert!(check_src(src).is_ok());
    }

    #[test]
    fn f01_generic_result_param_drop_rejected() {
        let src = r#"fn discard<T>(v: T) -> u64:
    return 42
pub fn main() -> u64:
    return discard<Result<u64, u8>>(ok(1))
"#;
        let err = check_src(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR RESULT"), "got: {}", err.msg);
    }

    fn parse_app(src: &str) -> V6Mod {
        parse_v6_source(
            "app",
            CanonicalModId {
                pkg: String::from("root"),
                segments: vec![String::from("app")],
            },
            src,
        )
        .unwrap()
    }

    fn fmt_case(input: &str, gold: &str) {
        let mine = parse_app(input);
        let out = format_v6_mod(&mine);
        assert_eq!(out, gold, "formatter output must equal gold bytes");
        let reparsed = parse_app(&out);
        assert!(ast_eq_ignoring_spans(&mine, &reparsed), "AST must survive formatting");
        let gold_ast = parse_app(gold);
        assert!(
            ast_eq_ignoring_spans(&gold_ast, &reparsed),
            "canonical shape must match gold"
        );
        assert_eq!(format_v6_mod(&gold_ast), gold, "idempotent on gold");
        assert_ne!(out, input, "input is not canonical");
    }

    #[test]
    fn formatter_matches_dx_gold_pairs() {
        fmt_case(
            include_str!("../tests/dx/generic/input.laras"),
            include_str!("../tests/dx/generic/gold.laras"),
        );
        fmt_case(
            include_str!("../tests/dx/rewrite/input.laras"),
            include_str!("../tests/dx/rewrite/gold.laras"),
        );
        fmt_case(
            include_str!("../tests/dx/value/input.laras"),
            include_str!("../tests/dx/value/gold.laras"),
        );
        fmt_case(
            include_str!("../tests/dx/nested/input.laras"),
            include_str!("../tests/dx/nested/gold.laras"),
        );
    }

    #[test]
    fn formatter_preserves_comments_precedence_and_shifts() {
        let rewrite = include_str!("../tests/dx/rewrite/input.laras");
        let out = format_v6_mod(&parse_app(rewrite));
        assert!(out.contains("# keep this comment"));
        assert!(out.contains("// preserve"));

        let prec = "pub fn main() -> u64:\n    return (1 + 2) * 3 + 4\n";
        let po = format_v6_mod(&parse_app(prec));
        assert_eq!(po, prec);
        assert!(ast_eq_ignoring_spans(&parse_app(prec), &parse_app(&po)));

        let shifts = r#"fn ident<T>(x: T) -> T:
    return x
pub fn main() -> u64:
    a: Option<Option<u64>> := some(some(84))
    return ident<Option<Option<u64>>>(a) >> 1
"#;
        let so = format_v6_mod(&parse_app(shifts));
        assert!(so.contains("ident<Option<Option<u64>>>(a) >> 1"));
        assert!(ast_eq_ignoring_spans(&parse_app(shifts), &parse_app(&so)));
    }

    fn collect_stmt_nodes(stmts: &[V6Stmt], base: &str, out: &mut Vec<(String, usize)>) {
        for (si, s) in stmts.iter().enumerate() {
            let p = format!("{}.s{}", base, si);
            out.push((p.clone(), stmt_line(s)));
            match s {
                V6Stmt::If {
                    branches,
                    else_body,
                    ..
                } => {
                    for (bi, (_, body, bl)) in branches.iter().enumerate() {
                        let bp = format!("{}.if{}", p, bi);
                        out.push((bp.clone(), bl.line));
                        collect_stmt_nodes(body, &bp, out);
                    }
                    if let Some((eb, el)) = else_body {
                        let ep = format!("{}.else", p);
                        out.push((ep.clone(), el.line));
                        collect_stmt_nodes(eb, &ep, out);
                    }
                }
                V6Stmt::While { body, .. } => collect_stmt_nodes(body, &format!("{}.while", p), out),
                V6Stmt::Match { arms, .. } => {
                    for (ai, arm) in arms.iter().enumerate() {
                        let ap = format!("{}.arm{}", p, ai);
                        out.push((ap.clone(), arm.line.line));
                        collect_stmt_nodes(&arm.body, &ap, out);
                    }
                }
                _ => {}
            }
        }
    }

    fn node_lines(m: &V6Mod) -> Vec<(String, usize)> {
        let mut out = Vec::new();
        for (ii, item) in m.item_order.iter().enumerate() {
            let base = format!("item{}", ii);
            out.push((base.clone(), item.line.line));
            match &item.kind {
                V6ItemKind::Import(_) | V6ItemKind::Const(_) => {}
                V6ItemKind::Union(name) => {
                    for (vi, v) in m.unions.get(name).unwrap().variants.iter().enumerate() {
                        out.push((format!("{}.variant{}", base, vi), v.line.line));
                    }
                }
                V6ItemKind::Fn(name) => {
                    collect_stmt_nodes(
                        &m.fns.get(name).unwrap().body,
                        &format!("{}.body", base),
                        &mut out,
                    );
                }
            }
        }
        out
    }

    /// (node path, side, text) per comment, derived from AST node locations.
    fn attachments(m: &V6Mod) -> Vec<(String, &'static str, String)> {
        let nodes = node_lines(m);
        let mut out = Vec::new();
        for c in &m.comments {
            if c.inline {
                if let Some((p, _)) = nodes.iter().find(|(_, l)| *l == c.line) {
                    out.push((p.clone(), "inline", c.text.clone()));
                    continue;
                }
            }
            match nodes.iter().find(|(_, l)| *l > c.line) {
                Some((p, _)) => out.push((p.clone(), "before", c.text.clone())),
                None => out.push((String::from("EOF"), "after", c.text.clone())),
            }
        }
        out
    }

    #[test]
    fn formatter_keeps_comment_attachment() {
        let cases = [
            (
                include_str!("../tests/dx08/variant/input.laras"),
                include_str!("../tests/dx08/variant/gold.laras"),
            ),
            (
                include_str!("../tests/dx08/branch/input.laras"),
                include_str!("../tests/dx08/branch/gold.laras"),
            ),
            (
                include_str!("../tests/dx08/nested/input.laras"),
                include_str!("../tests/dx08/nested/gold.laras"),
            ),
            (
                include_str!("../tests/dx08/plain/input.laras"),
                include_str!("../tests/dx08/plain/gold.laras"),
            ),
        ];
        for (input, gold) in cases {
            let mi = parse_app(input);
            let out = format_v6_mod(&mi);
            assert_eq!(out, gold, "formatter output must equal gold bytes");
            let mg = parse_app(gold);
            assert_eq!(
                attachments(&mi),
                attachments(&mg),
                "attachment must match gold"
            );
            assert_eq!(attachments(&mi), attachments(&parse_app(&out)));
            assert!(ast_eq_ignoring_spans(&mi, &mg));
            assert_eq!(format_v6_mod(&mg), gold, "gold must be canonical");
        }
    }

    #[test]
    fn formatter_attaches_identical_comments_by_position() {
        let src = "union Pair:\n    first(u64)  # same\n    second(u8)  # same\npub fn main() -> u64:\n    a := Pair.first(1)\n    match a:\n        first(n):\n            return n\n        second(e):\n            return 2\n";
        let m = parse_app(src);
        let out = format_v6_mod(&m);
        assert_eq!(out.matches("# same").count(), 2);
        assert!(out.contains("first(u64)  # same"));
        assert!(out.contains("second(u8)  # same"));
        assert_eq!(attachments(&m), attachments(&parse_app(&out)));
    }

    #[test]
    fn formatter_keeps_trailing_comments_before_dedent_and_eof() {
        let src = "pub fn main() -> u64:\n    if true:\n        return 1\n        # trailing inner\n    # trailing if\n    return 2\n# eof\n";
        let m = parse_app(src);
        let out = format_v6_mod(&m);
        assert!(out.contains("        # trailing inner"), "got: {}", out);
        assert!(out.contains("    # trailing if"), "got: {}", out);
        assert!(out.ends_with("# eof\n"), "got: {}", out);
        assert_eq!(attachments(&m), attachments(&parse_app(&out)));
    }

    #[test]
    fn diagnostic_spans_come_from_ast() {
        let cases = [
            (
                "pub fn main() -> u64:\n    x: Option<u64> := some(42)\n    x = none\n    match x:\n        some(n):\n            return n\n        none:\n            return 91\n",
                "WRITE",
                (3, 5, 6),
            ),
            (
                "union Item:\n    value(u64)\n    empty\npub fn main() -> u64:\n    a := Item.value(42)\n    match a:\n        value(n):\n            return n\n        empty:\n            return n\n",
                "SCOPE",
                (10, 20, 21),
            ),
            // Same location, different identifier: the span is not a textual search.
            (
                "union Item:\n    value(u64)\n    empty\npub fn main() -> u64:\n    a := Item.value(42)\n    match a:\n        value(m):\n            return m\n        empty:\n            return q\n",
                "SCOPE",
                (10, 20, 21),
            ),
            (
                "pub fn main() -> u64:\n    x: Result<u64, u8> := ok(42)\n    return 42\n",
                "RESULT",
                (2, 5, 6),
            ),
        ];
        for (src, code, want) in cases {
            let err = check_src(src).unwrap_err();
            let d = err.diag.expect("span-bearing diagnostic");
            assert_eq!(d.code, code);
            assert_eq!((d.span.line, d.span.column, d.span.end_column), want);
        }
    }
}
