//! LARAS v0.5 System Programming pipeline (`profile=0.5`).
//! Reuses shared semantic authorities (`laras_semantic::types` and `laras_semantic::borrow`),
//! separate `ET_REL` compilation (`codegen::compile_module_object`), and static ELF validation.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use laras_encode::elf::{emit_elf64_rel_full, validate_elf64_rel_full};
use laras_encode::target::resolve_target;
use laras_frontend::ast::{
    AssignOp, BinOp, ConstDecl, Expr, FnDecl, Item, Module, ScalarType, Stmt, Type, UnOp,
};
use laras_frontend::parse_source;
use laras_link::validate_elf64_exec_multi;
use laras_cgen::{emit_c_module, COptions};
use laras_mir::{lower_sir_module_to_mir, validate_mir_module, MirModule, BASELINE64};
use laras_regalloc::linear::{alloc_fn, validate_alloc, AllocConfig, ValidatedAlloc};
use laras_semantic::borrow::{
    check_borrow_cfg, BorrowCfg, BorrowCfgNode, CallArgLoan, EscapeRef, Loan, LoanCopy,
};
use laras_semantic::types::{can_widen, in_range, is_int_type, TrapReason};
use laras_sir::ir::{BlockId, SirBlock, SirFn, SirInstr, SirModule, SirTerm, SlotId, StackObjSpec};
use laras_sir::validate_sir_module;

use crate::codegen::{compile_module_object, emit_project_start_stub_obj, ModuleFnMeta};
use crate::project::{
    atomic_publish, find_ld_path, mangle_fn, sha256_hex, write_evidence_copy, CanonicalModId,
    ProjErr, REQUIRED_KEYS,
};
use crate::sysroot::{resolve_sysroot, verify_and_collect_sysroot};

pub const CAP_ARGS: u8 = 1 << 0;
pub const CAP_STDIN: u8 = 1 << 1;
pub const CAP_STDOUT: u8 = 1 << 2;
pub const CAP_STDERR: u8 = 1 << 3;
pub const CAP_FS_READ: u8 = 1 << 4;
pub const CAP_FS_CREATE: u8 = 1 << 5;
pub const CAP_HEAP: u8 = 1 << 6;

const V05_REQUIRED_KEYS: &[&str] = &[
    "profile", "target", "os", "abi", "features", "opt", "root", "kind", "entry", "policy", "dep",
    "native", "caps",
];

#[derive(Clone, Debug)]
pub struct V05Manifest {
    pub target: String,
    pub root: String,
    pub entry: String,
    pub caps: u8,
}

fn cap_bit(name: &str) -> Option<u8> {
    match name {
        "args" => Some(CAP_ARGS),
        "stdin" => Some(CAP_STDIN),
        "stdout" => Some(CAP_STDOUT),
        "stderr" => Some(CAP_STDERR),
        "fs_read" => Some(CAP_FS_READ),
        "fs_create" => Some(CAP_FS_CREATE),
        "heap" => Some(CAP_HEAP),
        _ => None,
    }
}

fn cap_name(bit: u8) -> &'static str {
    match bit {
        CAP_ARGS => "args",
        CAP_STDIN => "stdin",
        CAP_STDOUT => "stdout",
        CAP_STDERR => "stderr",
        CAP_FS_READ => "fs_read",
        CAP_FS_CREATE => "fs_create",
        CAP_HEAP => "heap",
        _ => "unknown",
    }
}

fn linux_fn_cap(name: &str) -> u8 {
    match name {
        "arg" => CAP_ARGS,
        "stdin" => CAP_STDIN,
        "stdout" => CAP_STDOUT,
        "stderr" => CAP_STDERR,
        "open_read" => CAP_FS_READ,
        "open_path" => CAP_FS_READ,
        "create_new" => CAP_FS_CREATE,
        "create_exec" => CAP_FS_CREATE,
        "create_file" => CAP_FS_CREATE,
        "make_dir" => CAP_FS_CREATE,
        "argc" => CAP_ARGS,
        "alloc" => CAP_HEAP,
        _ => 0,
    }
}

fn parse_caps(raw: &str) -> Result<u8, ProjErr> {
    if raw.is_empty() {
        return Ok(0);
    }
    let mut bits = 0u8;
    for tok in raw.split(',') {
        if tok.is_empty() {
            return Err(ProjErr::policy("CAP_UNKNOWN: empty capability token"));
        }
        let bit = cap_bit(tok).ok_or_else(|| {
            ProjErr::policy(format!("CAP_UNKNOWN: unknown capability '{}'", tok))
        })?;
        if (bits & bit) != 0 {
            return Err(ProjErr::policy(format!(
                "CAP_UNKNOWN: duplicate capability '{}'",
                tok
            )));
        }
        bits |= bit;
    }
    Ok(bits)
}

pub fn parse_v05_manifest(text: &str) -> Result<V05Manifest, ProjErr> {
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
        if !V05_REQUIRED_KEYS.contains(&k) {
            return Err(ProjErr::err("MANIFEST", format!("foreign key '{}' in laras.mod", k)));
        }
        if map.contains_key(k) {
            return Err(ProjErr::err("MANIFEST", format!("duplicate key '{}' in laras.mod", k)));
        }
        map.insert(k.to_string(), v.to_string());
    }
    for &k in V05_REQUIRED_KEYS {
        if !map.contains_key(k) {
            return Err(ProjErr::err("MANIFEST", format!("missing required key '{}'", k)));
        }
    }
    let _ = REQUIRED_KEYS;
    let target = map["target"].clone();
    if target != "baseline64" {
        return Err(ProjErr::policy(format!(
            "ERR_POLICY_DEFERRED_TARGET target '{}' is DEFERRED or unsupported",
            target
        )));
    }
    if !map["features"].trim().is_empty() {
        return Err(ProjErr::policy("ERR_POLICY features must be empty for profile 0.5"));
    }
    let caps = parse_caps(&map["caps"])?;
    if map["profile"] != "0.5" {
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
        return Err(ProjErr::err("MANIFEST", "profile 0.5 requires kind=exe"));
    }
    if map["entry"] != "app.main" {
        return Err(ProjErr::err("ENTRY", "profile 0.5 requires entry=app.main"));
    }
    if !map["dep"].is_empty() {
        return Err(ProjErr::err("MANIFEST", "profile 0.5 requires empty dep"));
    }
    if !map["native"].is_empty() {
        return Err(ProjErr::err("MANIFEST", "profile 0.5 requires empty native"));
    }
    let root = crate::project::validate_rel_path(&map["root"], "root")?;
    Ok(V05Manifest {
        target,
        root,
        entry: map["entry"].clone(),
        caps,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum V5Type {
    Scalar(ScalarType),
    Array(Box<V5Type>, usize),
    Slice { is_mut: bool, inner: Box<V5Type> },
    Result { ok: Box<V5Type>, err: Box<V5Type> },
    ReadHandle,
    WriteHandle,
    OwnedReadFile,
    OwnedWriteFile,
    OwnedFile,
    HeapOwner,
}

impl V5Type {
    fn is_linear(&self) -> bool {
        matches!(
            self,
            V5Type::OwnedReadFile | V5Type::OwnedWriteFile | V5Type::OwnedFile | V5Type::HeapOwner
        )
    }

    fn is_sret(&self) -> bool {
        matches!(self, V5Type::Result { .. } | V5Type::Slice { .. } | V5Type::HeapOwner)
    }

    fn word_count(&self) -> usize {
        match self {
            V5Type::Scalar(ScalarType::Void) => 0,
            V5Type::Slice { .. } | V5Type::HeapOwner => 2,
            V5Type::Result { .. } => 3,
            _ => 1,
        }
    }
}

fn resolve_v5_type(ty: &Type) -> Result<V5Type, ProjErr> {
    match ty {
        Type::Scalar(s) => Ok(V5Type::Scalar(*s)),
        Type::Array(inner, len) => {
            let n = usize::try_from(*len)
                .map_err(|_| ProjErr::err("TYPE", "array length out of range"))?;
            Ok(V5Type::Array(Box::new(resolve_v5_type(inner)?), n))
        }
        Type::Slice { is_mut, inner } => Ok(V5Type::Slice {
            is_mut: *is_mut,
            inner: Box::new(resolve_v5_type(inner)?),
        }),
        Type::Result(ok, err) => Ok(V5Type::Result {
            ok: Box::new(resolve_v5_type(ok)?),
            err: Box::new(resolve_v5_type(err)?),
        }),
        Type::Named(n) => match n.as_str() {
            "ReadHandle" => Ok(V5Type::ReadHandle),
            "WriteHandle" => Ok(V5Type::WriteHandle),
            "OwnedReadFile" => Ok(V5Type::OwnedReadFile),
            "OwnedWriteFile" => Ok(V5Type::OwnedWriteFile),
            "OwnedFile" => Ok(V5Type::OwnedFile),
            "HeapOwner" => Ok(V5Type::HeapOwner),
            other => Err(ProjErr::err("NAME", format!("unknown type '{}'", other))),
        },
        other => Err(ProjErr::err(
            "TYPE",
            format!("unsupported type '{}' in profile 0.5", other.to_str_repr()),
        )),
    }
}

fn int_lit_val(e: &Expr) -> Option<i128> {
    match e {
        Expr::IntLit(v) => i128::try_from(*v).ok(),
        Expr::UnOp(UnOp::Neg, inner) => {
            if let Expr::IntLit(v) = inner.as_ref() {
                i128::try_from(*v).ok().and_then(|x| x.checked_neg())
            } else {
                None
            }
        }
        _ => None,
    }
}

fn v5_compat(got: &V5Type, expected: &V5Type, expr: Option<&Expr>) -> bool {
    if got == expected {
        return true;
    }
    match (got, expected) {
        (V5Type::Scalar(ScalarType::Bool), V5Type::Scalar(d)) if *d != ScalarType::Bool => false,
        (V5Type::Scalar(s), V5Type::Scalar(ScalarType::Bool)) if *s != ScalarType::Bool => false,
        (V5Type::Scalar(s), V5Type::Scalar(d)) => {
            if can_widen(*s, *d) {
                return true;
            }
            if is_int_type(*d) {
                if let Some(e) = expr {
                    if let Some(v) = int_lit_val(e) {
                        return in_range(*d, v);
                    }
                }
            }
            false
        }
        (V5Type::OwnedReadFile, V5Type::ReadHandle | V5Type::OwnedFile) => true,
        (V5Type::OwnedWriteFile, V5Type::WriteHandle | V5Type::OwnedFile) => true,
        (
            V5Type::Slice {
                is_mut: true,
                inner: a,
            },
            V5Type::Slice {
                is_mut: false,
                inner: b,
            },
        ) => a == b,
        _ => false,
    }
}

#[derive(Clone, Debug)]
struct V5Mod {
    id: String,
    canon_id: CanonicalModId,
    is_sysroot: bool,
    imports: BTreeSet<String>,
    consts: BTreeMap<String, (ConstDecl, u64)>,
    fns: BTreeMap<String, FnDecl>,
}

fn parse_v5_mod(
    id: &str,
    is_sysroot: bool,
    files: Vec<(String, Vec<u8>)>,
) -> Result<V5Mod, ProjErr> {
    if !is_sysroot && (id == "linux" || id == "machine") {
        return Err(ProjErr::policy(format!(
            "PRIVILEGE: user module cannot shadow reserved namespace '{}'",
            id
        )));
    }
    let mut imports = BTreeSet::new();
    let mut consts = BTreeMap::new();
    let mut fns = BTreeMap::new();
    for (rel, bytes) in files {
        let src = String::from_utf8(bytes)
            .map_err(|_| ProjErr::err("SYNTAX", format!("non-utf8 source '{}'", rel)))?;
        let parsed: Module = parse_source(&src)
            .map_err(|d| ProjErr::err("SYNTAX", format!("{}: {:?}", rel, d)))?;
        for item in parsed.items {
            match item {
                Item::Import(segs) => {
                    let target = segs.join(".");
                    if target == "machine" && !is_sysroot {
                        return Err(ProjErr::policy(
                            "PRIVILEGE: access to internal 'machine' module denied",
                        ));
                    }
                    imports.insert(target);
                }
                Item::Const(c) => {
                    let v = match &c.val {
                        Expr::IntLit(n) => u64::try_from(*n)
                            .map_err(|_| ProjErr::err("CONST", format!("const '{}' overflow", c.name)))?,
                        _ => {
                            return Err(ProjErr::err(
                                "CONST",
                                format!("const '{}' must be integer literal", c.name),
                            ));
                        }
                    };
                    consts.insert(c.name.clone(), (c, v));
                }
                Item::Fn(f) => {
                    if fns.contains_key(&f.name) {
                        return Err(ProjErr::err("DUP", format!("duplicate fn '{}'", f.name)));
                    }
                    fns.insert(f.name.clone(), f);
                }
                _ => {
                    return Err(ProjErr::err(
                        "MANIFEST",
                        "unsupported top-level item in profile 0.5 module",
                    ));
                }
            }
        }
    }
    let pkg = if is_sysroot {
        String::from("@linux")
    } else {
        String::from("root")
    };
    let canon_id = CanonicalModId {
        pkg,
        segments: id.split('.').map(|s| s.to_string()).collect(),
    };
    Ok(V5Mod {
        id: id.to_string(),
        canon_id,
        is_sysroot,
        imports,
        consts,
        fns,
    })
}

fn discover_files(snapshot: &BTreeMap<String, Vec<u8>>, dir_prefix: &str) -> Vec<(String, Vec<u8>)> {
    let prefix = format!("{}/", dir_prefix);
    let mut out = Vec::new();
    for (k, v) in snapshot {
        if let Some(rest) = k.strip_prefix(&prefix) {
            if !rest.contains('/') && rest.ends_with(".laras") {
                out.push((k.clone(), v.clone()));
            }
        }
    }
    out
}

fn load_v5_graph(
    manifest: &V05Manifest,
    snapshot: &BTreeMap<String, Vec<u8>>,
) -> Result<(BTreeMap<String, V5Mod>, Vec<String>), ProjErr> {
    let mut mods: BTreeMap<String, V5Mod> = BTreeMap::new();
    let mut state: BTreeMap<String, u8> = BTreeMap::new();
    let mut order: Vec<String> = Vec::new();

    fn dfs(
        manifest: &V05Manifest,
        snapshot: &BTreeMap<String, Vec<u8>>,
        mod_id: &str,
        mods: &mut BTreeMap<String, V5Mod>,
        state: &mut BTreeMap<String, u8>,
        order: &mut Vec<String>,
    ) -> Result<(), ProjErr> {
        if mod_id == "machine" {
            return Ok(());
        }
        match state.get(mod_id).copied().unwrap_or(0) {
            2 => return Ok(()),
            1 => return Err(ProjErr::err("CYCLE", format!("import cycle on '{}'", mod_id))),
            _ => {}
        }
        state.insert(mod_id.to_string(), 1);
        let (is_sysroot, files) = if mod_id == "linux" {
            let mut fs_vec = Vec::new();
            for (k, v) in snapshot {
                if k.starts_with("@linux/") && k.ends_with(".laras") {
                    fs_vec.push((k.clone(), v.clone()));
                }
            }
            (true, fs_vec)
        } else {
            if mod_id == "machine" {
                return Err(ProjErr::policy("PRIVILEGE: cannot import 'machine'"));
            }
            let dir = format!("{}/{}", manifest.root, mod_id.replace('.', "/"));
            let fs_vec = discover_files(snapshot, &dir);
            if fs_vec.is_empty() {
                return Err(ProjErr::err("MODULE", format!("module '{}' not found", mod_id)));
            }
            (false, fs_vec)
        };
        let unit = parse_v5_mod(mod_id, is_sysroot, files)?;
        let deps: Vec<String> = unit.imports.iter().cloned().collect();
        for d in &deps {
            if d == "machine" && !is_sysroot {
                return Err(ProjErr::policy(
                    "PRIVILEGE: access to internal 'machine' module denied",
                ));
            }
        }
        mods.insert(mod_id.to_string(), unit);
        for d in deps {
            dfs(manifest, snapshot, &d, mods, state, order)?;
        }
        state.insert(mod_id.to_string(), 2);
        order.push(mod_id.to_string());
        Ok(())
    }

    dfs(manifest, snapshot, "app", &mut mods, &mut state, &mut order)?;
    Ok((mods, order))
}

fn collect_calls_expr(
    e: &Expr,
    cur_mod: &str,
    is_sysroot: bool,
    out: &mut Vec<(String, String)>,
) -> Result<(), ProjErr> {
    match e {
        Expr::Call(segs, args) => {
            for a in args {
                collect_calls_expr(a, cur_mod, is_sysroot, out)?;
            }
            if segs.len() >= 2 {
                let target_mod = segs[..segs.len() - 1].join(".");
                let target_fn = segs.last().unwrap().clone();
                if target_mod == "machine" && !is_sysroot {
                    return Err(ProjErr::policy(
                        "PRIVILEGE: direct call to internal 'machine' primitive denied",
                    ));
                }
                if target_mod != "machine" {
                    out.push((target_mod, target_fn));
                }
            } else if segs.len() == 1 {
                let name = &segs[0];
                if name != "slice" {
                    out.push((cur_mod.to_string(), name.clone()));
                }
            }
            Ok(())
        }
        Expr::UnOp(_, a) | Expr::Cast(a, _) => collect_calls_expr(a, cur_mod, is_sysroot, out),
        Expr::BinOp(_, a, b) | Expr::Index(a, b) => {
            collect_calls_expr(a, cur_mod, is_sysroot, out)?;
            collect_calls_expr(b, cur_mod, is_sysroot, out)
        }
        Expr::ArrayLit(es) => {
            for a in es {
                collect_calls_expr(a, cur_mod, is_sysroot, out)?;
            }
            Ok(())
        }
        Expr::Field(a, _) => collect_calls_expr(a, cur_mod, is_sysroot, out),
        _ => Ok(()),
    }
}

fn collect_calls_stmts(
    stmts: &[Stmt],
    cur_mod: &str,
    is_sysroot: bool,
    out: &mut Vec<(String, String)>,
) -> Result<(), ProjErr> {
    for s in stmts {
        match s {
            Stmt::Decl { init: Some(e), .. }
            | Stmt::Assign { val: e, .. }
            | Stmt::Return(Some(e)) => {
                collect_calls_expr(e, cur_mod, is_sysroot, out)?;
            }
            Stmt::AssignPlace { target, val, .. } => {
                collect_calls_expr(target, cur_mod, is_sysroot, out)?;
                collect_calls_expr(val, cur_mod, is_sysroot, out)?;
            }
            Stmt::Unsafe(b) => collect_calls_stmts(b, cur_mod, is_sysroot, out)?,
            Stmt::If {
                branches,
                else_body,
            } => {
                for (c, b) in branches {
                    collect_calls_expr(c, cur_mod, is_sysroot, out)?;
                    collect_calls_stmts(b, cur_mod, is_sysroot, out)?;
                }
                if let Some(eb) = else_body {
                    collect_calls_stmts(eb, cur_mod, is_sysroot, out)?;
                }
            }
            Stmt::While { cond, body } => {
                collect_calls_expr(cond, cur_mod, is_sysroot, out)?;
                collect_calls_stmts(body, cur_mod, is_sysroot, out)?;
            }
            Stmt::Match {
                scrutinee,
                ok_arm,
                err_arm,
            } => {
                collect_calls_expr(scrutinee, cur_mod, is_sysroot, out)?;
                if let Some((_, b)) = ok_arm {
                    collect_calls_stmts(b, cur_mod, is_sysroot, out)?;
                }
                if let Some((_, b)) = err_arm {
                    collect_calls_stmts(b, cur_mod, is_sysroot, out)?;
                }
            }
            Stmt::Call { callee, args } => {
                for a in args {
                    collect_calls_expr(a, cur_mod, is_sysroot, out)?;
                }
                if callee.len() >= 2 {
                    let target_mod = callee[..callee.len() - 1].join(".");
                    let target_fn = callee.last().unwrap().clone();
                    if target_mod == "machine" && !is_sysroot {
                        return Err(ProjErr::policy(
                            "PRIVILEGE: direct call to internal 'machine' primitive denied",
                        ));
                    }
                    if target_mod != "machine" {
                        out.push((target_mod, target_fn));
                    }
                } else if callee.len() == 1 && callee[0] != "slice" {
                    out.push((cur_mod.to_string(), callee[0].clone()));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn check_capabilities_v05(
    manifest: &V05Manifest,
    mods: &BTreeMap<String, V5Mod>,
) -> Result<(), ProjErr> {
    let mut visited: BTreeSet<(String, String)> = BTreeSet::new();
    let mut queue: VecDeque<(String, String)> = VecDeque::new();
    let entry = (String::from("app"), String::from("main"));
    visited.insert(entry.clone());
    queue.push_back(entry);

    let mut req_caps = 0u8;
    while let Some((mid, fname)) = queue.pop_front() {
        if mid == "linux" {
            req_caps |= linux_fn_cap(&fname);
            continue;
        }
        let Some(m) = mods.get(&mid) else {
            continue;
        };
        let Some(fd) = m.fns.get(&fname) else {
            continue;
        };
        let mut callees = Vec::new();
        collect_calls_stmts(&fd.body, &mid, m.is_sysroot, &mut callees)?;
        for c in callees {
            if c.0 == "linux" {
                req_caps |= linux_fn_cap(&c.1);
            }
            if visited.insert(c.clone()) {
                queue.push_back(c);
            }
        }
    }

    let missing = req_caps & !manifest.caps;
    if missing != 0 {
        let mut names = Vec::new();
        for bit in [
            CAP_ARGS,
            CAP_STDIN,
            CAP_STDOUT,
            CAP_STDERR,
            CAP_FS_READ,
            CAP_FS_CREATE,
            CAP_HEAP,
        ] {
            if (missing & bit) != 0 {
                names.push(cap_name(bit));
            }
        }
        return Err(ProjErr::policy(format!(
            "CAP: missing required capabilities: {}",
            names.join(",")
        )));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Semantic, Direction, Result, Ownership & Shared Borrow Checker (v0.5)
// ---------------------------------------------------------------------------

struct V5Env<'a> {
    mods: &'a BTreeMap<String, V5Mod>,
    cur_mod: &'a str,
    is_sysroot: bool,
    vars: BTreeMap<String, (usize, V5Type, bool)>, // name -> (binding_id, type, is_mut)
    next_id: usize,
    nodes: Vec<BorrowCfgNode>,
    ret_ty: V5Type,
    loop_stack: Vec<(usize, Vec<usize>)>, // (continue_target, break_preds)
}

impl<'a> V5Env<'a> {
    fn new(mods: &'a BTreeMap<String, V5Mod>, cur_mod: &'a str, is_sysroot: bool, ret_ty: V5Type) -> Self {
        Self {
            mods,
            cur_mod,
            is_sysroot,
            vars: BTreeMap::new(),
            next_id: 1,
            nodes: Vec::new(),
            ret_ty,
            loop_stack: Vec::new(),
        }
    }

    fn record_loan_init(
        &self,
        dst_bid: usize,
        dst_ty: &V5Type,
        init_expr: &Expr,
        node: &mut BorrowCfgNode,
    ) {
        if let Expr::Call(segs, args) = init_expr {
            if segs.len() == 2 && segs[0] == "linux" && segs[1] == "bytes" {
                if let Some(Expr::Var(hname)) = args.first() {
                    if let Some((hid, _, _)) = self.vars.get(hname) {
                        node.creates_loan = Some(Loan {
                            holder: dst_bid,
                            root: *hid,
                            is_mut: true,
                        });
                    }
                }
            } else if segs.len() == 1 && segs[0] == "slice" {
                if let Some(Expr::Var(base_name)) = args.first() {
                    if let Some((base_bid, base_ty, base_mut)) = self.vars.get(base_name) {
                        match base_ty {
                            V5Type::Slice {
                                is_mut: src_mut, ..
                            } => {
                                let dst_is_mut = match dst_ty {
                                    V5Type::Slice { is_mut, .. } => *is_mut,
                                    _ => *src_mut,
                                };
                                node.copy_loan = Some(LoanCopy {
                                    dst: dst_bid,
                                    src: *base_bid,
                                    dst_is_mut,
                                });
                            }
                            V5Type::Array(_, _) => {
                                let dst_is_mut = match dst_ty {
                                    V5Type::Slice { is_mut, .. } => *is_mut,
                                    _ => *base_mut,
                                };
                                node.creates_loan = Some(Loan {
                                    holder: dst_bid,
                                    root: *base_bid,
                                    is_mut: dst_is_mut,
                                });
                            }
                            _ => {}
                        }
                    }
                }
            }
        } else if let Expr::Var(src_name) = init_expr {
            if matches!(dst_ty, V5Type::Slice { .. }) {
                if let Some((src_bid, V5Type::Slice { is_mut: src_mut, .. }, _)) =
                    self.vars.get(src_name)
                {
                    let dst_is_mut = match dst_ty {
                        V5Type::Slice { is_mut, .. } => *is_mut,
                        _ => *src_mut,
                    };
                    node.copy_loan = Some(LoanCopy {
                        dst: dst_bid,
                        src: *src_bid,
                        dst_is_mut,
                    });
                }
            }
        }
    }

    fn fresh_id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn push_node(&mut self, n: BorrowCfgNode) -> usize {
        let idx = self.nodes.len();
        self.nodes.push(n);
        idx
    }

    fn lookup_fn(&self, segs: &[String]) -> Result<(String, String, &'a FnDecl), ProjErr> {
        if segs.len() >= 2 {
            let mname = segs[..segs.len() - 1].join(".");
            let fname = segs.last().unwrap().clone();
            let m = self
                .mods
                .get(&mname)
                .ok_or_else(|| ProjErr::err("MODULE", format!("unknown module '{}'", mname)))?;
            let fd = m
                .fns
                .get(&fname)
                .ok_or_else(|| ProjErr::err("NAME", format!("unknown fn '{}.{}'", mname, fname)))?;
            if !self.mods[self.cur_mod].imports.contains(&mname) {
                return Err(ProjErr::err("IMPORT", format!("module '{}' not imported", mname)));
            }
            if !fd.is_pub {
                return Err(ProjErr::err("VISIBILITY", format!("fn '{}.{}' is private", mname, fname)));
            }
            Ok((mname, fname, fd))
        } else if segs.len() == 1 {
            let fname = segs[0].clone();
            let m = &self.mods[self.cur_mod];
            let fd = m
                .fns
                .get(&fname)
                .ok_or_else(|| ProjErr::err("NAME", format!("unknown fn '{}'", fname)))?;
            Ok((self.cur_mod.to_string(), fname, fd))
        } else {
            Err(ProjErr::err("NAME", "empty callee"))
        }
    }

    fn check_machine_call(&self, name: &str, args: &[Expr], node: &mut BorrowCfgNode) -> Result<V5Type, ProjErr> {
        if !self.is_sysroot {
            return Err(ProjErr::policy(
                "PRIVILEGE: access to internal 'machine' primitive denied",
            ));
        }
        for a in args {
            let _ = self.check_expr(a, node)?;
        }
        match name {
            "syscall" | "argc" | "argv_ptr" | "wrap_sub" | "slice_ptr" | "slice_len"
            | "addr_of" | "unwrap_read_fd" | "unwrap_write_fd" | "unwrap_fd" | "heap_ptr"
            | "heap_len" => Ok(V5Type::Scalar(ScalarType::U64)),
            "load_u8" => Ok(V5Type::Scalar(ScalarType::U8)),
            "read_handle" => Ok(V5Type::ReadHandle),
            "write_handle" => Ok(V5Type::WriteHandle),
            "wrap_fd_read" => Ok(V5Type::OwnedReadFile),
            "wrap_fd_write" => Ok(V5Type::OwnedWriteFile),
            "make_heap" => Ok(V5Type::HeapOwner),
            "make_slice" => Ok(V5Type::Slice {
                is_mut: false,
                inner: Box::new(V5Type::Scalar(ScalarType::U8)),
            }),
            "make_mut_slice" => Ok(V5Type::Slice {
                is_mut: true,
                inner: Box::new(V5Type::Scalar(ScalarType::U8)),
            }),
            "ok" | "err" => Ok(self.ret_ty.clone()),
            other => Err(ProjErr::err("NAME", format!("unknown machine primitive '{}'", other))),
        }
    }

    fn check_linux_call_constraints(
        &self,
        fname: &str,
        args: &[Expr],
        arg_tys: &[V5Type],
        node: &mut BorrowCfgNode,
    ) -> Result<(), ProjErr> {
        match fname {
            "read" => {
                if arg_tys.len() != 2 {
                    return Err(ProjErr::err("TYPE", "linux.read expects 2 arguments"));
                }
                if !matches!(arg_tys[0], V5Type::ReadHandle | V5Type::OwnedReadFile) {
                    return Err(ProjErr::err(
                        "DIRECTION",
                        "linux.read requires a readable handle",
                    ));
                }
                match &arg_tys[1] {
                    V5Type::Slice {
                        is_mut: true,
                        inner,
                    } if **inner == V5Type::Scalar(ScalarType::U8) => {}
                    V5Type::Slice { is_mut: false, .. } => {
                        return Err(ProjErr::err(
                            "WRITE",
                            "linux.read requires a mutable slice<mut u8> buffer",
                        ));
                    }
                    _ => {
                        return Err(ProjErr::err(
                            "TYPE",
                            "linux.read buffer must be slice<mut u8>",
                        ));
                    }
                }
            }
            "write_all" => {
                if arg_tys.len() != 2 {
                    return Err(ProjErr::err("TYPE", "linux.write_all expects 2 arguments"));
                }
                if !matches!(arg_tys[0], V5Type::WriteHandle | V5Type::OwnedWriteFile) {
                    return Err(ProjErr::err(
                        "DIRECTION",
                        "linux.write_all requires a writable handle",
                    ));
                }
                match &arg_tys[1] {
                    V5Type::Slice { inner, .. } if **inner == V5Type::Scalar(ScalarType::U8) => {}
                    _ => {
                        return Err(ProjErr::err(
                            "TYPE",
                            "linux.write_all buffer must be slice<u8>",
                        ));
                    }
                }
            }
            "close" => {
                if arg_tys.len() != 1 {
                    return Err(ProjErr::err("TYPE", "linux.close expects 1 argument"));
                }
                if !matches!(
                    arg_tys[0],
                    V5Type::OwnedReadFile | V5Type::OwnedWriteFile | V5Type::OwnedFile
                ) {
                    return Err(ProjErr::err(
                        "DIRECTION",
                        "linux.close requires an owned file handle",
                    ));
                }
                if let Expr::Var(vname) = &args[0] {
                    if let Some((bid, _, _)) = self.vars.get(vname) {
                        node.consumes_owner.push(*bid);
                    }
                }
            }
            "free" => {
                if arg_tys.len() != 1 {
                    return Err(ProjErr::err("TYPE", "linux.free expects 1 argument"));
                }
                if !matches!(arg_tys[0], V5Type::HeapOwner) {
                    return Err(ProjErr::err("TYPE", "linux.free requires HeapOwner"));
                }
                if let Expr::Var(vname) = &args[0] {
                    if let Some((bid, _, _)) = self.vars.get(vname) {
                        node.consumes_owner.push(*bid);
                    }
                }
            }
            "bytes" => {
                if arg_tys.len() != 1 || !matches!(arg_tys[0], V5Type::HeapOwner) {
                    return Err(ProjErr::err("TYPE", "linux.bytes requires HeapOwner"));
                }
                if let Expr::Var(vname) = &args[0] {
                    if let Some((bid, _, _)) = self.vars.get(vname) {
                        node.uses_owner.push(*bid);
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn check_expr(&self, e: &Expr, node: &mut BorrowCfgNode) -> Result<V5Type, ProjErr> {
        match e {
            Expr::IntLit(_) => Ok(V5Type::Scalar(ScalarType::U64)),
            Expr::BoolLit(_) => Ok(V5Type::Scalar(ScalarType::Bool)),
            Expr::Var(name) => {
                if let Some((bid, ty, _)) = self.vars.get(name) {
                    node.uses.push(*bid);
                    if ty.is_linear() {
                        node.uses_owner.push(*bid);
                    }
                    return Ok(ty.clone());
                }
                if let Some((c, _)) = self.mods[self.cur_mod].consts.get(name) {
                    let s = match &c.ty {
                        Some(Type::Scalar(sc)) => *sc,
                        _ => ScalarType::U64,
                    };
                    return Ok(V5Type::Scalar(s));
                }
                Err(ProjErr::err("NAME", format!("unknown variable '{}'", name)))
            }
            Expr::ArrayLit(elems) => {
                if elems.is_empty() {
                    return Err(ProjErr::err("TYPE", "empty array literal unsupported"));
                }
                for el in elems {
                    let t = self.check_expr(el, node)?;
                    if !v5_compat(&t, &V5Type::Scalar(ScalarType::U8), Some(el)) {
                        return Err(ProjErr::err("TYPE", "array literal element must fit u8"));
                    }
                }
                Ok(V5Type::Array(
                    Box::new(V5Type::Scalar(ScalarType::U8)),
                    elems.len(),
                ))
            }
            Expr::Index(base, idx) => {
                let bty = self.check_expr(base, node)?;
                let ity = self.check_expr(idx, node)?;
                if !matches!(ity, V5Type::Scalar(s) if is_int_type(s)) {
                    return Err(ProjErr::err("TYPE", "index must be integer"));
                }
                match bty {
                    V5Type::Array(inner, _) | V5Type::Slice { inner, .. } => Ok(*inner),
                    _ => Err(ProjErr::err("TYPE", "cannot index non-array/slice")),
                }
            }
            Expr::UnOp(op, a) => {
                let t = self.check_expr(a, node)?;
                match op {
                    UnOp::LogNot => {
                        if t != V5Type::Scalar(ScalarType::Bool) {
                            return Err(ProjErr::err("TYPE", "not requires bool"));
                        }
                        Ok(V5Type::Scalar(ScalarType::Bool))
                    }
                    UnOp::Neg | UnOp::BitNot => Ok(t),
                }
            }
            Expr::BinOp(op, a, b) => {
                let ta = self.check_expr(a, node)?;
                let tb = self.check_expr(b, node)?;
                match op {
                    BinOp::And | BinOp::Or => {
                        if ta != V5Type::Scalar(ScalarType::Bool)
                            || tb != V5Type::Scalar(ScalarType::Bool)
                        {
                            return Err(ProjErr::err("TYPE", "logical op requires bool"));
                        }
                        Ok(V5Type::Scalar(ScalarType::Bool))
                    }
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        Ok(V5Type::Scalar(ScalarType::Bool))
                    }
                    _ => {
                        let _ = tb;
                        Ok(ta)
                    }
                }
            }
            Expr::Cast(a, dst) => {
                let _ = self.check_expr(a, node)?;
                Ok(V5Type::Scalar(*dst))
            }
            Expr::Call(segs, args) => {
                if segs.len() == 2 && segs[0] == "machine" {
                    return self.check_machine_call(&segs[1], args, node);
                }
                if segs.len() == 1 && segs[0] == "slice" {
                    if args.len() != 3 {
                        return Err(ProjErr::err("TYPE", "slice(buf, start, count) expects 3 args"));
                    }
                    let (is_mut, inner) = match &args[0] {
                        Expr::Var(vname) => {
                            let Some((bid, bty, bmut)) = self.vars.get(vname) else {
                                return Err(ProjErr::err("NAME", format!("unknown '{}'", vname)));
                            };
                            node.uses.push(*bid);
                            match bty {
                                V5Type::Array(in_ty, _) => (*bmut, *in_ty.clone()),
                                V5Type::Slice {
                                    is_mut: sm,
                                    inner: in_ty,
                                } => (*sm, *in_ty.clone()),
                                _ => {
                                    return Err(ProjErr::err("TYPE", "slice() requires array or slice"));
                                }
                            }
                        }
                        _ => {
                            return Err(ProjErr::err("TYPE", "slice() base must be a variable"));
                        }
                    };
                    let _ = self.check_expr(&args[1], node)?;
                    let _ = self.check_expr(&args[2], node)?;
                    return Ok(V5Type::Slice {
                        is_mut,
                        inner: Box::new(inner),
                    });
                }
                let (mname, fname, fd) = self.lookup_fn(segs)?;
                let mut arg_tys = Vec::with_capacity(args.len());
                for a in args {
                    arg_tys.push(self.check_expr(a, node)?);
                }
                if mname == "linux" {
                    self.check_linux_call_constraints(&fname, args, &arg_tys, node)?;
                } else {
                    if fd.params.len() != args.len() {
                        return Err(ProjErr::err("TYPE", format!("arity mismatch calling '{}'", fname)));
                    }
                    for (idx, (p, at)) in fd.params.iter().zip(arg_tys.iter()).enumerate() {
                        let pt = resolve_v5_type(&p.ty)?;
                        if !v5_compat(at, &pt, Some(&args[idx])) {
                            return Err(ProjErr::err(
                                "TYPE",
                                format!("argument type mismatch for param '{}'", p.name),
                            ));
                        }
                        if matches!(pt, V5Type::Result { .. }) {
                            if let Expr::Var(vname) = &args[idx] {
                                if let Some((vbid, V5Type::Result { .. }, _)) =
                                    self.vars.get(vname)
                                {
                                    node.handles_result.push(*vbid);
                                }
                            }
                        }
                    }
                }
                let mut call_group: Vec<CallArgLoan> = Vec::new();
                for (a, at) in args.iter().zip(arg_tys.iter()) {
                    match a {
                        Expr::Var(vname) => {
                            if let V5Type::Slice { is_mut, .. } = at {
                                if let Some((bid, _, _)) = self.vars.get(vname) {
                                    call_group.push(CallArgLoan::Holder {
                                        holder: *bid,
                                        is_mut: *is_mut,
                                    });
                                }
                            }
                        }
                        Expr::Call(csegs, cargs)
                            if csegs.len() == 1 && csegs[0] == "slice" =>
                        {
                            if let Some(Expr::Var(bname)) = cargs.first() {
                                if let Some((bbid, bty, bmut)) = self.vars.get(bname) {
                                    match bty {
                                        V5Type::Array(_, _) => {
                                            call_group.push(CallArgLoan::Temp {
                                                root: *bbid,
                                                is_mut: *bmut,
                                            });
                                        }
                                        V5Type::Slice { is_mut, .. } => {
                                            call_group.push(CallArgLoan::Holder {
                                                holder: *bbid,
                                                is_mut: *is_mut,
                                            });
                                        }
                                        _ => {}
                                    }
                                }
                            }
                        }
                        Expr::Call(csegs, cargs)
                            if csegs.len() == 2
                                && csegs[0] == "linux"
                                && csegs[1] == "bytes" =>
                        {
                            if let Some(Expr::Var(hname)) = cargs.first() {
                                if let Some((hid, _, _)) = self.vars.get(hname) {
                                    call_group.push(CallArgLoan::Temp {
                                        root: *hid,
                                        is_mut: true,
                                    });
                                }
                            }
                        }
                        _ => {}
                    }
                }
                if call_group.len() >= 2 {
                    node.call_arg_groups.push(call_group);
                }
                match &fd.ret_ty {
                    Some(t) => resolve_v5_type(t),
                    None => Ok(V5Type::Scalar(ScalarType::Void)),
                }
            }
            _ => Err(ProjErr::err("TYPE", "unsupported expression in profile 0.5")),
        }
    }

    fn check_stmts(
        &mut self,
        stmts: &[Stmt],
        preds: Vec<usize>,
    ) -> Result<(Vec<usize>, bool), ProjErr> {
        let mut cur_preds = preds;
        let mut terminated = false;
        for s in stmts {
            if terminated {
                break;
            }
            match s {
                Stmt::Decl {
                    is_mut,
                    name,
                    ty,
                    init,
                } => {
                    let mut node = BorrowCfgNode::default();
                    let Some(init_expr) = init else {
                        return Err(ProjErr::err("INIT", "declaration requires initializer"));
                    };
                    if let Expr::Var(src) = init_expr {
                        if let Some((_, sty, _)) = self.vars.get(src) {
                            if sty.is_linear() {
                                return Err(ProjErr::err(
                                    "CONSUMED",
                                    "cannot copy linear resource handle",
                                ));
                            }
                        }
                    }
                    let rhs_ty = self.check_expr(init_expr, &mut node)?;
                    let bind_ty = if let Some(annot) = ty {
                        let at = resolve_v5_type(annot)?;
                        if !v5_compat(&rhs_ty, &at, Some(init_expr)) {
                            return Err(ProjErr::err(
                                "TYPE",
                                format!("initializer type mismatch for '{}'", name),
                            ));
                        }
                        at
                    } else {
                        rhs_ty
                    };
                    let bid = self.fresh_id();
                    node.defs.push(bid);
                    self.record_loan_init(bid, &bind_ty, init_expr, &mut node);
                    if matches!(bind_ty, V5Type::Result { .. }) {
                        if let Expr::Var(src) = init_expr {
                            if let Some((src_bid, V5Type::Result { .. }, _)) = self.vars.get(src) {
                                node.handles_result.push(*src_bid);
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
                Stmt::Assign { name, op, val } => {
                    let mut node = BorrowCfgNode::default();
                    let Some((bid, vty, is_mut)) = self.vars.get(name).cloned() else {
                        return Err(ProjErr::err("NAME", format!("unknown variable '{}'", name)));
                    };
                    if !is_mut {
                        return Err(ProjErr::err(
                            "WRITE",
                            format!("cannot assign to immutable variable '{}'", name),
                        ));
                    }
                    let rty = self.check_expr(val, &mut node)?;
                    if !matches!(op, AssignOp::Assign) {
                        let _ = rty;
                    } else if !v5_compat(&rty, &vty, Some(val)) {
                        return Err(ProjErr::err("TYPE", "assignment type mismatch"));
                    }
                    node.defs.push(bid);
                    self.record_loan_init(bid, &vty, val, &mut node);
                    if matches!(vty, V5Type::Result { .. }) {
                        if let Expr::Var(src) = val {
                            if let Some((src_bid, V5Type::Result { .. }, _)) = self.vars.get(src) {
                                if *src_bid != bid {
                                    node.handles_result.push(*src_bid);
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
                Stmt::AssignPlace { target, val, .. } => {
                    let mut node = BorrowCfgNode::default();
                    if let Expr::Index(base, idx_e) = target {
                        let bty = self.check_expr(base, &mut node)?;
                        let _ = self.check_expr(idx_e, &mut node)?;
                        let can_write = match (base.as_ref(), &bty) {
                            (Expr::Var(vn), V5Type::Array(_, _)) => {
                                self.vars.get(vn).map_or(false, |(_, _, m)| *m)
                            }
                            (_, V5Type::Slice { is_mut, .. }) => *is_mut,
                            _ => false,
                        };
                        if !can_write {
                            return Err(ProjErr::err("WRITE", "cannot write through immutable buffer"));
                        }
                    } else {
                        return Err(ProjErr::err("TYPE", "unsupported assignment target"));
                    }
                    let _ = self.check_expr(val, &mut node)?;
                    let idx = self.push_node(node);
                    for p in cur_preds {
                        self.nodes[p].succs.push(idx);
                    }
                    cur_preds = vec![idx];
                }
                Stmt::Unsafe(body) => {
                    let (out_p, term) = self.check_stmts(body, cur_preds)?;
                    cur_preds = out_p;
                    terminated = term;
                }
                Stmt::Call { callee, args } => {
                    let mut node = BorrowCfgNode::default();
                    let call_expr = Expr::Call(callee.clone(), args.clone());
                    let rty = self.check_expr(&call_expr, &mut node)?;
                    if matches!(rty, V5Type::Result { .. }) {
                        return Err(ProjErr::err(
                            "RESULT",
                            "Result value must be handled explicitly with match",
                        ));
                    }
                    let idx = self.push_node(node);
                    for p in cur_preds {
                        self.nodes[p].succs.push(idx);
                    }
                    cur_preds = vec![idx];
                }
                Stmt::Return(opt_e) => {
                    let mut node = BorrowCfgNode::default();
                    if let Some(e) = opt_e {
                        let rty = self.check_expr(e, &mut node)?;
                        if !v5_compat(&rty, &self.ret_ty, Some(e)) {
                            return Err(ProjErr::err("TYPE", "return type mismatch"));
                        }
                        match e {
                            Expr::Var(vname) => {
                                if let Some((rbid, vty, _)) = self.vars.get(vname) {
                                    if matches!(vty, V5Type::Result { .. }) {
                                        node.handles_result.push(*rbid);
                                    }
                                    if vty.is_linear() {
                                        node.consumes_owner.push(*rbid);
                                    }
                                    if matches!(vty, V5Type::Slice { .. }) {
                                        node.escapes.push(EscapeRef::Holder(*rbid));
                                    }
                                }
                            }
                            Expr::Call(segs, args) => {
                                if segs.len() == 1 && segs[0] == "slice" {
                                    if let Some(Expr::Var(bname)) = args.first() {
                                        if let Some((bbid, bty, _)) = self.vars.get(bname) {
                                            match bty {
                                                V5Type::Array(_, _) => {
                                                    node.escapes.push(EscapeRef::TempLocal(*bbid));
                                                }
                                                V5Type::Slice { .. } => {
                                                    node.escapes.push(EscapeRef::Holder(*bbid));
                                                }
                                                _ => {}
                                            }
                                        }
                                    }
                                } else if segs.len() == 2
                                    && segs[0] == "linux"
                                    && segs[1] == "bytes"
                                {
                                    if let Some(Expr::Var(hname)) = args.first() {
                                        if let Some((hid, _, _)) = self.vars.get(hname) {
                                            node.escapes.push(EscapeRef::TempLocal(*hid));
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    node.is_normal_exit = true;
                    let idx = self.push_node(node);
                    for p in cur_preds {
                        self.nodes[p].succs.push(idx);
                    }
                    cur_preds = Vec::new();
                    terminated = true;
                }
                Stmt::If {
                    branches,
                    else_body,
                } => {
                    let mut exits = Vec::new();
                    let mut all_term = true;
                    let mut next_else = cur_preds;
                    for (cond, body) in branches {
                        let mut cnode = BorrowCfgNode::default();
                        let cty = self.check_expr(cond, &mut cnode)?;
                        if cty != V5Type::Scalar(ScalarType::Bool) {
                            return Err(ProjErr::err("TYPE", "if condition must be bool"));
                        }
                        let cidx = self.push_node(cnode);
                        for p in next_else {
                            self.nodes[p].succs.push(cidx);
                        }
                        let saved = self.vars.clone();
                        let (bp, bt) = self.check_stmts(body, vec![cidx])?;
                        self.vars = saved;
                        if !bt {
                            all_term = false;
                            exits.extend(bp);
                        }
                        next_else = vec![cidx];
                    }
                    if let Some(eb) = else_body {
                        let saved = self.vars.clone();
                        let (ep, et) = self.check_stmts(eb, next_else)?;
                        self.vars = saved;
                        if !et {
                            all_term = false;
                            exits.extend(ep);
                        }
                    } else {
                        all_term = false;
                        exits.extend(next_else);
                    }
                    cur_preds = exits;
                    terminated = all_term;
                }
                Stmt::While { cond, body } => {
                    let mut cnode = BorrowCfgNode::default();
                    let cty = self.check_expr(cond, &mut cnode)?;
                    if cty != V5Type::Scalar(ScalarType::Bool) {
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
                    let (_, break_preds) = self.loop_stack.pop().unwrap_or((cidx, Vec::new()));
                    if !bt {
                        for p in bp {
                            self.nodes[p].succs.push(cidx);
                        }
                    }
                    let mut exits = vec![cidx];
                    exits.extend(break_preds);
                    cur_preds = exits;
                }
                Stmt::Match {
                    scrutinee,
                    ok_arm,
                    err_arm,
                } => {
                    let mut snode = BorrowCfgNode::default();
                    let sty = self.check_expr(scrutinee, &mut snode)?;
                    let V5Type::Result { ok: ok_ty, err: _ } = sty else {
                        return Err(ProjErr::err("RESULT", "match scrutinee must be Result<T, u64>"));
                    };
                    if ok_arm.is_none() || err_arm.is_none() {
                        return Err(ProjErr::err(
                            "RESULT",
                            "incomplete match: both ok(...) and err(...) arms required",
                        ));
                    }
                    if let Expr::Var(vname) = scrutinee {
                        if let Some((sbid, V5Type::Result { .. }, _)) = self.vars.get(vname) {
                            snode.handles_result.push(*sbid);
                        }
                    }
                    let sidx = self.push_node(snode);
                    for p in cur_preds {
                        self.nodes[p].succs.push(sidx);
                    }
                    let mut exits = Vec::new();
                    let mut all_term = true;

                    let (ok_bind, ok_body) = ok_arm.as_ref().unwrap();
                    let saved_ok = self.vars.clone();
                    let ok_id = self.fresh_id();
                    let mut onode = BorrowCfgNode::default();
                    onode.defs.push(ok_id);
                    if ok_ty.is_linear() {
                        onode.creates_owner = Some(ok_id);
                    }
                    if matches!(ok_ty.as_ref(), V5Type::Result { .. }) {
                        onode.creates_result.push(ok_id);
                    }
                    let oidx = self.push_node(onode);
                    self.nodes[sidx].succs.push(oidx);
                    self.vars.insert(ok_bind.clone(), (ok_id, *ok_ty.clone(), false));
                    let (op, ot) = self.check_stmts(ok_body, vec![oidx])?;
                    self.vars = saved_ok;
                    if !ot {
                        all_term = false;
                        exits.extend(op);
                    }

                    let (err_bind, err_body) = err_arm.as_ref().unwrap();
                    let saved_err = self.vars.clone();
                    let err_id = self.fresh_id();
                    let mut enode = BorrowCfgNode::default();
                    enode.defs.push(err_id);
                    let eidx = self.push_node(enode);
                    self.nodes[sidx].succs.push(eidx);
                    self.vars.insert(
                        err_bind.clone(),
                        (err_id, V5Type::Scalar(ScalarType::U64), false),
                    );
                    let (ep, et) = self.check_stmts(err_body, vec![eidx])?;
                    self.vars = saved_err;
                    if !et {
                        all_term = false;
                        exits.extend(ep);
                    }

                    cur_preds = exits;
                    terminated = all_term;
                }
                Stmt::Continue => {
                    if let Some(cont_target) = self.loop_stack.last().map(|(c, _)| *c) {
                        for p in &cur_preds {
                            self.nodes[*p].succs.push(cont_target);
                        }
                    }
                    cur_preds = Vec::new();
                    terminated = true;
                }
                Stmt::Break => {
                    if let Some((_, break_preds)) = self.loop_stack.last_mut() {
                        break_preds.extend(cur_preds.iter().copied());
                    }
                    cur_preds = Vec::new();
                    terminated = true;
                }
                _ => {
                    return Err(ProjErr::err("TYPE", "unsupported statement in profile 0.5"));
                }
            }
        }
        Ok((cur_preds, terminated))
    }
}

fn check_v5_fn(mods: &BTreeMap<String, V5Mod>, mod_id: &str, fd: &FnDecl) -> Result<(), ProjErr> {
    let m = &mods[mod_id];
    let ret_ty = match &fd.ret_ty {
        Some(t) => resolve_v5_type(t)?,
        None => V5Type::Scalar(ScalarType::Void),
    };
    let mut env = V5Env::new(mods, mod_id, m.is_sysroot, ret_ty);
    let mut param_ids = Vec::new();
    let mut entry_node = BorrowCfgNode::default();
    for p in &fd.params {
        let pt = resolve_v5_type(&p.ty)?;
        let id = env.fresh_id();
        if matches!(pt, V5Type::Result { .. }) {
            entry_node.creates_result.push(id);
        }
        env.vars.insert(p.name.clone(), (id, pt, false));
        param_ids.push(id);
    }
    let entry = env.push_node(entry_node);
    let (exits, terminated) = env.check_stmts(&fd.body, vec![entry])?;
    if !terminated {
        let mut exit_node = BorrowCfgNode::default();
        exit_node.is_normal_exit = true;
        let eidx = env.push_node(exit_node);
        for p in exits {
            env.nodes[p].succs.push(eidx);
        }
    }
    let cfg = BorrowCfg {
        entry: Some(entry),
        nodes: env.nodes,
        param_ids,
    };
    check_borrow_cfg(&cfg).map_err(|e| {
        let cat = if e.msg.starts_with("RESULT:") {
            "RESULT"
        } else if e.msg.starts_with("LIFETIME:") {
            "LIFETIME"
        } else if e.msg.starts_with("CONSUMED:") {
            "CONSUMED"
        } else if e.msg.starts_with("LEAK:") {
            "LEAK"
        } else {
            "BORROW"
        };
        ProjErr::err(cat, e.msg)
    })
}

// ---------------------------------------------------------------------------
// SIR Lowering (v0.5)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
enum V5Val {
    Scalar(SlotId, ScalarType),
    ArrayObj(usize, u64),          // stack obj_id, len
    Pair(SlotId, SlotId, V5Type),  // (ptr/a, len/b) rvalue for Slice or HeapOwner
    PairObj(usize, V5Type),        // dedicated 16-byte stack obj for Slice or HeapOwner binding
    Handle(SlotId, V5Type),        // single fd slot, or Result sret pointer rvalue
    ResultObj(usize, V5Type),      // dedicated 24-byte stack obj for Result binding
}

struct V5Lower<'a> {
    mods: &'a BTreeMap<String, V5Mod>,
    cur_mod: &'a str,
    sret_slot: Option<SlotId>,
    ret_ty: V5Type,
    next_slot: SlotId,
    slot_types: Vec<(SlotId, ScalarType)>,
    stack_objs: Vec<StackObjSpec>,
    blocks: Vec<SirBlock>,
    cur_bb: BlockId,
    cur_instrs: Vec<SirInstr>,
    vars: BTreeMap<String, (V5Val, V5Type)>,
    loop_stack: Vec<(BlockId, BlockId)>,
    orig: usize,
}

impl<'a> V5Lower<'a> {
    fn new(mods: &'a BTreeMap<String, V5Mod>, cur_mod: &'a str, ret_ty: V5Type) -> Self {
        Self {
            mods,
            cur_mod,
            sret_slot: None,
            ret_ty,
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

    fn const_u8(&mut self, v: u8) -> SlotId {
        let s = self.slot(ScalarType::U8);
        self.emit(SirInstr::ConstInt {
            dst: s,
            ty: ScalarType::U8,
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

    fn as_u64(&mut self, v: V5Val) -> Result<SlotId, ProjErr> {
        match v {
            V5Val::Scalar(s, ScalarType::U64) => Ok(s),
            V5Val::Scalar(s, _other) => {
                let dst = self.slot(ScalarType::U64);
                let ok = self.new_bb();
                let trap = self.trap_bb(TrapReason::ConvOverflow);
                self.finish_bb(SirTerm::CheckedCast {
                    dst,
                    src: s,
                    dst_ty: ScalarType::U64,
                    ok_next: ok,
                    trap_bb: trap,
                    orig: 0,
                });
                self.start_bb(ok);
                Ok(dst)
            }
            V5Val::Handle(s, _) => Ok(s),
            _ => Err(ProjErr::err("LOWER", "expected scalar/u64 value")),
        }
    }

    fn as_bool(&mut self, v: V5Val) -> Result<SlotId, ProjErr> {
        match v {
            V5Val::Scalar(s, ScalarType::Bool) => Ok(s),
            _ => Err(ProjErr::err("LOWER", "expected bool value")),
        }
    }

    fn lookup_fn_sym(&self, segs: &[String]) -> Result<(String, &'a FnDecl), ProjErr> {
        if segs.len() >= 2 {
            let mname = segs[..segs.len() - 1].join(".");
            let fname = segs.last().unwrap();
            let m = self
                .mods
                .get(&mname)
                .ok_or_else(|| ProjErr::err("MODULE", format!("unknown module '{}'", mname)))?;
            let fd = m
                .fns
                .get(fname)
                .ok_or_else(|| ProjErr::err("NAME", format!("unknown fn '{}.{}'", mname, fname)))?;
            Ok((mangle_fn(&m.canon_id, fname), fd))
        } else {
            let fname = &segs[0];
            let m = &self.mods[self.cur_mod];
            let fd = m
                .fns
                .get(fname)
                .ok_or_else(|| ProjErr::err("NAME", format!("unknown fn '{}'", fname)))?;
            Ok((mangle_fn(&m.canon_id, fname), fd))
        }
    }

    fn emit_store_pair(&mut self, obj_id: usize, ptr: SlotId, len: SlotId) {
        let addr = self.slot(ScalarType::U64);
        self.emit(SirInstr::AddrOfLocal {
            dst: addr,
            obj_id,
            orig: 0,
        });
        self.emit(SirInstr::StoreMem {
            addr,
            offset: 0,
            src: ptr,
            ty: ScalarType::U64,
            orig: 0,
        });
        self.emit(SirInstr::StoreMem {
            addr,
            offset: 8,
            src: len,
            ty: ScalarType::U64,
            orig: 0,
        });
    }

    fn emit_load_pair(&mut self, obj_id: usize, ty: V5Type) -> V5Val {
        let addr = self.slot(ScalarType::U64);
        self.emit(SirInstr::AddrOfLocal {
            dst: addr,
            obj_id,
            orig: 0,
        });
        let p = self.slot(ScalarType::U64);
        let l = self.slot(ScalarType::U64);
        self.emit(SirInstr::LoadMem {
            dst: p,
            addr,
            offset: 0,
            ty: ScalarType::U64,
            orig: 0,
        });
        self.emit(SirInstr::LoadMem {
            dst: l,
            addr,
            offset: 8,
            ty: ScalarType::U64,
            orig: 0,
        });
        V5Val::Pair(p, l, ty)
    }

    fn emit_copy_payload_words(&mut self, dst_addr: SlotId, src_addr: SlotId, ty: &V5Type) {
        match ty {
            V5Type::Scalar(ScalarType::Void) => {}
            V5Type::Slice { .. } | V5Type::HeapOwner => {
                let w0 = self.slot(ScalarType::U64);
                let w1 = self.slot(ScalarType::U64);
                self.emit(SirInstr::LoadMem {
                    dst: w0,
                    addr: src_addr,
                    offset: 8,
                    ty: ScalarType::U64,
                    orig: 0,
                });
                self.emit(SirInstr::LoadMem {
                    dst: w1,
                    addr: src_addr,
                    offset: 16,
                    ty: ScalarType::U64,
                    orig: 0,
                });
                self.emit(SirInstr::StoreMem {
                    addr: dst_addr,
                    offset: 8,
                    src: w0,
                    ty: ScalarType::U64,
                    orig: 0,
                });
                self.emit(SirInstr::StoreMem {
                    addr: dst_addr,
                    offset: 16,
                    src: w1,
                    ty: ScalarType::U64,
                    orig: 0,
                });
            }
            _ => {
                let w0 = self.slot(ScalarType::U64);
                self.emit(SirInstr::LoadMem {
                    dst: w0,
                    addr: src_addr,
                    offset: 8,
                    ty: ScalarType::U64,
                    orig: 0,
                });
                self.emit(SirInstr::StoreMem {
                    addr: dst_addr,
                    offset: 8,
                    src: w0,
                    ty: ScalarType::U64,
                    orig: 0,
                });
            }
        }
    }

    fn emit_copy_result(
        &mut self,
        dst_addr: SlotId,
        src_addr: SlotId,
        ok_ty: &V5Type,
        err_ty: &V5Type,
    ) {
        let tag = self.slot(ScalarType::U64);
        self.emit(SirInstr::LoadMem {
            dst: tag,
            addr: src_addr,
            offset: 0,
            ty: ScalarType::U64,
            orig: 0,
        });
        self.emit(SirInstr::StoreMem {
            addr: dst_addr,
            offset: 0,
            src: tag,
            ty: ScalarType::U64,
            orig: 0,
        });
        let zero = self.const_u64(0);
        let is_ok = self.slot(ScalarType::Bool);
        self.emit(SirInstr::PureBin {
            dst: is_ok,
            op: BinOp::Eq,
            lhs: tag,
            rhs: zero,
            op_ty: ScalarType::U64,
            orig: 0,
        });
        let ok_bb = self.new_bb();
        let err_bb = self.new_bb();
        let done_bb = self.new_bb();
        self.finish_bb(SirTerm::Branch {
            cond: is_ok,
            then_bb: ok_bb,
            else_bb: err_bb,
            orig: 0,
        });
        self.start_bb(ok_bb);
        self.emit_copy_payload_words(dst_addr, src_addr, ok_ty);
        self.finish_bb(SirTerm::Goto {
            target: done_bb,
            orig: 0,
        });
        self.start_bb(err_bb);
        self.emit_copy_payload_words(dst_addr, src_addr, err_ty);
        self.finish_bb(SirTerm::Goto {
            target: done_bb,
            orig: 0,
        });
        self.start_bb(done_bb);
    }

    fn materialize_binding(&mut self, val: V5Val, vty: &V5Type) -> Result<V5Val, ProjErr> {
        match val {
            V5Val::ArrayObj(obj, len) => Ok(V5Val::ArrayObj(obj, len)),
            V5Val::Pair(p, l, _) => {
                let obj = self.stack_obj(16, 8);
                self.emit_store_pair(obj, p, l);
                Ok(V5Val::PairObj(obj, vty.clone()))
            }
            V5Val::PairObj(src_obj, _) => {
                let V5Val::Pair(p, l, _) = self.emit_load_pair(src_obj, vty.clone()) else {
                    unreachable!()
                };
                let dst_obj = self.stack_obj(16, 8);
                self.emit_store_pair(dst_obj, p, l);
                Ok(V5Val::PairObj(dst_obj, vty.clone()))
            }
            V5Val::Handle(src_p, V5Type::Result { ok, err }) => {
                let obj = self.stack_obj(24, 8);
                let dst_p = self.slot(ScalarType::U64);
                self.emit(SirInstr::AddrOfLocal {
                    dst: dst_p,
                    obj_id: obj,
                    orig: 0,
                });
                self.emit_copy_result(dst_p, src_p, &ok, &err);
                Ok(V5Val::ResultObj(obj, vty.clone()))
            }
            V5Val::ResultObj(src_obj, V5Type::Result { ok, err }) => {
                let src_p = self.slot(ScalarType::U64);
                self.emit(SirInstr::AddrOfLocal {
                    dst: src_p,
                    obj_id: src_obj,
                    orig: 0,
                });
                let obj = self.stack_obj(24, 8);
                let dst_p = self.slot(ScalarType::U64);
                self.emit(SirInstr::AddrOfLocal {
                    dst: dst_p,
                    obj_id: obj,
                    orig: 0,
                });
                self.emit_copy_result(dst_p, src_p, &ok, &err);
                Ok(V5Val::ResultObj(obj, vty.clone()))
            }
            V5Val::ResultObj(_, _) => Err(ProjErr::err(
                "LOWER",
                "ResultObj must have Result type",
            )),
            V5Val::Handle(h, _) => {
                let dst = self.slot(ScalarType::U64);
                self.emit(SirInstr::Copy {
                    dst,
                    src: h,
                    orig: 0,
                });
                Ok(V5Val::Handle(dst, vty.clone()))
            }
            V5Val::Scalar(s, st) => {
                if st == ScalarType::Void {
                    Ok(V5Val::Scalar(s, st))
                } else {
                    let dst = self.slot(st);
                    self.emit(SirInstr::Copy {
                        dst,
                        src: s,
                        orig: 0,
                    });
                    Ok(V5Val::Scalar(dst, st))
                }
            }
        }
    }

    fn assign_binding(&mut self, target: &V5Val, rhs: V5Val) -> Result<(), ProjErr> {
        match (target, rhs) {
            (V5Val::PairObj(obj, _), V5Val::Pair(p, l, _)) => {
                self.emit_store_pair(*obj, p, l);
                Ok(())
            }
            (
                V5Val::ResultObj(obj, V5Type::Result { ok, err }),
                V5Val::Handle(src_p, V5Type::Result { .. }),
            ) => {
                let dst_p = self.slot(ScalarType::U64);
                self.emit(SirInstr::AddrOfLocal {
                    dst: dst_p,
                    obj_id: *obj,
                    orig: 0,
                });
                self.emit_copy_result(dst_p, src_p, ok, err);
                Ok(())
            }
            (V5Val::Scalar(dst, ScalarType::U64), rhs) => {
                let src = self.as_u64(rhs)?;
                self.emit(SirInstr::Copy {
                    dst: *dst,
                    src,
                    orig: 0,
                });
                Ok(())
            }
            (V5Val::Scalar(dst, ScalarType::Bool), rhs) => {
                let src = self.as_bool(rhs)?;
                self.emit(SirInstr::Copy {
                    dst: *dst,
                    src,
                    orig: 0,
                });
                Ok(())
            }
            (V5Val::Scalar(dst, ScalarType::U8), rhs) => {
                let src = match rhs {
                    V5Val::Scalar(s, ScalarType::U8) => s,
                    V5Val::Scalar(s, _) => {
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
                    }
                    _ => {
                        return Err(ProjErr::err(
                            "LOWER",
                            "assignment representation mismatch for u8",
                        ));
                    }
                };
                self.emit(SirInstr::Copy {
                    dst: *dst,
                    src,
                    orig: 0,
                });
                Ok(())
            }
            (V5Val::Handle(dst, _), V5Val::Handle(src, _)) => {
                self.emit(SirInstr::Copy {
                    dst: *dst,
                    src,
                    orig: 0,
                });
                Ok(())
            }
            _ => Err(ProjErr::err("LOWER", "assignment representation mismatch")),
        }
    }

    fn emit_store_sret_val(&mut self, sret: SlotId, is_ok: bool, val: V5Val) -> Result<(), ProjErr> {
        let tag = self.const_u64(if is_ok { 0 } else { 1 });
        self.emit(SirInstr::StoreMem {
            addr: sret,
            offset: 0,
            src: tag,
            ty: ScalarType::U64,
            orig: 0,
        });
        match val {
            V5Val::Pair(p, l, _) => {
                self.emit(SirInstr::StoreMem {
                    addr: sret,
                    offset: 8,
                    src: p,
                    ty: ScalarType::U64,
                    orig: 0,
                });
                self.emit(SirInstr::StoreMem {
                    addr: sret,
                    offset: 16,
                    src: l,
                    ty: ScalarType::U64,
                    orig: 0,
                });
            }
            other => {
                let w0 = self.as_u64(other)?;
                self.emit(SirInstr::StoreMem {
                    addr: sret,
                    offset: 8,
                    src: w0,
                    ty: ScalarType::U64,
                    orig: 0,
                });
            }
        }
        Ok(())
    }

    fn lower_machine(&mut self, name: &str, args: &[Expr]) -> Result<V5Val, ProjErr> {
        match name {
            "syscall" => {
                let num = {
                    let v = self.lower_expr(&args[0])?;
                    self.as_u64(v)?
                };
                let mut a_slots = [0usize; 6];
                for i in 0..6 {
                    let v = self.lower_expr(&args[i + 1])?;
                    a_slots[i] = self.as_u64(v)?;
                }
                let dst = self.slot(ScalarType::U64);
                self.emit(SirInstr::Syscall {
                    dst,
                    num,
                    args: a_slots,
                    orig: 0,
                });
                Ok(V5Val::Scalar(dst, ScalarType::U64))
            }
            "argc" => {
                let addr = self.slot(ScalarType::U64);
                self.emit(SirInstr::AddrOfGlobal {
                    dst: addr,
                    sym: String::from("__laras_rt_argc"),
                    orig: 0,
                });
                let dst = self.slot(ScalarType::U64);
                self.emit(SirInstr::LoadMem {
                    dst,
                    addr,
                    offset: 0,
                    ty: ScalarType::U64,
                    orig: 0,
                });
                Ok(V5Val::Scalar(dst, ScalarType::U64))
            }
            "argv_ptr" => {
                let idx_v = self.lower_expr(&args[0])?;
                let idx = self.as_u64(idx_v)?;
                let gaddr = self.slot(ScalarType::U64);
                self.emit(SirInstr::AddrOfGlobal {
                    dst: gaddr,
                    sym: String::from("__laras_rt_argv"),
                    orig: 0,
                });
                let argv = self.slot(ScalarType::U64);
                self.emit(SirInstr::LoadMem {
                    dst: argv,
                    addr: gaddr,
                    offset: 0,
                    ty: ScalarType::U64,
                    orig: 0,
                });
                let eight = self.const_u64(8);
                let off = self.slot(ScalarType::U64);
                self.emit(SirInstr::WrapBin {
                    dst: off,
                    op_name: String::from("mul"),
                    lhs: idx,
                    rhs: eight,
                    ty: ScalarType::U64,
                    orig: 0,
                });
                let slot_addr = self.slot(ScalarType::U64);
                self.emit(SirInstr::WrapBin {
                    dst: slot_addr,
                    op_name: String::from("add"),
                    lhs: argv,
                    rhs: off,
                    ty: ScalarType::U64,
                    orig: 0,
                });
                let ptr = self.slot(ScalarType::U64);
                self.emit(SirInstr::LoadMem {
                    dst: ptr,
                    addr: slot_addr,
                    offset: 0,
                    ty: ScalarType::U64,
                    orig: 0,
                });
                Ok(V5Val::Scalar(ptr, ScalarType::U64))
            }
            "load_u8" => {
                let addr_v = self.lower_expr(&args[0])?;
                let addr = self.as_u64(addr_v)?;
                let dst = self.slot(ScalarType::U8);
                self.emit(SirInstr::LoadMem {
                    dst,
                    addr,
                    offset: 0,
                    ty: ScalarType::U8,
                    orig: 0,
                });
                Ok(V5Val::Scalar(dst, ScalarType::U8))
            }
            "wrap_sub" => {
                let a = {
                    let v = self.lower_expr(&args[0])?;
                    self.as_u64(v)?
                };
                let b = {
                    let v = self.lower_expr(&args[1])?;
                    self.as_u64(v)?
                };
                let dst = self.slot(ScalarType::U64);
                self.emit(SirInstr::WrapBin {
                    dst,
                    op_name: String::from("sub"),
                    lhs: a,
                    rhs: b,
                    ty: ScalarType::U64,
                    orig: 0,
                });
                Ok(V5Val::Scalar(dst, ScalarType::U64))
            }
            "addr_of" => {
                if let Expr::Var(vname) = &args[0] {
                    if let Some((V5Val::ArrayObj(obj_id, _), _)) = self.vars.get(vname).cloned() {
                        let dst = self.slot(ScalarType::U64);
                        self.emit(SirInstr::AddrOfLocal {
                            dst,
                            obj_id,
                            orig: 0,
                        });
                        return Ok(V5Val::Scalar(dst, ScalarType::U64));
                    }
                }
                Err(ProjErr::err("LOWER", "machine.addr_of expects local array"))
            }
            "slice_ptr" | "heap_ptr" => {
                let v = self.lower_expr(&args[0])?;
                match v {
                    V5Val::Pair(p, _, _) => Ok(V5Val::Scalar(p, ScalarType::U64)),
                    _ => Err(ProjErr::err("LOWER", "expected slice/heap pair")),
                }
            }
            "slice_len" | "heap_len" => {
                let v = self.lower_expr(&args[0])?;
                match v {
                    V5Val::Pair(_, l, _) => Ok(V5Val::Scalar(l, ScalarType::U64)),
                    _ => Err(ProjErr::err("LOWER", "expected slice/heap pair")),
                }
            }
            "make_slice" => {
                let p = {
                    let v = self.lower_expr(&args[0])?;
                    self.as_u64(v)?
                };
                let l = {
                    let v = self.lower_expr(&args[1])?;
                    self.as_u64(v)?
                };
                Ok(V5Val::Pair(
                    p,
                    l,
                    V5Type::Slice {
                        is_mut: false,
                        inner: Box::new(V5Type::Scalar(ScalarType::U8)),
                    },
                ))
            }
            "make_mut_slice" => {
                let p = {
                    let v = self.lower_expr(&args[0])?;
                    self.as_u64(v)?
                };
                let l = {
                    let v = self.lower_expr(&args[1])?;
                    self.as_u64(v)?
                };
                Ok(V5Val::Pair(
                    p,
                    l,
                    V5Type::Slice {
                        is_mut: true,
                        inner: Box::new(V5Type::Scalar(ScalarType::U8)),
                    },
                ))
            }
            "make_heap" => {
                let p = {
                    let v = self.lower_expr(&args[0])?;
                    self.as_u64(v)?
                };
                let l = {
                    let v = self.lower_expr(&args[1])?;
                    self.as_u64(v)?
                };
                Ok(V5Val::Pair(p, l, V5Type::HeapOwner))
            }
            "read_handle" => {
                let fd = {
                    let v = self.lower_expr(&args[0])?;
                    self.as_u64(v)?
                };
                Ok(V5Val::Handle(fd, V5Type::ReadHandle))
            }
            "write_handle" => {
                let fd = {
                    let v = self.lower_expr(&args[0])?;
                    self.as_u64(v)?
                };
                Ok(V5Val::Handle(fd, V5Type::WriteHandle))
            }
            "wrap_fd_read" => {
                let fd = {
                    let v = self.lower_expr(&args[0])?;
                    self.as_u64(v)?
                };
                Ok(V5Val::Handle(fd, V5Type::OwnedReadFile))
            }
            "wrap_fd_write" => {
                let fd = {
                    let v = self.lower_expr(&args[0])?;
                    self.as_u64(v)?
                };
                Ok(V5Val::Handle(fd, V5Type::OwnedWriteFile))
            }
            "unwrap_read_fd" | "unwrap_write_fd" | "unwrap_fd" => {
                let v = self.lower_expr(&args[0])?;
                match v {
                    V5Val::Handle(fd, _) => Ok(V5Val::Scalar(fd, ScalarType::U64)),
                    _ => Err(ProjErr::err("LOWER", "expected handle")),
                }
            }
            "ok" | "err" => self.lower_expr(&args[0]),
            other => Err(ProjErr::err("LOWER", format!("unknown machine primitive '{}'", other))),
        }
    }

    fn lower_expr(&mut self, e: &Expr) -> Result<V5Val, ProjErr> {
        match e {
            Expr::IntLit(n) => {
                let s = self.const_u64(*n as u64);
                Ok(V5Val::Scalar(s, ScalarType::U64))
            }
            Expr::BoolLit(b) => {
                let s = self.const_bool(*b);
                Ok(V5Val::Scalar(s, ScalarType::Bool))
            }
            Expr::Var(name) => {
                if let Some((v, _)) = self.vars.get(name).cloned() {
                    return match v {
                        V5Val::PairObj(obj, ty) => Ok(self.emit_load_pair(obj, ty)),
                        V5Val::ResultObj(obj, ty) => {
                            let p = self.slot(ScalarType::U64);
                            self.emit(SirInstr::AddrOfLocal {
                                dst: p,
                                obj_id: obj,
                                orig: 0,
                            });
                            Ok(V5Val::Handle(p, ty))
                        }
                        other => Ok(other),
                    };
                }
                if let Some((_, cv)) = self.mods[self.cur_mod].consts.get(name) {
                    let s = self.const_u64(*cv);
                    return Ok(V5Val::Scalar(s, ScalarType::U64));
                }
                Err(ProjErr::err("LOWER", format!("unknown var '{}'", name)))
            }
            Expr::ArrayLit(elems) => {
                let obj = self.stack_obj(elems.len() as u32, 1);
                let base = self.slot(ScalarType::U64);
                self.emit(SirInstr::AddrOfLocal {
                    dst: base,
                    obj_id: obj,
                    orig: 0,
                });
                for (i, el) in elems.iter().enumerate() {
                    let ev = self.lower_expr(el)?;
                    let b = match ev {
                        V5Val::Scalar(s, ScalarType::U8) => s,
                        V5Val::Scalar(s, _) => {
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
                        }
                        _ => return Err(ProjErr::err("LOWER", "expected u8 array element")),
                    };
                    self.emit(SirInstr::StoreMem {
                        addr: base,
                        offset: i as u32,
                        src: b,
                        ty: ScalarType::U8,
                        orig: 0,
                    });
                }
                Ok(V5Val::ArrayObj(obj, elems.len() as u64))
            }
            Expr::Index(base_e, idx_e) => {
                let bv = self.lower_expr(base_e)?;
                let idx_v = self.lower_expr(idx_e)?;
                let idx = self.as_u64(idx_v)?;
                let (ptr, avail_len) = match bv {
                    V5Val::ArrayObj(obj_id, len) => {
                        let p = self.slot(ScalarType::U64);
                        self.emit(SirInstr::AddrOfLocal {
                            dst: p,
                            obj_id,
                            orig: 0,
                        });
                        let l = self.const_u64(len);
                        (p, l)
                    }
                    V5Val::Pair(p, l, _) => (p, l),
                    _ => return Err(ProjErr::err("LOWER", "cannot index value")),
                };
                let ok = self.new_bb();
                let trap = self.trap_bb(TrapReason::Bounds);
                self.finish_bb(SirTerm::CheckedBounds {
                    idx,
                    len: avail_len,
                    ok_next: ok,
                    trap_bb: trap,
                    orig: 0,
                });
                self.start_bb(ok);
                let addr = self.slot(ScalarType::U64);
                self.emit(SirInstr::WrapBin {
                    dst: addr,
                    op_name: String::from("add"),
                    lhs: ptr,
                    rhs: idx,
                    ty: ScalarType::U64,
                    orig: 0,
                });
                let out = self.slot(ScalarType::U8);
                self.emit(SirInstr::LoadMem {
                    dst: out,
                    addr,
                    offset: 0,
                    ty: ScalarType::U8,
                    orig: 0,
                });
                Ok(V5Val::Scalar(out, ScalarType::U8))
            }
            Expr::Cast(inner, dst_ty) => {
                let v = self.lower_expr(inner)?;
                let src = match v {
                    V5Val::Scalar(s, _) => s,
                    _ => return Err(ProjErr::err("LOWER", "cast requires scalar")),
                };
                let dst = self.slot(*dst_ty);
                let ok = self.new_bb();
                let trap = self.trap_bb(TrapReason::ConvOverflow);
                self.finish_bb(SirTerm::CheckedCast {
                    dst,
                    src,
                    dst_ty: *dst_ty,
                    ok_next: ok,
                    trap_bb: trap,
                    orig: 0,
                });
                self.start_bb(ok);
                Ok(V5Val::Scalar(dst, *dst_ty))
            }
            Expr::UnOp(UnOp::LogNot, inner) => {
                let v = self.lower_expr(inner)?;
                let s = self.as_bool(v)?;
                let dst = self.slot(ScalarType::Bool);
                self.emit(SirInstr::LogNot {
                    dst,
                    src: s,
                    orig: 0,
                });
                Ok(V5Val::Scalar(dst, ScalarType::Bool))
            }
            Expr::BinOp(op, l_e, r_e) => {
                if *op == BinOp::And {
                    let lv = self.lower_expr(l_e)?;
                    let l = self.as_bool(lv)?;
                    let rhs_bb = self.new_bb();
                    let false_bb = self.new_bb();
                    let join_bb = self.new_bb();
                    let res = self.slot(ScalarType::Bool);
                    self.finish_bb(SirTerm::Branch {
                        cond: l,
                        then_bb: rhs_bb,
                        else_bb: false_bb,
                        orig: 0,
                    });
                    self.start_bb(rhs_bb);
                    let rv = self.lower_expr(r_e)?;
                    let r = self.as_bool(rv)?;
                    self.emit(SirInstr::Copy {
                        dst: res,
                        src: r,
                        orig: 0,
                    });
                    self.finish_bb(SirTerm::Goto {
                        target: join_bb,
                        orig: 0,
                    });
                    self.start_bb(false_bb);
                    let f = self.const_bool(false);
                    self.emit(SirInstr::Copy {
                        dst: res,
                        src: f,
                        orig: 0,
                    });
                    self.finish_bb(SirTerm::Goto {
                        target: join_bb,
                        orig: 0,
                    });
                    self.start_bb(join_bb);
                    return Ok(V5Val::Scalar(res, ScalarType::Bool));
                }
                if *op == BinOp::Or {
                    let lv = self.lower_expr(l_e)?;
                    let l = self.as_bool(lv)?;
                    let true_bb = self.new_bb();
                    let rhs_bb = self.new_bb();
                    let join_bb = self.new_bb();
                    let res = self.slot(ScalarType::Bool);
                    self.finish_bb(SirTerm::Branch {
                        cond: l,
                        then_bb: true_bb,
                        else_bb: rhs_bb,
                        orig: 0,
                    });
                    self.start_bb(true_bb);
                    let t = self.const_bool(true);
                    self.emit(SirInstr::Copy {
                        dst: res,
                        src: t,
                        orig: 0,
                    });
                    self.finish_bb(SirTerm::Goto {
                        target: join_bb,
                        orig: 0,
                    });
                    self.start_bb(rhs_bb);
                    let rv = self.lower_expr(r_e)?;
                    let r = self.as_bool(rv)?;
                    self.emit(SirInstr::Copy {
                        dst: res,
                        src: r,
                        orig: 0,
                    });
                    self.finish_bb(SirTerm::Goto {
                        target: join_bb,
                        orig: 0,
                    });
                    self.start_bb(join_bb);
                    return Ok(V5Val::Scalar(res, ScalarType::Bool));
                }
                let lv = self.lower_expr(l_e)?;
                let rv = self.lower_expr(r_e)?;
                let l = self.as_u64(lv)?;
                let r = self.as_u64(rv)?;
                if matches!(
                    op,
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge
                ) {
                    let dst = self.slot(ScalarType::Bool);
                    self.emit(SirInstr::PureBin {
                        dst,
                        op: *op,
                        lhs: l,
                        rhs: r,
                        op_ty: ScalarType::U64,
                        orig: 0,
                    });
                    Ok(V5Val::Scalar(dst, ScalarType::Bool))
                } else {
                    let dst = self.slot(ScalarType::U64);
                    let ok = self.new_bb();
                    let trap = self.trap_bb(TrapReason::Overflow);
                    self.finish_bb(SirTerm::CheckedBin {
                        dst,
                        op: *op,
                        lhs: l,
                        rhs: r,
                        op_ty: ScalarType::U64,
                        ok_next: ok,
                        trap_bb: trap,
                        orig: 0,
                    });
                    self.start_bb(ok);
                    Ok(V5Val::Scalar(dst, ScalarType::U64))
                }
            }
            Expr::Call(segs, args) => {
                if segs.len() == 2 && segs[0] == "machine" {
                    return self.lower_machine(&segs[1], args);
                }
                if segs.len() == 1 && segs[0] == "slice" {
                    let bv = self.lower_expr(&args[0])?;
                    let start_v = self.lower_expr(&args[1])?;
                    let count_v = self.lower_expr(&args[2])?;
                    let start = self.as_u64(start_v)?;
                    let count = self.as_u64(count_v)?;
                    let (base_ptr, avail_len) = match bv {
                        V5Val::ArrayObj(obj_id, len) => {
                            let p = self.slot(ScalarType::U64);
                            self.emit(SirInstr::AddrOfLocal {
                                dst: p,
                                obj_id,
                                orig: 0,
                            });
                            let l = self.const_u64(len);
                            (p, l)
                        }
                        V5Val::Pair(p, l, _) => (p, l),
                        _ => return Err(ProjErr::err("LOWER", "slice() base invalid")),
                    };
                    let ok = self.new_bb();
                    let trap = self.trap_bb(TrapReason::Bounds);
                    self.finish_bb(SirTerm::CheckedSlice {
                        avail_len,
                        start,
                        count,
                        ok_next: ok,
                        trap_bb: trap,
                        orig: 0,
                    });
                    self.start_bb(ok);
                    let ptr = self.slot(ScalarType::U64);
                    self.emit(SirInstr::WrapBin {
                        dst: ptr,
                        op_name: String::from("add"),
                        lhs: base_ptr,
                        rhs: start,
                        ty: ScalarType::U64,
                        orig: 0,
                    });
                    return Ok(V5Val::Pair(
                        ptr,
                        count,
                        V5Type::Slice {
                            is_mut: false,
                            inner: Box::new(V5Type::Scalar(ScalarType::U8)),
                        },
                    ));
                }
                let (sym, fd) = self.lookup_fn_sym(segs)?;
                let ret_ty = match &fd.ret_ty {
                    Some(t) => resolve_v5_type(t)?,
                    None => V5Type::Scalar(ScalarType::Void),
                };
                let mut call_args = Vec::new();
                let sret_obj = if ret_ty.is_sret() {
                    let obj = self.stack_obj(24, 8);
                    let p = self.slot(ScalarType::U64);
                    self.emit(SirInstr::AddrOfLocal {
                        dst: p,
                        obj_id: obj,
                        orig: 0,
                    });
                    call_args.push(p);
                    Some((obj, p))
                } else {
                    None
                };
                for a in args {
                    let av = self.lower_expr(a)?;
                    match av {
                        V5Val::Pair(p, l, _) => {
                            call_args.push(p);
                            call_args.push(l);
                        }
                        other => {
                            let s = self.as_u64(other)?;
                            call_args.push(s);
                        }
                    }
                }
                if let Some((_obj, sret_p)) = sret_obj {
                    self.emit(SirInstr::Call {
                        dst: None,
                        callee: sym,
                        args: call_args,
                        orig: 0,
                    });
                    match ret_ty {
                        V5Type::Slice { .. } | V5Type::HeapOwner => {
                            let p = self.slot(ScalarType::U64);
                            let l = self.slot(ScalarType::U64);
                            self.emit(SirInstr::LoadMem {
                                dst: p,
                                addr: sret_p,
                                offset: 0,
                                ty: ScalarType::U64,
                                orig: 0,
                            });
                            self.emit(SirInstr::LoadMem {
                                dst: l,
                                addr: sret_p,
                                offset: 8,
                                ty: ScalarType::U64,
                                orig: 0,
                            });
                            Ok(V5Val::Pair(p, l, ret_ty))
                        }
                        V5Type::Result { .. } => Ok(V5Val::Handle(sret_p, ret_ty)),
                        _ => unreachable!(),
                    }
                } else if ret_ty == V5Type::Scalar(ScalarType::Void) {
                    self.emit(SirInstr::Call {
                        dst: None,
                        callee: sym,
                        args: call_args,
                        orig: 0,
                    });
                    let z = self.const_u64(0);
                    Ok(V5Val::Scalar(z, ScalarType::Void))
                } else {
                    let dst = self.slot(ScalarType::U64);
                    self.emit(SirInstr::Call {
                        dst: Some(dst),
                        callee: sym,
                        args: call_args,
                        orig: 0,
                    });
                    match ret_ty {
                        V5Type::ReadHandle
                        | V5Type::WriteHandle
                        | V5Type::OwnedReadFile
                        | V5Type::OwnedWriteFile
                        | V5Type::OwnedFile => Ok(V5Val::Handle(dst, ret_ty)),
                        _ => Ok(V5Val::Scalar(dst, ScalarType::U64)),
                    }
                }
            }
            _ => Err(ProjErr::err("LOWER", "unsupported expression in v0.5 lowering")),
        }
    }

    fn lower_stmts(&mut self, stmts: &[Stmt]) -> Result<bool, ProjErr> {
        for s in stmts {
            match s {
                Stmt::Decl { name, ty, init, .. } => {
                    let Some(init_e) = init else {
                        return Err(ProjErr::err("LOWER", "missing decl init"));
                    };
                    let v = self.lower_expr(init_e)?;
                    let vty = match ty {
                        Some(t) => resolve_v5_type(t)?,
                        None => match &v {
                            V5Val::ArrayObj(_, n) => {
                                V5Type::Array(Box::new(V5Type::Scalar(ScalarType::U8)), *n as usize)
                            }
                            V5Val::Pair(_, _, t) | V5Val::PairObj(_, t) => t.clone(),
                            V5Val::Handle(_, t) | V5Val::ResultObj(_, t) => t.clone(),
                            V5Val::Scalar(_, s) => V5Type::Scalar(*s),
                        },
                    };
                    let stored = self.materialize_binding(v, &vty)?;
                    self.vars.insert(name.clone(), (stored, vty));
                }
                Stmt::Assign { name, op, val } => {
                    let v = match op {
                        AssignOp::Assign => self.lower_expr(val)?,
                        other => {
                            let bop = match other {
                                AssignOp::AddAssign => BinOp::Add,
                                AssignOp::SubAssign => BinOp::Sub,
                                AssignOp::MulAssign => BinOp::Mul,
                                AssignOp::DivAssign => BinOp::Div,
                                AssignOp::RemAssign => BinOp::Rem,
                                AssignOp::BitAndAssign => BinOp::BitAnd,
                                AssignOp::BitOrAssign => BinOp::BitOr,
                                AssignOp::BitXorAssign => BinOp::BitXor,
                                AssignOp::ShlAssign => BinOp::Shl,
                                AssignOp::ShrAssign => BinOp::Shr,
                                AssignOp::Assign => unreachable!(),
                            };
                            let compound = Expr::BinOp(
                                bop,
                                Box::new(Expr::Var(name.clone())),
                                Box::new(val.clone()),
                            );
                            self.lower_expr(&compound)?
                        }
                    };
                    let (slot_val, _vty) = self
                        .vars
                        .get(name)
                        .cloned()
                        .ok_or_else(|| ProjErr::err("LOWER", format!("unknown variable '{}'", name)))?;
                    self.assign_binding(&slot_val, v)?;
                }
                Stmt::AssignPlace { target, val, .. } => {
                    if let Expr::Index(base_e, idx_e) = target {
                        let bv = self.lower_expr(base_e)?;
                        let idx_v = self.lower_expr(idx_e)?;
                        let idx = self.as_u64(idx_v)?;
                        let vv = self.lower_expr(val)?;
                        let byte_s = match vv {
                            V5Val::Scalar(s, ScalarType::U8) => s,
                            V5Val::Scalar(s, _) => {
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
                            }
                            _ => return Err(ProjErr::err("LOWER", "expected u8 store value")),
                        };
                        let (ptr, avail_len) = match bv {
                            V5Val::ArrayObj(obj_id, len) => {
                                let p = self.slot(ScalarType::U64);
                                self.emit(SirInstr::AddrOfLocal {
                                    dst: p,
                                    obj_id,
                                    orig: 0,
                                });
                                let l = self.const_u64(len);
                                (p, l)
                            }
                            V5Val::Pair(p, l, _) => (p, l),
                            _ => return Err(ProjErr::err("LOWER", "bad store target")),
                        };
                        let ok = self.new_bb();
                        let trap = self.trap_bb(TrapReason::Bounds);
                        self.finish_bb(SirTerm::CheckedBounds {
                            idx,
                            len: avail_len,
                            ok_next: ok,
                            trap_bb: trap,
                            orig: 0,
                        });
                        self.start_bb(ok);
                        let addr = self.slot(ScalarType::U64);
                        self.emit(SirInstr::WrapBin {
                            dst: addr,
                            op_name: String::from("add"),
                            lhs: ptr,
                            rhs: idx,
                            ty: ScalarType::U64,
                            orig: 0,
                        });
                        self.emit(SirInstr::StoreMem {
                            addr,
                            offset: 0,
                            src: byte_s,
                            ty: ScalarType::U8,
                            orig: 0,
                        });
                    }
                }
                Stmt::Unsafe(b) => {
                    if self.lower_stmts(b)? {
                        return Ok(true);
                    }
                }
                Stmt::Call { callee, args } => {
                    let e = Expr::Call(callee.clone(), args.clone());
                    let _ = self.lower_expr(&e)?;
                }
                Stmt::Return(opt_e) => {
                    if let Some(e) = opt_e {
                        if let Some(sret) = self.sret_slot {
                            match e {
                                Expr::Call(segs, args)
                                    if segs.len() == 2 && segs[0] == "machine" && segs[1] == "ok" =>
                                {
                                    let v = self.lower_expr(&args[0])?;
                                    self.emit_store_sret_val(sret, true, v)?;
                                }
                                Expr::Call(segs, args)
                                    if segs.len() == 2 && segs[0] == "machine" && segs[1] == "err" =>
                                {
                                    let v = self.lower_expr(&args[0])?;
                                    self.emit_store_sret_val(sret, false, v)?;
                                }
                                _ => {
                                    let v = self.lower_expr(e)?;
                                    match v {
                                        V5Val::Pair(p, l, _) => {
                                            self.emit(SirInstr::StoreMem {
                                                addr: sret,
                                                offset: 0,
                                                src: p,
                                                ty: ScalarType::U64,
                                                orig: 0,
                                            });
                                            self.emit(SirInstr::StoreMem {
                                                addr: sret,
                                                offset: 8,
                                                src: l,
                                                ty: ScalarType::U64,
                                                orig: 0,
                                            });
                                        }
                                        V5Val::Handle(src_p, V5Type::Result { ok, err }) => {
                                            self.emit_copy_result(sret, src_p, &ok, &err);
                                        }
                                        other => {
                                            return Err(ProjErr::err(
                                                "LOWER",
                                                format!("unsupported sret return value {:?}", other),
                                            ));
                                        }
                                    }
                                }
                            }
                            self.finish_bb(SirTerm::Ret { val: None, orig: 0 });
                        } else {
                            let v = self.lower_expr(e)?;
                            let s = self.as_u64(v)?;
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
                Stmt::If {
                    branches,
                    else_body,
                } => {
                    let join_bb = self.new_bb();
                    let mut all_term = true;
                    for (cond, body) in branches {
                        let cv = self.lower_expr(cond)?;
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
                    if let Some(eb) = else_body {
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
                Stmt::While { cond, body } => {
                    let hdr_bb = self.new_bb();
                    let body_bb = self.new_bb();
                    let exit_bb = self.new_bb();
                    self.finish_bb(SirTerm::Goto {
                        target: hdr_bb,
                        orig: 0,
                    });
                    self.start_bb(hdr_bb);
                    let cv = self.lower_expr(cond)?;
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
                Stmt::Continue => {
                    if let Some(&(hdr, _)) = self.loop_stack.last() {
                        self.finish_bb(SirTerm::Goto {
                            target: hdr,
                            orig: 0,
                        });
                        return Ok(true);
                    }
                }
                Stmt::Break => {
                    if let Some(&(_, exit)) = self.loop_stack.last() {
                        self.finish_bb(SirTerm::Goto {
                            target: exit,
                            orig: 0,
                        });
                        return Ok(true);
                    }
                }
                Stmt::Match {
                    scrutinee,
                    ok_arm,
                    err_arm,
                } => {
                    let sv = self.lower_expr(scrutinee)?;
                    let (sret_p, ok_ty) = match sv {
                        V5Val::Handle(p, V5Type::Result { ok, .. }) => (p, *ok),
                        _ => return Err(ProjErr::err("LOWER", "match scrutinee must be Result")),
                    };
                    let tag = self.slot(ScalarType::U64);
                    self.emit(SirInstr::LoadMem {
                        dst: tag,
                        addr: sret_p,
                        offset: 0,
                        ty: ScalarType::U64,
                        orig: 0,
                    });
                    let zero = self.const_u64(0);
                    let is_ok = self.slot(ScalarType::Bool);
                    self.emit(SirInstr::PureBin {
                        dst: is_ok,
                        op: BinOp::Eq,
                        lhs: tag,
                        rhs: zero,
                        op_ty: ScalarType::U64,
                        orig: 0,
                    });
                    let ok_bb = self.new_bb();
                    let err_bb = self.new_bb();
                    let join_bb = self.new_bb();
                    self.finish_bb(SirTerm::Branch {
                        cond: is_ok,
                        then_bb: ok_bb,
                        else_bb: err_bb,
                        orig: 0,
                    });
                    let mut all_term = true;

                    self.start_bb(ok_bb);
                    let (ok_bind, ok_body) = ok_arm.as_ref().unwrap();
                    let ok_val = match &ok_ty {
                        V5Type::Slice { .. } | V5Type::HeapOwner => {
                            let p = self.slot(ScalarType::U64);
                            let l = self.slot(ScalarType::U64);
                            self.emit(SirInstr::LoadMem {
                                dst: p,
                                addr: sret_p,
                                offset: 8,
                                ty: ScalarType::U64,
                                orig: 0,
                            });
                            self.emit(SirInstr::LoadMem {
                                dst: l,
                                addr: sret_p,
                                offset: 16,
                                ty: ScalarType::U64,
                                orig: 0,
                            });
                            V5Val::Pair(p, l, ok_ty.clone())
                        }
                        V5Type::ReadHandle
                        | V5Type::WriteHandle
                        | V5Type::OwnedReadFile
                        | V5Type::OwnedWriteFile
                        | V5Type::OwnedFile => {
                            let fd = self.slot(ScalarType::U64);
                            self.emit(SirInstr::LoadMem {
                                dst: fd,
                                addr: sret_p,
                                offset: 8,
                                ty: ScalarType::U64,
                                orig: 0,
                            });
                            V5Val::Handle(fd, ok_ty.clone())
                        }
                        _ => {
                            let w0 = self.slot(ScalarType::U64);
                            self.emit(SirInstr::LoadMem {
                                dst: w0,
                                addr: sret_p,
                                offset: 8,
                                ty: ScalarType::U64,
                                orig: 0,
                            });
                            V5Val::Scalar(w0, ScalarType::U64)
                        }
                    };
                    let saved_ok = self.vars.clone();
                    self.vars.insert(ok_bind.clone(), (ok_val, ok_ty));
                    let ot = self.lower_stmts(ok_body)?;
                    self.vars = saved_ok;
                    if !ot {
                        all_term = false;
                        self.finish_bb(SirTerm::Goto {
                            target: join_bb,
                            orig: 0,
                        });
                    }

                    self.start_bb(err_bb);
                    let (err_bind, err_body) = err_arm.as_ref().unwrap();
                    let ev = self.slot(ScalarType::U64);
                    self.emit(SirInstr::LoadMem {
                        dst: ev,
                        addr: sret_p,
                        offset: 8,
                        ty: ScalarType::U64,
                        orig: 0,
                    });
                    let saved_err = self.vars.clone();
                    self.vars.insert(
                        err_bind.clone(),
                        (V5Val::Scalar(ev, ScalarType::U64), V5Type::Scalar(ScalarType::U64)),
                    );
                    let et = self.lower_stmts(err_body)?;
                    self.vars = saved_err;
                    if !et {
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
                _ => {}
            }
        }
        Ok(false)
    }
}

fn lower_v5_mod(
    mods: &BTreeMap<String, V5Mod>,
    mod_id: &str,
) -> Result<(SirModule, Vec<ModuleFnMeta>), ProjErr> {
    let m = &mods[mod_id];
    let mut sir_fns = Vec::new();
    let mut metas = Vec::new();
    for (fname, fd) in &m.fns {
        let ret_ty = match &fd.ret_ty {
            Some(t) => resolve_v5_type(t)?,
            None => V5Type::Scalar(ScalarType::Void),
        };
        let mut lb = V5Lower::new(mods, mod_id, ret_ty.clone());
        let mut params = Vec::new();
        if ret_ty.is_sret() {
            let sret = lb.slot(ScalarType::U64);
            params.push((sret, ScalarType::U64));
            lb.sret_slot = Some(sret);
        }
        for p in &fd.params {
            let pt = resolve_v5_type(&p.ty)?;
            match pt {
                V5Type::Slice { .. } | V5Type::HeapOwner => {
                    let s0 = lb.slot(ScalarType::U64);
                    let s1 = lb.slot(ScalarType::U64);
                    params.push((s0, ScalarType::U64));
                    params.push((s1, ScalarType::U64));
                    lb.vars.insert(p.name.clone(), (V5Val::Pair(s0, s1, pt.clone()), pt));
                }
                V5Type::ReadHandle
                | V5Type::WriteHandle
                | V5Type::OwnedReadFile
                | V5Type::OwnedWriteFile
                | V5Type::OwnedFile => {
                    let s = lb.slot(ScalarType::U64);
                    params.push((s, ScalarType::U64));
                    lb.vars.insert(p.name.clone(), (V5Val::Handle(s, pt.clone()), pt));
                }
                _ => {
                    let s = lb.slot(ScalarType::U64);
                    params.push((s, ScalarType::U64));
                    lb.vars
                        .insert(p.name.clone(), (V5Val::Scalar(s, ScalarType::U64), pt));
                }
            }
        }
        let sir_ret_ty = if ret_ty.is_sret() || ret_ty == V5Type::Scalar(ScalarType::Void) {
            ScalarType::Void
        } else {
            ScalarType::U64
        };
        lb.cur_bb = 0;
        let term = lb.lower_stmts(&fd.body)?;
        if !term {
            if sir_ret_ty == ScalarType::Void {
                lb.finish_bb(SirTerm::Ret { val: None, orig: 0 });
            } else {
                let z = lb.const_u64(0);
                lb.finish_bb(SirTerm::Ret {
                    val: Some(z),
                    orig: 0,
                });
            }
        }
        let sym = mangle_fn(&m.canon_id, fname);
        let _ = ret_ty.word_count();
        sir_fns.push(SirFn {
            name: sym.clone(),
            params,
            ret_ty: sir_ret_ty,
            slot_types: lb.slot_types,
            stack_objs: lb.stack_objs,
            entry: 0,
            blocks: lb.blocks,
        });
        metas.push(ModuleFnMeta {
            mir_fn_name: sym.clone(),
            elf_sym: sym,
            global: fd.is_pub,
        });
    }
    Ok((SirModule { fns: sir_fns }, metas))
}

pub fn run_v05_project(
    manifest_dir: &Path,
    manifest_text: &str,
    sysroot_opt: Option<&Path>,
    out_opt: Option<&Path>,
    do_build: bool,
) -> Result<(), ProjErr> {
    let manifest = parse_v05_manifest(manifest_text)?;
    let sysroot = resolve_sysroot(sysroot_opt)?;
    let sysroot_files = verify_and_collect_sysroot(&sysroot)?;

    let mut snapshot: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    crate::project::collect_snapshot(manifest_dir, manifest_dir, &mut snapshot)?;
    for (k, v) in sysroot_files {
        snapshot.insert(k, v);
    }
    let ld_path = crate::project::verify_lock(manifest_dir, &snapshot, &[], &[])?;
    let _ = find_ld_path;

    let (mods, order) = load_v5_graph(&manifest, &snapshot)?;
    check_capabilities_v05(&manifest, &mods)?;

    // Naming shape (08): new laras.toml projects must follow the canonical
    // convention; legacy laras.mod trees get a targeted warning instead of a
    // mass rename.
    let strict_names = manifest_dir.join("laras.toml").is_file();
    for mod_id in &order {
        let m = &mods[mod_id];
        if m.is_sysroot {
            continue;
        }
        check_v5_module_names(m, strict_names)?;
        for fd in m.fns.values() {
            check_v5_fn(&mods, mod_id, fd)?;
        }
    }

    if !do_build {
        return Ok(());
    }

    let target = resolve_target(&manifest.target)
        .map_err(|e| ProjErr::policy(format!("target error: {:?}", e)))?;
    let stage = env::temp_dir().join(format!("laras_v05_{}", std::process::id()));
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage)
        .map_err(|e| ProjErr::err("IO", format!("cannot create stage dir: {}", e)))?;

    let mut ld_inputs: Vec<PathBuf> = Vec::new();
    let cfg = AllocConfig::default();

    for mod_id in &order {
        let (sir, fn_metas) = lower_v5_mod(&mods, mod_id)?;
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
// C snapshot generation (v0.13)
// ---------------------------------------------------------------------------

fn parse_emit_c_args(
    args: &[String],
) -> Result<(PathBuf, Option<PathBuf>, PathBuf, Option<PathBuf>, Option<String>), ProjErr> {
    let mut manifest: Option<PathBuf> = None;
    let mut sysroot: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut meta: Option<PathBuf> = None;
    let mut revision: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--sysroot" => {
                let v = args.get(i + 1).ok_or_else(|| ProjErr::err("CLI", "--sysroot needs a value"))?;
                sysroot = Some(PathBuf::from(v));
                i += 2;
            }
            "-o" | "--output" => {
                let v = args.get(i + 1).ok_or_else(|| ProjErr::err("CLI", "-o needs a value"))?;
                out = Some(PathBuf::from(v));
                i += 2;
            }
            "--meta" => {
                let v = args.get(i + 1).ok_or_else(|| ProjErr::err("CLI", "--meta needs a value"))?;
                meta = Some(PathBuf::from(v));
                i += 2;
            }
            "--revision" => {
                let v = args.get(i + 1).ok_or_else(|| ProjErr::err("CLI", "--revision needs a value"))?;
                revision = Some(v.clone());
                i += 2;
            }
            a if !a.starts_with('-') && manifest.is_none() => {
                manifest = Some(PathBuf::from(a));
                i += 1;
            }
            a => return Err(ProjErr::err("CLI", format!("unexpected argument '{}'", a))),
        }
    }
    let manifest = manifest.ok_or_else(|| ProjErr::err("CLI", "emit-c needs a manifest path"))?;
    let out = out.ok_or_else(|| ProjErr::err("CLI", "emit-c needs -o <file.c>"))?;
    Ok((manifest, sysroot, out, meta, revision))
}

fn json_escape(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

fn entry_symbol(mods: &BTreeMap<String, V5Mod>, entry: &str) -> Result<Option<String>, ProjErr> {
    let e = entry.strip_prefix("raw:").unwrap_or(entry);
    let (m, f) = e
        .rsplit_once('.')
        .ok_or_else(|| ProjErr::err("ENTRY", "invalid entry"))?;
    let module = mods
        .get(m)
        .ok_or_else(|| ProjErr::err("ENTRY", format!("entry module '{}' not found", m)))?;
    Ok(Some(mangle_fn(&module.canon_id, f)))
}

pub fn run_emit_c(args: &[String]) -> std::process::ExitCode {
    match emit_c_inner(args) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            crate::project::report_proj_err(&e, false);
            std::process::ExitCode::from(e.rc)
        }
    }
}

fn emit_c_inner(args: &[String]) -> Result<(), ProjErr> {
    let (manifest_path, sysroot_opt, out_path, meta_path, revision) = parse_emit_c_args(args)?;
    let manifest_abs = fs::canonicalize(&manifest_path)
        .map_err(|e| ProjErr::err("MANIFEST", format!("cannot open manifest: {}", e)))?;
    let manifest_dir = manifest_abs
        .parent()
        .ok_or_else(|| ProjErr::err("MANIFEST", "manifest has no parent dir"))?;
    let unified = crate::manifest::parse_path(&manifest_abs)?;
    if unified.profile != "0.5" {
        return Err(ProjErr::err(
            "SNAPSHOT",
            format!("emit-c supports profile=0.5, got '{}'", unified.profile),
        ));
    }
    let manifest_text = unified.to_legacy_text();
    let manifest = parse_v05_manifest(&manifest_text)?;
    let sysroot = resolve_sysroot(sysroot_opt.as_deref())?;
    let sysroot_files = verify_and_collect_sysroot(&sysroot)?;

    let mut snapshot: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    crate::project::collect_snapshot(manifest_dir, manifest_dir, &mut snapshot)?;
    for (k, v) in sysroot_files {
        snapshot.insert(k, v);
    }
    let (mods, order) = load_v5_graph(&manifest, &snapshot)?;
    check_capabilities_v05(&manifest, &mods)?;

    let mut fns = Vec::new();
    for mod_id in &order {
        let (sir, _metas) = lower_v5_mod(&mods, mod_id)?;
        validate_sir_module(&sir).map_err(|e| ProjErr::err("SIR", format!("{:?}", e)))?;
        let mir =
            lower_sir_module_to_mir(&sir).map_err(|e| ProjErr::err("MIR", format!("{}", e)))?;
        fns.extend(mir.fns);
    }
    let entry = if unified.kind == "exe" {
        entry_symbol(&mods, &manifest.entry)?
    } else {
        None
    };

    let mut identity = String::new();
    let mut input_rows: Vec<(String, String)> = Vec::new();
    for (k, v) in &snapshot {
        let h = sha256_hex(v);
        identity.push_str(k);
        identity.push('\0');
        identity.push_str(&h);
        identity.push('\n');
        input_rows.push((k.clone(), h));
    }
    let input_digest = sha256_hex(identity.as_bytes());
    let revision = revision.unwrap_or_else(|| String::from("unknown"));

    let opts = COptions {
        entry: entry.clone(),
        source_revision: revision.clone(),
        input_digest: input_digest.clone(),
        generator: String::from("laras emit-c v0.13"),
    };
    let c = emit_c_module(&MirModule { fns }, &opts)
        .map_err(|e| ProjErr::err("CGEN", e.message))?;

    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|e| ProjErr::err("IO", format!("create {}: {}", parent.display(), e)))?;
        }
    }
    fs::write(&out_path, c.as_bytes())
        .map_err(|e| ProjErr::err("IO", format!("write {}: {}", out_path.display(), e)))?;

    if let Some(mp) = meta_path {
        let mut rows = String::new();
        for (i, (k, h)) in input_rows.iter().enumerate() {
            if i > 0 {
                rows.push_str(",\n");
            }
            rows.push_str(&format!(
                "    {{\"path\": \"{}\", \"sha256\": \"{}\"}}",
                json_escape(k),
                h
            ));
        }
        let entry_json = match &entry {
            Some(e) => format!("\"{}\"", json_escape(e)),
            None => String::from("null"),
        };
        let meta = format!(
            "{{\n  \"schema\": \"laras-c-snapshot/1\",\n  \"generator\": \"laras emit-c v0.13\",\n  \"source_revision\": \"{}\",\n  \"entry\": {},\n  \"profile\": \"0.5\",\n  \"target\": \"{}\",\n  \"os\": \"linux\",\n  \"abi\": \"sysv64\",\n  \"input_digest\": \"{}\",\n  \"inputs\": [\n{}\n  ],\n  \"c_assumptions\": {{\n    \"standard\": \"gnu11\",\n    \"compilers\": \"GCC 14 or Clang 21 on Linux x86-64\",\n    \"int_bits\": 32,\n    \"long_bits\": 64,\n    \"pointer_bits\": 64,\n    \"endianness\": \"little\",\n    \"int128\": \"required (unsigned __int128 for overflow checks)\",\n    \"inline_asm\": \"Linux x86-64 syscall ABI\"\n  }}\n}}\n",
            json_escape(&revision),
            entry_json,
            json_escape(&manifest.target),
            input_digest,
            rows
        );
        if let Some(parent) = mp.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|e| ProjErr::err("IO", format!("create {}: {}", parent.display(), e)))?;
            }
        }
        fs::write(&mp, meta.as_bytes())
            .map_err(|e| ProjErr::err("IO", format!("write {}: {}", mp.display(), e)))?;
    }

    println!("SNAPSHOT {}", out_path.display());
    println!("INPUT_DIGEST {}", input_digest);
    Ok(())
}

// ---------------------------------------------------------------------------
// Naming shape (08)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum NameShape {
    Value,
    Const,
    Type,
}

fn is_snake(name: &str) -> bool {
    let b = name.as_bytes();
    if b.is_empty() || !b[0].is_ascii_lowercase() {
        return false;
    }
    let mut prev_us = false;
    for &c in b {
        if !(c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_') {
            return false;
        }
        if c == b'_' && prev_us {
            return false;
        }
        prev_us = c == b'_';
    }
    !prev_us
}

fn is_screaming(name: &str) -> bool {
    let b = name.as_bytes();
    if b.is_empty() || !b[0].is_ascii_uppercase() {
        return false;
    }
    let mut prev_us = false;
    for &c in b {
        if !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_') {
            return false;
        }
        if c == b'_' && prev_us {
            return false;
        }
        prev_us = c == b'_';
    }
    !prev_us
}

fn is_pascal(name: &str) -> bool {
    let b = name.as_bytes();
    !b.is_empty() && b[0].is_ascii_uppercase() && b.iter().all(|c| c.is_ascii_alphanumeric())
}

fn shape_ok(name: &str, shape: NameShape) -> bool {
    match shape {
        NameShape::Value => is_snake(name),
        NameShape::Const => is_screaming(name),
        NameShape::Type => is_pascal(name),
    }
}

fn shape_label(shape: NameShape) -> &'static str {
    match shape {
        NameShape::Value => "snake_case",
        NameShape::Const => "SCREAMING_SNAKE_CASE",
        NameShape::Type => "PascalCase",
    }
}

fn collect_body_names(stmts: &[Stmt], out: &mut Vec<String>) {
    for s in stmts {
        match s {
            Stmt::Decl { name, .. } => out.push(name.clone()),
            Stmt::Unsafe(body) => collect_body_names(body, out),
            Stmt::Match {
                ok_arm,
                err_arm,
                ..
            } => {
                if let Some((n, body)) = ok_arm {
                    out.push(n.clone());
                    collect_body_names(body, out);
                }
                if let Some((n, body)) = err_arm {
                    out.push(n.clone());
                    collect_body_names(body, out);
                }
            }
            Stmt::If {
                branches, else_body, ..
            } => {
                for (_, body) in branches {
                    collect_body_names(body, out);
                }
                if let Some(body) = else_body {
                    collect_body_names(body, out);
                }
            }
            Stmt::While { body, .. } => collect_body_names(body, out),
            _ => {}
        }
    }
}

fn check_v5_module_names(m: &V5Mod, strict: bool) -> Result<(), ProjErr> {
    let mut names: Vec<(String, NameShape)> = Vec::new();
    for c in m.consts.keys() {
        names.push((c.clone(), NameShape::Const));
    }
    for (fname, fd) in &m.fns {
        names.push((fname.clone(), NameShape::Value));
        for p in &fd.params {
            names.push((p.name.clone(), NameShape::Value));
        }
        let mut locals = Vec::new();
        collect_body_names(&fd.body, &mut locals);
        for l in locals {
            names.push((l, NameShape::Value));
        }
    }
    for (name, shape) in names {
        if shape_ok(&name, shape) {
            continue;
        }
        let msg = format!(
            "declaration '{}' does not follow {}",
            name,
            shape_label(shape)
        );
        if strict {
            return Err(ProjErr::err("NAME", msg));
        }
        eprintln!("WARN NAME: {} (legacy project; not renamed)", msg);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f08_name_shape_rules() {
        assert!(is_snake("main"));
        assert!(is_snake("p_add"));
        assert!(is_snake("x"));
        assert!(!is_snake("Main"));
        assert!(!is_snake("main__x"));
        assert!(!is_snake("main_"));
        assert!(is_screaming("MAX_LBL"));
        assert!(!is_screaming("MaxLbl"));
        assert!(is_pascal("OwnedReadFile"));
        assert!(!is_pascal("owned_file"));
    }

    fn check_app_main(src: &str) -> Result<(), ProjErr> {
        let sysroot_src = include_bytes!("../../../sysroot/linux/linux.laras").to_vec();
        let linux_mod = parse_v5_mod(
            "linux",
            true,
            vec![(String::from("@linux/linux.laras"), sysroot_src)],
        )?;
        let app_mod = parse_v5_mod(
            "app",
            false,
            vec![(String::from("src/app/main.laras"), src.as_bytes().to_vec())],
        )?;
        let mut mods = BTreeMap::new();
        mods.insert(String::from("linux"), linux_mod);
        mods.insert(String::from("app"), app_mod);
        let fd = mods["app"].fns.get("main").expect("main fn required");
        check_v5_fn(&mods, "app", fd)
    }

    #[test]
    fn f01_unused_result_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    b: [u8; 4] := [65, 0, 255, 10]
    r := linux.write_all(linux.stdout(), slice(b, 0, 4))
    return 42
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn f01_branch_only_result_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    b: [u8; 4] := [65, 0, 255, 10]
    r := linux.write_all(linux.stdout(), slice(b, 0, 4))
    if b[0] == 65:
        return 42
    match r:
        ok(n):
            return n
        err(e):
            return 99
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn f01_handled_result_ok() {
        let src = r#"import linux
pub fn main() -> u64:
    b: [u8; 4] := [65, 0, 255, 10]
    r := linux.write_all(linux.stdout(), slice(b, 0, 4))
    match r:
        ok(n):
            if n == 4:
                return 42
            return 98
        err(e):
            return 99
"#;
        assert!(check_app_main(src).is_ok());
    }

    #[test]
    fn f01_both_branches_handled_ok() {
        let src = r#"import linux
pub fn main() -> u64:
    b: [u8; 4] := [65, 0, 255, 10]
    r := linux.write_all(linux.stdout(), slice(b, 0, 4))
    if b[0] == 65:
        match r:
            ok(n):
                return 42
            err(e):
                return 99
    match r:
        ok(n):
            if n == 4:
                return 42
            return 98
        err(e):
            return 99
"#;
        assert!(check_app_main(src).is_ok());
    }

    #[test]
    fn f01_overwrite_unhandled_result_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    b: [u8; 4] := [65, 0, 255, 10]
    mut r := linux.write_all(linux.stdout(), slice(b, 0, 4))
    r = linux.write_all(linux.stdout(), slice(b, 0, 4))
    match r:
        ok(n):
            return 42
        err(e):
            return 99
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn f01_move_unhandled_result_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    b: [u8; 4] := [65, 0, 255, 10]
    r1 := linux.write_all(linux.stdout(), slice(b, 0, 4))
    r2 := r1
    return 42
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn f01_move_handled_result_ok() {
        let src = r#"import linux
pub fn main() -> u64:
    b: [u8; 4] := [65, 0, 255, 10]
    r1 := linux.write_all(linux.stdout(), slice(b, 0, 4))
    r2 := r1
    match r2:
        ok(n):
            return 42
        err(e):
            return 99
"#;
        assert!(check_app_main(src).is_ok());
    }

    #[test]
    fn f01_loop_continue_unhandled_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    b: [u8; 4] := [65, 0, 255, 10]
    mut i: u64 := 0
    while i < 2:
        i = i + 1
        r := linux.write_all(linux.stdout(), slice(b, 0, 4))
        if i == 1:
            continue
        match r:
            ok(n):
                return 42
            err(e):
                return 99
    return 0
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn f01_loop_handled_ok() {
        let src = r#"import linux
pub fn main() -> u64:
    b: [u8; 4] := [65, 0, 255, 10]
    mut i: u64 := 0
    while i < 2:
        i = i + 1
        r := linux.write_all(linux.stdout(), slice(b, 0, 4))
        match r:
            ok(n):
                i = i + 0
            err(e):
                return 99
    return 42
"#;
        assert!(check_app_main(src).is_ok());
    }

    #[test]
    fn f01_shadow_outer_unhandled_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    b: [u8; 4] := [65, 0, 255, 10]
    r := linux.write_all(linux.stdout(), slice(b, 0, 4))
    if b[0] == 65:
        r := linux.write_all(linux.stdout(), slice(b, 0, 4))
        match r:
            ok(n):
                return 42
            err(e):
                return 99
    return 0
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn f01_double_match_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    mut b: [u8; 4] := [65, 0, 255, 10]
    r := linux.write_all(linux.stdout(), slice(b, 0, 4))
    match r:
        ok(n):
            b[0] = 66
        err(e):
            return 99
    match r:
        ok(n):
            return 42
        err(e):
            return 98
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn f02_alias_after_free_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    match linux.alloc(4097):
        ok(h):
            s := linux.bytes(h)
            t := s
            match linux.free(h):
                ok(status):
                    return t[0] as u64
                err(e):
                    return 96
        err(e):
            return 99
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR LIFETIME"), "got: {}", err.msg);
    }

    #[test]
    fn f02_alias_last_before_free_ok() {
        let src = r#"import linux
pub fn main() -> u64:
    match linux.alloc(4097):
        ok(h):
            s := linux.bytes(h)
            t := s
            n := t[0] as u64
            match linux.free(h):
                ok(status):
                    return n + 42
                err(e):
                    return 96
        err(e):
            return 99
"#;
        assert!(check_app_main(src).is_ok());
    }

    #[test]
    fn f02_chain_after_free_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    match linux.alloc(4097):
        ok(h):
            s := linux.bytes(h)
            mid := s
            t := mid
            match linux.free(h):
                ok(status):
                    return t[0] as u64
                err(e):
                    return 96
        err(e):
            return 99
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR LIFETIME"), "got: {}", err.msg);
    }

    #[test]
    fn f02_chain_last_before_free_ok() {
        let src = r#"import linux
pub fn main() -> u64:
    match linux.alloc(4097):
        ok(h):
            s := linux.bytes(h)
            mid := s
            t := mid
            n := t[0] as u64
            match linux.free(h):
                ok(status):
                    return n + 42
                err(e):
                    return 96
        err(e):
            return 99
"#;
        assert!(check_app_main(src).is_ok());
    }

    #[test]
    fn f02_subslice_after_free_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    match linux.alloc(4097):
        ok(h):
            s := linux.bytes(h)
            t := slice(s, 0, 1)
            match linux.free(h):
                ok(status):
                    return t[0] as u64
                err(e):
                    return 96
        err(e):
            return 99
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR LIFETIME"), "got: {}", err.msg);
    }

    #[test]
    fn f02_subslice_last_before_free_ok() {
        let src = r#"import linux
pub fn main() -> u64:
    match linux.alloc(4097):
        ok(h):
            s := linux.bytes(h)
            t := slice(s, 0, 1)
            n := t[0] as u64
            match linux.free(h):
                ok(status):
                    return n + 42
                err(e):
                    return 96
        err(e):
            return 99
"#;
        assert!(check_app_main(src).is_ok());
    }

    #[test]
    fn f02_mut_alias_simultaneous_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    match linux.alloc(4097):
        ok(h):
            s := linux.bytes(h)
            t := s
            v := (s[0] as u64) + (t[0] as u64)
            match linux.free(h):
                ok(status):
                    return v
                err(e):
                    return 96
        err(e):
            return 99
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR BORROW"), "got: {}", err.msg);
    }

    #[test]
    fn f02_branch_alias_after_free_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    match linux.alloc(4097):
        ok(h):
            s := linux.bytes(h)
            t := s
            match linux.free(h):
                ok(status):
                    if status == 0:
                        return t[0] as u64
                    return 1
                err(e):
                    return 96
        err(e):
            return 99
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR LIFETIME"), "got: {}", err.msg);
    }

    #[test]
    fn f02_loop_break_alias_after_free_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    match linux.alloc(4097):
        ok(h):
            s := linux.bytes(h)
            t := s
            mut i: u64 := 0
            while i < 1:
                i = i + 1
                break
            match linux.free(h):
                ok(status):
                    return t[0] as u64
                err(e):
                    return 96
        err(e):
            return 99
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR LIFETIME"), "got: {}", err.msg);
    }

    #[test]
    fn f02_escape_local_slice_rejected() {
        let src = r#"pub fn main() -> slice<u8>:
    b: [u8; 4] := [1, 2, 3, 4]
    s := slice(b, 0, 4)
    return s
"#;
        let err = check_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR BORROW"), "got: {}", err.msg);
    }

    fn check_and_lower_app_main(src: &str) -> Result<SirModule, ProjErr> {
        let sysroot_src = include_bytes!("../../../sysroot/linux/linux.laras").to_vec();
        let linux_mod = parse_v5_mod(
            "linux",
            true,
            vec![(String::from("@linux/linux.laras"), sysroot_src)],
        )?;
        let app_mod = parse_v5_mod(
            "app",
            false,
            vec![(String::from("src/app/main.laras"), src.as_bytes().to_vec())],
        )?;
        let mut mods = BTreeMap::new();
        mods.insert(String::from("linux"), linux_mod);
        mods.insert(String::from("app"), app_mod);
        let fd = mods["app"].fns.get("main").expect("main fn required");
        check_v5_fn(&mods, "app", fd)?;
        let (sir, _metas) = lower_v5_mod(&mods, "app")?;
        validate_sir_module(&sir).map_err(|e| ProjErr::err("SIR", format!("{:?}", e)))?;
        Ok(sir)
    }

    #[test]
    fn a05_result_reassign_lowers_with_dedicated_storage() {
        let src = r#"import linux
pub fn main() -> u64:
    mut r := linux.arg(0)
    match r:
        ok(x):
            r = linux.arg(1)
        err(e):
            return 92
    match r:
        ok(y):
            return y[0] as u64
        err(code):
            return 42
"#;
        let sir = check_and_lower_app_main(src).expect("should check and lower cleanly");
        let main_fn = &sir.fns[0];
        let obj24 = main_fn.stack_objs.iter().filter(|o| o.size == 24).count();
        assert!(obj24 >= 3, "expected dedicated 24B Result storage + sret temps, got {}", obj24);
    }

    #[test]
    fn a05_slice_reassign_lowers_with_dedicated_pair_storage() {
        let src = r#"import linux
pub fn main() -> u64:
    b: [u8; 4] := [65, 42, 0, 99]
    mut s := slice(b, 0, 1)
    s = slice(b, 1, 2)
    match linux.write_all(linux.stdout(), s):
        ok(n):
            return n
        err(e):
            return 94
"#;
        let sir = check_and_lower_app_main(src).expect("should check and lower cleanly");
        let main_fn = &sir.fns[0];
        let obj16 = main_fn.stack_objs.iter().filter(|o| o.size == 16).count();
        assert!(obj16 >= 1, "expected dedicated 16B PairObj storage, got {}", obj16);
    }

    #[test]
    fn a05_slice_branch_loop_alias_and_overlap_lower() {
        let src = r#"import linux
pub fn main() -> u64:
    b: [u8; 4] := [65, 42, 0, 99]
    mut s := slice(b, 0, 4)
    mut t := s
    if b[1] == 42:
        t = slice(b, 1, 2)
    mut i: u64 := 0
    while i < 1:
        s = slice(s, 1, 2)
        i = i + 1
    match linux.write_all(linux.stdout(), s):
        ok(n):
            return n + t[0] as u64
        err(e):
            return 94
"#;
        let sir = check_and_lower_app_main(src).expect("should check and lower cleanly");
        let main_fn = &sir.fns[0];
        let obj16 = main_fn.stack_objs.iter().filter(|o| o.size == 16).count();
        assert!(obj16 >= 2, "expected separate 16B slots for s and t, got {}", obj16);
    }

    #[test]
    fn a05_overwrite_unhandled_result_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    mut r := linux.arg(0)
    r = linux.arg(1)
    match r:
        ok(x):
            return 42
        err(e):
            return 98
"#;
        let err = check_and_lower_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR RESULT"), "got: {}", err.msg);
    }

    #[test]
    fn a05_reassigned_heap_slice_after_free_rejected() {
        let src = r#"import linux
pub fn main() -> u64:
    mut b: [u8; 2] := [42, 0]
    match linux.alloc(4097):
        ok(h):
            mut s := slice(b, 0, 2)
            s = linux.bytes(h)
            match linux.free(h):
                ok(status):
                    return s[0] as u64
                err(e):
                    return 96
        err(e):
            return 99
"#;
        let err = check_and_lower_app_main(src).unwrap_err();
        assert!(err.msg.contains("PROJECT_ERR LIFETIME"), "got: {}", err.msg);
    }

    #[test]
    fn a05_reassigned_local_slice_before_free_allowed() {
        let src = r#"import linux
pub fn main() -> u64:
    mut b: [u8; 2] := [42, 0]
    match linux.alloc(4097):
        ok(h):
            mut s := linux.bytes(h)
            s[0] = 7
            s = slice(b, 0, 2)
            n := s[0] as u64
            match linux.free(h):
                ok(status):
                    return n
                err(e):
                    return 96
        err(e):
            return 99
"#;
        check_and_lower_app_main(src).expect("a_heap transfer before free should pass");
    }
}
