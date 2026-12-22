//! LARAS v0.4 multi-module project driver (`check-project` / `build-project`).
//!
//! Enforces the frozen I0–I5 contract:
//! - Strict `laras.mod` manifest validation (policy rc 3, schema/entry/root rc 1)
//! - In-memory immutable snapshot + `laras.lock` SHA-256 verification
//! - Directory-as-module graph, non-transitive per-file imports, cycle detection
//! - Cross-module visibility, static initializer evaluation, ABI & borrow checks
//! - Separate compilation (`ET_REL` per reachable module with real relocations)
//! - External GNU `ld` linking without shell, post-link validation, atomic publish

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitCode};

use laras_encode::elf::{emit_elf64_rel_full, validate_elf64_rel_full};
use laras_encode::target::resolve_target;
use laras_ext::{require_authorized, ExtRow};
use laras_frontend::ast::{
    AssignOp, BinOp, ConstDecl, Expr, FnDecl, Item, Module, ScalarType, Stmt, StaticDecl,
    StructDecl, Type, UnOp,
};
use laras_frontend::parse_source;
use laras_link::validate_elf64_exec_multi;
use laras_mir::lower_sir_module_to_mir;
use laras_mir::{validate_mir_module, BASELINE64};
use laras_regalloc::linear::{alloc_fn, validate_alloc, AllocConfig, ValidatedAlloc};
use laras_sir::ir::{SirBlock, SirFn, SirInstr, SirModule, SirTerm, StackObjSpec};
use laras_sir::validate_sir_module;

use crate::codegen::{
    compile_module_object, emit_project_start_stub_obj, ModuleFnMeta, StaticDataSpec,
};

// ---------------------------------------------------------------------------
// Pure-Rust SHA-256 (FIPS 180-4) — zero external dependencies, zero unsafe.
// ---------------------------------------------------------------------------

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in msg.chunks_exact(64) {
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(SHA256_K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, val) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&val.to_be_bytes());
    }
    out
}

pub fn sha256_hex(data: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = sha256_bytes(data);
    let mut s = String::with_capacity(64);
    for b in digest {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

// ---------------------------------------------------------------------------
// Error helper (carries exit code: 3 for POLICY, 1 for all other failures).
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub(crate) struct ProjErr {
    pub(crate) rc: u8,
    pub(crate) msg: String,
    pub(crate) diag: Option<crate::diag::DiagData>,
}

impl ProjErr {
    pub(crate) fn err(cat: &str, msg: impl Into<String>) -> Self {
        Self {
            rc: 1,
            msg: format!("PROJECT_ERR {}: {}", cat, msg.into()),
            diag: None,
        }
    }
    pub(crate) fn policy(msg: impl Into<String>) -> Self {
        Self {
            rc: 3,
            msg: format!("ERR_POLICY {}", msg.into()),
            diag: None,
        }
    }
    pub(crate) fn at(code: &'static str, cause: impl Into<String>, span: crate::diag::SrcSpan) -> Self {
        let cause = cause.into();
        Self {
            rc: 1,
            msg: format!("PROJECT_ERR {}: {}", code, cause),
            diag: Some(crate::diag::DiagData {
                code,
                span,
                cause,
            }),
        }
    }
}

// ---------------------------------------------------------------------------
// Manifest & Lock Verification
// ---------------------------------------------------------------------------

pub(crate) const REQUIRED_KEYS: &[&str] = &[
    "profile", "target", "os", "abi", "features", "opt", "root", "kind", "entry", "policy", "dep",
    "native",
];

#[derive(Clone, Debug)]
struct Manifest {
    target: String,
    root: String,
    kind: String,
    entry: String,
    deps: Vec<(String, String)>, // (name, rel_path)
    native: Vec<String>,
}

fn check_policy_feature(feat: &str) -> Result<(), ProjErr> {
    let row = match feat {
        "fpF64CanonicalNan" => ExtRow::FpF64CanonicalNan,
        "simdSse2Lane128" => ExtRow::SimdSse2Lane128,
        "atomicAcqRel" => ExtRow::AtomicAcqRel,
        "avx512" => ExtRow::Avx512,
        "aarch64Target" => ExtRow::Aarch64Target,
        "riscv64Target" => ExtRow::Riscv64Target,
        "relaxedWeakMemory" => ExtRow::RelaxedWeakMemory,
        other => {
            return Err(ProjErr::policy(format!(
                "ERR_POLICY_UNKNOWN_FEATURE unknown feature '{}'",
                other
            )));
        }
    };
    if !require_authorized(row) {
        return Err(ProjErr::policy(format!(
            "ERR_POLICY_DEFERRED_FEATURE feature '{}' is DEFERRED and cannot be activated",
            feat
        )));
    }
    Ok(())
}

pub(crate) fn validate_rel_path(raw: &str, label: &str) -> Result<String, ProjErr> {
    if raw.is_empty() || raw.starts_with('/') || raw.contains('\\') || raw.contains('\0') {
        return Err(ProjErr::err("ROOT", format!("invalid {} path '{}'", label, raw)));
    }
    let p = Path::new(raw);
    let mut parts = Vec::new();
    for comp in p.components() {
        match comp {
            Component::Normal(s) => {
                let st = s
                    .to_str()
                    .ok_or_else(|| ProjErr::err("ROOT", format!("non-utf8 {} path", label)))?;
                parts.push(st);
            }
            Component::CurDir => {}
            _ => {
                return Err(ProjErr::err(
                    "ROOT",
                    format!("path traversal forbidden in {} '{}'", label, raw),
                ));
            }
        }
    }
    if parts.is_empty() {
        return Err(ProjErr::err("ROOT", format!("empty {} path '{}'", label, raw)));
    }
    Ok(parts.join("/"))
}

fn parse_manifest(text: &str) -> Result<Manifest, ProjErr> {
    if text.contains('\r') {
        return Err(ProjErr::err("MANIFEST", "CRLF line endings forbidden in laras.mod"));
    }
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for (idx, line) in text.split('\n').enumerate() {
        if line.is_empty() {
            if idx + 1 == text.split('\n').count() {
                continue;
            }
            return Err(ProjErr::err("MANIFEST", format!("blank line at {}", idx + 1)));
        }
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| ProjErr::err("MANIFEST", format!("missing '=' at line {}", idx + 1)))?;
        if !REQUIRED_KEYS.contains(&k) {
            return Err(ProjErr::err("MANIFEST", format!("foreign key '{}' in laras.mod", k)));
        }
        if map.contains_key(k) {
            return Err(ProjErr::err("MANIFEST", format!("duplicate key '{}' in laras.mod", k)));
        }
        map.insert(k.to_string(), v.to_string());
    }
    for &k in REQUIRED_KEYS {
        if !map.contains_key(k) {
            return Err(ProjErr::err("MANIFEST", format!("missing required key '{}'", k)));
        }
    }

    // 1. Policy checks first (target & features -> rc 3).
    let target = map["target"].clone();
    if target != "baseline64" {
        return Err(ProjErr::policy(format!(
            "ERR_POLICY_DEFERRED_TARGET target '{}' is DEFERRED or unsupported",
            target
        )));
    }
    let features = map["features"].trim();
    if !features.is_empty() {
        for feat in features.split(',') {
            let f = feat.trim();
            if !f.is_empty() {
                check_policy_feature(f)?;
            }
        }
        return Err(ProjErr::policy(format!(
            "ERR_POLICY_DEFERRED_FEATURE features '{}' not allowed in v0.4",
            features
        )));
    }

    // 2. Schema checks.
    if map["profile"] != "0.4" {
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
    let kind = map["kind"].clone();
    if kind != "exe" && kind != "lib" {
        return Err(ProjErr::err("MANIFEST", format!("unsupported kind '{}'", kind)));
    }

    // 3. Entry presence check.
    let entry = map["entry"].clone();
    if kind == "lib" && !entry.is_empty() {
        return Err(ProjErr::err("ENTRY", "library manifest must have empty entry"));
    }
    if kind == "exe" && entry.is_empty() {
        return Err(ProjErr::err("ENTRY", "executable manifest requires an entry"));
    }

    // 4. Root, dep, and native containment checks BEFORE traversal or lock check.
    let root = validate_rel_path(&map["root"], "root")?;
    let mut deps = Vec::new();
    let dep_raw = map["dep"].as_str();
    if !dep_raw.is_empty() {
        let (nv, dpath) = dep_raw
            .split_once(':')
            .ok_or_else(|| ProjErr::err("MANIFEST", format!("invalid dep spec '{}'", dep_raw)))?;
        let (dname, _dver) = nv
            .split_once('@')
            .ok_or_else(|| ProjErr::err("MANIFEST", format!("invalid dep name@ver '{}'", nv)))?;
        if dname.is_empty() {
            return Err(ProjErr::err("MANIFEST", "empty dep name"));
        }
        let clean = validate_rel_path(dpath, "dep")?;
        deps.push((dname.to_string(), clean));
    }

    let mut native = Vec::new();
    let nat_raw = map["native"].as_str();
    if !nat_raw.is_empty() {
        for item in nat_raw.split(',') {
            let clean = validate_rel_path(item.trim(), "native")?;
            if !clean.ends_with(".o") {
                return Err(ProjErr::err("MANIFEST", format!("native input '{}' must be .o", clean)));
            }
            native.push(clean);
        }
    }

    Ok(Manifest {
        target,
        root,
        kind,
        entry,
        deps,
        native,
    })
}

pub(crate) fn find_ld_path() -> Result<PathBuf, ProjErr> {
    if let Ok(path_env) = env::var("PATH") {
        for dir in path_env.split(':') {
            if dir.is_empty() {
                continue;
            }
            let cand = Path::new(dir).join("ld");
            if cand.is_file() {
                return fs::canonicalize(&cand)
                    .map_err(|e| ProjErr::err("LOCK", format!("cannot resolve ld: {}", e)));
            }
        }
    }
    Err(ProjErr::err("LOCK", "cannot locate GNU ld in PATH"))
}

pub(crate) fn collect_snapshot(
    base: &Path,
    dir: &Path,
    out: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), ProjErr> {
    let entries = fs::read_dir(dir)
        .map_err(|e| ProjErr::err("ROOT", format!("cannot read dir '{}': {}", dir.display(), e)))?;
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in entries {
        let entry = entry
            .map_err(|e| ProjErr::err("ROOT", format!("dir entry error: {}", e)))?;
        paths.push(entry.path());
    }
    paths.sort();
    for p in paths {
        let meta = fs::symlink_metadata(&p)
            .map_err(|e| ProjErr::err("ROOT", format!("stat '{}': {}", p.display(), e)))?;
        if meta.file_type().is_symlink() {
            return Err(ProjErr::err("ROOT", format!("symlink forbidden: {}", p.display())));
        }
        let rel = p
            .strip_prefix(base)
            .map_err(|_| ProjErr::err("ROOT", "path escaped project root"))?;
        let rel_str = rel
            .to_str()
            .ok_or_else(|| ProjErr::err("ROOT", "non-utf8 path"))?
            .replace('\\', "/");
        if meta.is_dir() {
            collect_snapshot(base, &p, out)?;
        } else if meta.is_file() {
            if rel_str == "laras.lock" {
                continue;
            }
            let bytes = fs::read(&p)
                .map_err(|e| ProjErr::err("LOCK", format!("read '{}': {}", rel_str, e)))?;
            out.insert(rel_str, bytes);
        }
    }
    Ok(())
}

pub(crate) fn computed_lock(
    snapshot: &BTreeMap<String, Vec<u8>>,
) -> Result<(BTreeMap<String, String>, PathBuf), ProjErr> {
    let compiler_exe = env::current_exe()
        .map_err(|e| ProjErr::err("LOCK", format!("cannot get compiler exe: {}", e)))?;
    let compiler_bytes = fs::read(&compiler_exe)
        .map_err(|e| ProjErr::err("LOCK", format!("cannot read compiler exe: {}", e)))?;
    let ld_path = find_ld_path()?;
    let ld_bytes = fs::read(&ld_path)
        .map_err(|e| ProjErr::err("LOCK", format!("cannot read ld binary: {}", e)))?;

    let mut actual: BTreeMap<String, String> = BTreeMap::new();
    actual.insert("compiler".to_string(), sha256_hex(&compiler_bytes));
    actual.insert("ld".to_string(), sha256_hex(&ld_bytes));
    for (k, bytes) in snapshot {
        actual.insert(k.clone(), sha256_hex(bytes));
    }
    Ok((actual, ld_path))
}

/// The inputs a lock approves: the manifest itself, dependency trees, declared
/// native objects and the trusted sysroot. Local sources under `root` are not
/// approved content: editing them invalidates build results, not trust.
pub(crate) fn approval_inputs(
    snapshot: &BTreeMap<String, Vec<u8>>,
    deps: &[(String, String)],
    native: &[String],
) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    for (k, v) in snapshot {
        let is_manifest = k == "laras.mod" || k == "laras.toml";
        let is_sysroot = k.starts_with("@linux/");
        let is_native = native.iter().any(|n| n == k);
        let is_dep = deps.iter().any(|(_, p)| {
            let p = p.replace('\\', "/");
            k == &p || k.starts_with(&format!("{}/", p))
        });
        if is_manifest || is_sysroot || is_native || is_dep {
            out.insert(k.clone(), v.clone());
        }
    }
    out
}

/// Content fingerprint of the local source tree under `root`. It keys build
/// results; it never grants or revokes trust.
pub(crate) fn source_fingerprint(
    snapshot: &BTreeMap<String, Vec<u8>>,
    root: &str,
) -> String {
    let prefix = format!("{}/", root);
    let mut data: Vec<u8> = Vec::new();
    for (k, v) in snapshot {
        if k.starts_with(&prefix) {
            data.extend_from_slice(k.as_bytes());
            data.push(0);
            data.extend_from_slice(&sha256_bytes(v));
        }
    }
    sha256_hex(&data)
}

pub(crate) fn verify_lock(
    manifest_dir: &Path,
    snapshot: &BTreeMap<String, Vec<u8>>,
    deps: &[(String, String)],
    native: &[String],
) -> Result<PathBuf, ProjErr> {
    let lock_path = manifest_dir.join("laras.lock");
    let lock_meta = fs::symlink_metadata(&lock_path)
        .map_err(|_| ProjErr::err("LOCK", "missing laras.lock"))?;
    if lock_meta.file_type().is_symlink() || !lock_meta.is_file() {
        return Err(ProjErr::err("LOCK", "laras.lock must be a regular file"));
    }
    let lock_bytes = fs::read(&lock_path)
        .map_err(|e| ProjErr::err("LOCK", format!("cannot read laras.lock: {}", e)))?;
    let lock_text = String::from_utf8(lock_bytes)
        .map_err(|_| ProjErr::err("LOCK", "laras.lock is not valid UTF-8"))?;
    if !lock_text.ends_with('\n') || lock_text.contains('\r') {
        return Err(ProjErr::err("LOCK", "laras.lock must use LF endings with trailing LF"));
    }

    let mut expected: BTreeMap<String, String> = BTreeMap::new();
    for line in lock_text[..lock_text.len() - 1].split('\n') {
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| ProjErr::err("LOCK", "malformed line in laras.lock"))?;
        if expected.insert(k.to_string(), v.to_string()).is_some() {
            return Err(ProjErr::err("LOCK", format!("duplicate lock key '{}'", k)));
        }
    }

    let manifest_name = if expected.contains_key("laras.toml") {
        "laras.toml"
    } else {
        "laras.mod"
    };
    let approved = approval_inputs(snapshot, deps, native);
    let (actual, ld_path) = computed_lock(&approved)?;

    if actual.len() != expected.len() {
        let unlocked: Vec<&String> = actual.keys().filter(|k| !expected.contains_key(*k)).collect();
        let stale: Vec<&String> = expected.keys().filter(|k| !actual.contains_key(*k)).collect();
        return Err(ProjErr::err(
            "LOCK",
            format!(
                "laras.lock file set mismatch (unlocked: {:?}, stale: {:?}); review the change, then run 'laras lock {}'",
                unlocked, stale, manifest_name
            ),
        ));
    }
    for (k, av) in &actual {
        match expected.get(k) {
            Some(ev) if ev == av => {}
            Some(_) => {
                return Err(ProjErr::err(
                    "LOCK",
                    format!(
                        "hash mismatch for '{}'; review the change, then run 'laras lock {}'",
                        k, manifest_name
                    ),
                ));
            }
            None => {
                return Err(ProjErr::err("LOCK", format!("missing lock entry for '{}'", k)));
            }
        }
    }
    Ok(ld_path)
}

// ---------------------------------------------------------------------------
// Module Graph, Parsing & Indexing
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct FileAst {
    rel_path: String,
    imports: BTreeSet<String>,
    items: Vec<Item>,
}

#[derive(Clone, Debug)]
struct ModUnit {
    id: String,               // e.g. "app", "math", "math.core"
    canon_id: CanonicalModId, // typed canonical identity for symbols/objects/types
    files: Vec<FileAst>,
    structs: BTreeMap<String, (StructDecl, usize)>, // name -> (decl, file_idx)
    consts: BTreeMap<String, (ConstDecl, usize)>,   // name -> (decl, file_idx)
    fns: BTreeMap<String, (FnDecl, usize)>,         // name -> (decl, file_idx)
    statics: BTreeMap<String, (StaticDecl, usize)>, // name -> (decl, file_idx)
    externs: BTreeMap<String, (laras_frontend::ast::ExternFnDecl, usize)>,
}

fn discover_module_files(
    snapshot: &BTreeMap<String, Vec<u8>>,
    dir_prefix: &str,
) -> Vec<(String, Vec<u8>)> {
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

fn resolve_mod_dir(manifest: &Manifest, mod_id: &str) -> String {
    for (dname, dpath) in &manifest.deps {
        if mod_id == dname {
            return dpath.clone();
        }
        if let Some(sub) = mod_id.strip_prefix(&format!("{}.", dname)) {
            return format!("{}/{}", dpath, sub.replace('.', "/"));
        }
    }
    format!("{}/{}", manifest.root, mod_id.replace('.', "/"))
}

fn load_module(
    snapshot: &BTreeMap<String, Vec<u8>>,
    manifest: &Manifest,
    mod_id: &str,
) -> Result<ModUnit, ProjErr> {
    let dir = resolve_mod_dir(manifest, mod_id);
    let files_raw = discover_module_files(snapshot, &dir);
    if files_raw.is_empty() {
        return Err(ProjErr::err(
            "MODULE",
            format!("module '{}' directory '{}' not found or empty", mod_id, dir),
        ));
    }

    let mut files = Vec::new();
    let mut structs: BTreeMap<String, (StructDecl, usize)> = BTreeMap::new();
    let mut consts: BTreeMap<String, (ConstDecl, usize)> = BTreeMap::new();
    let mut fns: BTreeMap<String, (FnDecl, usize)> = BTreeMap::new();
    let mut statics: BTreeMap<String, (StaticDecl, usize)> = BTreeMap::new();
    let mut externs: BTreeMap<String, (laras_frontend::ast::ExternFnDecl, usize)> = BTreeMap::new();
    let mut seen_names: BTreeSet<String> = BTreeSet::new();

    for (fidx, (rel_path, bytes)) in files_raw.into_iter().enumerate() {
        let src = String::from_utf8(bytes)
            .map_err(|_| ProjErr::err("SYNTAX", format!("non-utf8 source '{}'", rel_path)))?;
        let parsed: Module = parse_source(&src)
            .map_err(|d| ProjErr::err("SYNTAX", format!("{}: {:?}", rel_path, d)))?;
        let mut imports = BTreeSet::new();
        for item in &parsed.items {
            match item {
                Item::Import(segs) => {
                    let target = segs.join(".");
                    imports.insert(target);
                }
                Item::Struct(s) => {
                    if !seen_names.insert(s.name.clone()) {
                        return Err(ProjErr::err(
                            "DUP",
                            format!("duplicate declaration '{}' in module '{}'", s.name, mod_id),
                        ));
                    }
                    structs.insert(s.name.clone(), (s.clone(), fidx));
                }
                Item::Fn(f) => {
                    if !seen_names.insert(f.name.clone()) {
                        return Err(ProjErr::err(
                            "DUP",
                            format!("duplicate declaration '{}' in module '{}'", f.name, mod_id),
                        ));
                    }
                    fns.insert(f.name.clone(), (f.clone(), fidx));
                }
                Item::Static(st) => {
                    if !seen_names.insert(st.name.clone()) {
                        return Err(ProjErr::err(
                            "DUP",
                            format!("duplicate declaration '{}' in module '{}'", st.name, mod_id),
                        ));
                    }
                    statics.insert(st.name.clone(), (st.clone(), fidx));
                }
                Item::ExternFn(ex) => {
                    if !seen_names.insert(ex.name.clone()) {
                        return Err(ProjErr::err(
                            "DUP",
                            format!("duplicate declaration '{}' in module '{}'", ex.name, mod_id),
                        ));
                    }
                    externs.insert(ex.name.clone(), (ex.clone(), fidx));
                }
                Item::Const(c) => {
                    if !seen_names.insert(c.name.clone()) {
                        return Err(ProjErr::err(
                            "DUP",
                            format!("duplicate declaration '{}' in module '{}'", c.name, mod_id),
                        ));
                    }
                    consts.insert(c.name.clone(), (c.clone(), fidx));
                }
            }
        }
        files.push(FileAst {
            rel_path,
            imports,
            items: parsed.items,
        });
    }

    Ok(ModUnit {
        id: mod_id.to_string(),
        canon_id: canonical_mod_id(manifest, mod_id),
        files,
        structs,
        consts,
        fns,
        statics,
        externs,
    })
}

fn load_module_graph(
    snapshot: &BTreeMap<String, Vec<u8>>,
    manifest: &Manifest,
    entry_mod: &str,
) -> Result<(BTreeMap<String, ModUnit>, Vec<String>), ProjErr> {
    let mut mods: BTreeMap<String, ModUnit> = BTreeMap::new();
    let mut state: BTreeMap<String, u8> = BTreeMap::new(); // 1=visiting, 2=done
    let mut order: Vec<String> = Vec::new();

    fn dfs(
        snapshot: &BTreeMap<String, Vec<u8>>,
        manifest: &Manifest,
        mod_id: &str,
        mods: &mut BTreeMap<String, ModUnit>,
        state: &mut BTreeMap<String, u8>,
        order: &mut Vec<String>,
    ) -> Result<(), ProjErr> {
        match state.get(mod_id).copied().unwrap_or(0) {
            2 => return Ok(()),
            1 => {
                return Err(ProjErr::err(
                    "CYCLE",
                    format!("import cycle involving module '{}'", mod_id),
                ));
            }
            _ => {}
        }
        state.insert(mod_id.to_string(), 1);
        let unit = load_module(snapshot, manifest, mod_id)?;
        let mut deps: BTreeSet<String> = BTreeSet::new();
        for f in &unit.files {
            for imp in &f.imports {
                deps.insert(imp.clone());
            }
        }
        mods.insert(mod_id.to_string(), unit);
        for d in deps {
            dfs(snapshot, manifest, &d, mods, state, order)?;
        }
        state.insert(mod_id.to_string(), 2);
        order.push(mod_id.to_string());
        Ok(())
    }

    dfs(snapshot, manifest, entry_mod, &mut mods, &mut state, &mut order)?;
    Ok((mods, order))
}

// ---------------------------------------------------------------------------
// Mangled ELF naming
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct CanonicalModId {
    pub(crate) pkg: String,
    pub(crate) segments: Vec<String>,
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

fn encode_len_hex(s: &str) -> String {
    format!("{}x{}", s.len(), hex_lower(s.as_bytes()))
}

impl CanonicalModId {
    pub(crate) fn encode(&self) -> String {
        let mut out = format!("c{}_p{}", self.segments.len(), encode_len_hex(&self.pkg));
        for seg in &self.segments {
            out.push('_');
            out.push_str(&encode_len_hex(seg));
        }
        out
    }
}

fn canonical_mod_id(manifest: &Manifest, mod_id: &str) -> CanonicalModId {
    for (dname, _) in &manifest.deps {
        if mod_id == dname {
            return CanonicalModId {
                pkg: format!("dep:{}", dname),
                segments: Vec::new(),
            };
        }
        if let Some(sub) = mod_id.strip_prefix(&format!("{}.", dname)) {
            return CanonicalModId {
                pkg: format!("dep:{}", dname),
                segments: sub.split('.').map(String::from).collect(),
            };
        }
    }
    CanonicalModId {
        pkg: String::from("root"),
        segments: mod_id.split('.').map(String::from).collect(),
    }
}

pub(crate) fn mangle_fn(cid: &CanonicalModId, fn_name: &str) -> String {
    format!("__laras_fn__{}__{}", cid.encode(), encode_len_hex(fn_name))
}

fn mangle_static(cid: &CanonicalModId, name: &str) -> String {
    format!("__laras_st__{}__{}", cid.encode(), encode_len_hex(name))
}

// ---------------------------------------------------------------------------
// Type representation & layout for v0.4 cross-module checking & lowering
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
enum PType {
    Scalar(ScalarType),
    Ptr { is_mut: bool, inner: Box<PType> },
    Struct { mod_id: CanonicalModId, name: String },
}

fn find_mod_by_canon<'a>(
    mods: &'a BTreeMap<String, ModUnit>,
    cid: &CanonicalModId,
) -> Option<&'a ModUnit> {
    mods.values().find(|m| &m.canon_id == cid)
}

impl PType {
    fn is_one_word_abi(&self) -> bool {
        match self {
            PType::Scalar(s) => matches!(s, ScalarType::U64 | ScalarType::I64),
            PType::Ptr { .. } => true,
            PType::Struct { .. } => false,
        }
    }
    fn as_scalar(&self) -> Option<ScalarType> {
        match self {
            PType::Scalar(s) => Some(*s),
            _ => None,
        }
    }
    fn byte_size(&self, mods: &BTreeMap<String, ModUnit>) -> usize {
        match self {
            PType::Scalar(ScalarType::U8 | ScalarType::I8 | ScalarType::Bool) => 1,
            PType::Scalar(ScalarType::U16 | ScalarType::I16) => 2,
            PType::Scalar(ScalarType::U32 | ScalarType::I32) => 4,
            PType::Scalar(ScalarType::U64 | ScalarType::I64) => 8,
            PType::Scalar(ScalarType::Void) => 0,
            PType::Ptr { .. } => 8,
            PType::Struct { mod_id, name } => {
                if let Some(m) = find_mod_by_canon(mods, mod_id) {
                    if let Some((sd, fidx)) = m.structs.get(name) {
                        let mut off = 0usize;
                        for (_, fty) in &sd.fields {
                            if let Ok(pt) = resolve_type(mods, &m.id, *fidx, fty) {
                                let sz = pt.byte_size(mods);
                                let align = pt.byte_align(mods);
                                if align > 1 {
                                    off = (off + align - 1) & !(align - 1);
                                }
                                off += sz;
                            }
                        }
                        let align = self.byte_align(mods);
                        if align > 1 {
                            off = (off + align - 1) & !(align - 1);
                        }
                        return off;
                    }
                }
                0
            }
        }
    }
    fn byte_align(&self, mods: &BTreeMap<String, ModUnit>) -> usize {
        match self {
            PType::Scalar(ScalarType::U8 | ScalarType::I8 | ScalarType::Bool) => 1,
            PType::Scalar(ScalarType::U16 | ScalarType::I16) => 2,
            PType::Scalar(ScalarType::U32 | ScalarType::I32) => 4,
            PType::Scalar(ScalarType::U64 | ScalarType::I64) => 8,
            PType::Scalar(ScalarType::Void) => 1,
            PType::Ptr { .. } => 8,
            PType::Struct { mod_id, name } => {
                if let Some(m) = find_mod_by_canon(mods, mod_id) {
                    if let Some((sd, fidx)) = m.structs.get(name) {
                        return sd
                            .fields
                            .iter()
                            .filter_map(|(_, fty)| resolve_type(mods, &m.id, *fidx, fty).ok())
                            .map(|pt| pt.byte_align(mods))
                            .max()
                            .unwrap_or(1);
                    }
                }
                1
            }
        }
    }
}

fn struct_field_offset(
    mods: &BTreeMap<String, ModUnit>,
    mod_id: &CanonicalModId,
    name: &str,
    field: &str,
) -> Option<(u32, PType)> {
    let m = find_mod_by_canon(mods, mod_id)?;
    let (sd, fidx) = m.structs.get(name)?;
    let mut off = 0usize;
    for (fname, fty) in &sd.fields {
        let pt = resolve_type(mods, &m.id, *fidx, fty).ok()?;
        let align = pt.byte_align(mods);
        if align > 1 {
            off = (off + align - 1) & !(align - 1);
        }
        if fname == field {
            return Some((off as u32, pt));
        }
        off += pt.byte_size(mods);
    }
    None
}

fn resolve_type(
    mods: &BTreeMap<String, ModUnit>,
    cur_mod: &str,
    file_idx: usize,
    ty: &Type,
) -> Result<PType, ProjErr> {
    match ty {
        Type::Scalar(s) => Ok(PType::Scalar(*s)),
        Type::Ptr { is_mut, inner } => Ok(PType::Ptr {
            is_mut: *is_mut,
            inner: Box::new(resolve_type(mods, cur_mod, file_idx, inner)?),
        }),
        Type::Named(full) => {
            if let Some((tmod, tname)) = full.rsplit_once('.') {
                if !mods[cur_mod].files[file_idx].imports.contains(tmod) {
                    return Err(ProjErr::err(
                        "IMPORT",
                        format!("module '{}' not imported in '{}'", tmod, mods[cur_mod].files[file_idx].rel_path),
                    ));
                }
                let target = mods
                    .get(tmod)
                    .ok_or_else(|| ProjErr::err("MODULE", format!("unknown module '{}'", tmod)))?;
                let (sd, _) = target
                    .structs
                    .get(tname)
                    .ok_or_else(|| ProjErr::err("NAME", format!("unknown struct '{}.{}'", tmod, tname)))?;
                if !sd.is_pub {
                    return Err(ProjErr::err(
                        "VISIBILITY",
                        format!("struct '{}.{}' is private", tmod, tname),
                    ));
                }
                Ok(PType::Struct {
                    mod_id: target.canon_id.clone(),
                    name: tname.to_string(),
                })
            } else {
                let target = &mods[cur_mod];
                if target.structs.contains_key(full) {
                    Ok(PType::Struct {
                        mod_id: target.canon_id.clone(),
                        name: full.clone(),
                    })
                } else {
                    Err(ProjErr::err("NAME", format!("unknown type '{}'", full)))
                }
            }
        }
        other => Err(ProjErr::err(
            "TYPE",
            format!("unsupported type '{}' in v0.4 project mode", other.to_str_repr()),
        )),
    }
}

// ---------------------------------------------------------------------------
// Static Initializer Evaluator (pure checked scalar subset, no calls)
// ---------------------------------------------------------------------------

use laras_semantic::borrow::{
    check_borrow_cfg, BorrowCfg, BorrowCfgNode, CallArgLoan, EscapeRef, Loan, LoanCopy,
};
use laras_semantic::types::{
    can_widen, common_type, eval_cast, eval_checked_bin, eval_shift, in_range, is_int_type,
    TrapReason, Val,
};

const MAX_CONST_DEPTH: usize = 64;
const MAX_CONST_STEPS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ConstVal {
    Int(ScalarType, i128),
    Bool(bool),
}

impl ConstVal {
    fn scalar_ty(self) -> ScalarType {
        match self {
            ConstVal::Int(ty, _) => ty,
            ConstVal::Bool(_) => ScalarType::Bool,
        }
    }

    fn to_le_bytes(self, target_ty: ScalarType) -> Result<Vec<u8>, ProjErr> {
        match (self, target_ty) {
            (ConstVal::Bool(b), ScalarType::Bool) => Ok(vec![u8::from(b)]),
            (ConstVal::Int(_, v), ty) if is_int_type(ty) => {
                if !in_range(ty, v) {
                    return Err(ProjErr::err(
                        "CONST",
                        format!("constant value {} out of range for {:?}", v, ty),
                    ));
                }
                let bytes = match ty {
                    ScalarType::U8 => (v as u8).to_le_bytes().to_vec(),
                    ScalarType::I8 => (v as i8).to_le_bytes().to_vec(),
                    ScalarType::U16 => (v as u16).to_le_bytes().to_vec(),
                    ScalarType::I16 => (v as i16).to_le_bytes().to_vec(),
                    ScalarType::U32 => (v as u32).to_le_bytes().to_vec(),
                    ScalarType::I32 => (v as i32).to_le_bytes().to_vec(),
                    ScalarType::U64 => (v as u64).to_le_bytes().to_vec(),
                    ScalarType::I64 => (v as i64).to_le_bytes().to_vec(),
                    _ => {
                        return Err(ProjErr::err("CONST", "unsupported scalar static layout"));
                    }
                };
                Ok(bytes)
            }
            _ => Err(ProjErr::err("TYPE", "constant value type does not match static type")),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum EvalState {
    Active,
    Done(ConstVal),
}

fn const_trap_err(trap: TrapReason, ty: ScalarType) -> ProjErr {
    match trap {
        TrapReason::DivByZero => ProjErr::err("CONST", "division or remainder by zero"),
        TrapReason::Overflow => {
            ProjErr::err("CONST", format!("checked arithmetic overflow for {:?}", ty))
        }
        TrapReason::ShiftOutOfRange => ProjErr::err("CONST", "shift count out of range"),
        TrapReason::ConvOverflow => {
            ProjErr::err("CONST", format!("conversion overflow for {:?}", ty))
        }
        other => ProjErr::err("CONST", format!("constant trap {}", other.as_str())),
    }
}

fn val_to_const_val(v: Val) -> Result<ConstVal, ProjErr> {
    match v {
        Val::Int(ty, n) => Ok(ConstVal::Int(ty, n)),
        Val::Bool(b) => Ok(ConstVal::Bool(b)),
        Val::Void => Err(ProjErr::err("TYPE", "void value in constant expression")),
    }
}

fn is_contextual_int_lit(e: &Expr) -> bool {
    match e {
        Expr::IntLit(_) => true,
        Expr::UnOp(UnOp::Neg, inner) => matches!(inner.as_ref(), Expr::IntLit(_)),
        _ => false,
    }
}

fn is_unsigned(ty: ScalarType) -> bool {
    matches!(
        ty,
        ScalarType::U8 | ScalarType::U16 | ScalarType::U32 | ScalarType::U64
    )
}

fn mask_for_unsigned(ty: ScalarType) -> u128 {
    match ty {
        ScalarType::U8 => 0xff,
        ScalarType::U16 => 0xffff,
        ScalarType::U32 => 0xffff_ffff,
        ScalarType::U64 => 0xffff_ffff_ffff_ffff,
        _ => 0,
    }
}

struct ConstEval<'a> {
    mods: &'a BTreeMap<String, ModUnit>,
    states: BTreeMap<(CanonicalModId, String), EvalState>,
    steps: usize,
}

impl<'a> ConstEval<'a> {
    fn new(mods: &'a BTreeMap<String, ModUnit>) -> Self {
        Self {
            mods,
            states: BTreeMap::new(),
            steps: 0,
        }
    }

    fn tick(&mut self) -> Result<(), ProjErr> {
        self.steps += 1;
        if self.steps > MAX_CONST_STEPS {
            return Err(ProjErr::err(
                "CONST",
                "constant evaluation step limit exceeded",
            ));
        }
        Ok(())
    }

    fn check_compat(&self, val: ConstVal, expected: Option<ScalarType>) -> Result<ConstVal, ProjErr> {
        let Some(exp) = expected else {
            return Ok(val);
        };
        match (val, exp) {
            (ConstVal::Bool(b), ScalarType::Bool) => Ok(ConstVal::Bool(b)),
            (ConstVal::Bool(_), _) => Err(ProjErr::err(
                "TYPE",
                format!("bool constant cannot initialize {:?}", exp),
            )),
            (ConstVal::Int(_, _), ScalarType::Bool) => Err(ProjErr::err(
                "TYPE",
                "integer constant cannot initialize bool",
            )),
            (ConstVal::Int(src, v), dst) if is_int_type(dst) => {
                if src == dst {
                    if in_range(dst, v) {
                        Ok(ConstVal::Int(dst, v))
                    } else {
                        Err(ProjErr::err(
                            "CONST",
                            format!("value {} out of range for {:?}", v, dst),
                        ))
                    }
                } else if can_widen(src, dst) && in_range(dst, v) {
                    Ok(ConstVal::Int(dst, v))
                } else {
                    Err(ProjErr::err(
                        "TYPE",
                        format!("incompatible constant type {:?} for expected {:?}", src, dst),
                    ))
                }
            }
            _ => Err(ProjErr::err(
                "TYPE",
                format!("unsupported constant target type {:?}", exp),
            )),
        }
    }

    fn eval_const_decl(
        &mut self,
        mod_id: &str,
        name: &str,
        depth: usize,
    ) -> Result<ConstVal, ProjErr> {
        if depth > MAX_CONST_DEPTH {
            return Err(ProjErr::err(
                "CONST",
                "constant evaluation depth limit exceeded",
            ));
        }
        let m = self
            .mods
            .get(mod_id)
            .ok_or_else(|| ProjErr::err("MODULE", format!("unknown module '{}'", mod_id)))?;
        let (decl, fidx) = m
            .consts
            .get(name)
            .ok_or_else(|| ProjErr::err("CONST", format!("undefined constant '{}'", name)))?;
        let key = (m.canon_id.clone(), name.to_string());
        match self.states.get(&key).copied() {
            Some(EvalState::Done(v)) => return Ok(v),
            Some(EvalState::Active) => {
                return Err(ProjErr::err(
                    "CONST",
                    format!("cyclic constant '{}.{}'", mod_id, name),
                ));
            }
            None => {}
        }
        let expected = match &decl.ty {
            Some(t) => Some(t.as_scalar().ok_or_else(|| {
                ProjErr::err("TYPE", format!("non-scalar constant '{}' unsupported", name))
            })?),
            None => None,
        };
        if expected == Some(ScalarType::Void) {
            return Err(ProjErr::err(
                "TYPE",
                format!("constant '{}' cannot have type void", name),
            ));
        }
        self.states.insert(key.clone(), EvalState::Active);
        let res = self.eval_const_expr(mod_id, *fidx, &decl.val, expected, depth + 1);
        match res {
            Ok(v) => {
                let checked = match self.check_compat(v, expected) {
                    Ok(cv) => cv,
                    Err(e) => {
                        self.states.remove(&key);
                        return Err(e);
                    }
                };
                self.states.insert(key, EvalState::Done(checked));
                Ok(checked)
            }
            Err(e) => {
                self.states.remove(&key);
                Err(e)
            }
        }
    }

    fn eval_const_expr(
        &mut self,
        mod_id: &str,
        file_idx: usize,
        e: &Expr,
        expected: Option<ScalarType>,
        depth: usize,
    ) -> Result<ConstVal, ProjErr> {
        self.tick()?;
        if depth > MAX_CONST_DEPTH {
            return Err(ProjErr::err(
                "CONST",
                "constant evaluation depth limit exceeded",
            ));
        }
        match e {
            Expr::IntLit(n) => {
                if expected == Some(ScalarType::Bool) {
                    return Err(ProjErr::err(
                        "TYPE",
                        "integer literal cannot initialize bool constant",
                    ));
                }
                if *n > i128::MAX as u128 {
                    return Err(ProjErr::err("CONST", "integer literal exceeds i128 range"));
                }
                let ty = expected.unwrap_or(ScalarType::U64);
                let v = *n as i128;
                if !in_range(ty, v) {
                    return Err(ProjErr::err(
                        "CONST",
                        format!("integer literal {} out of range for {:?}", v, ty),
                    ));
                }
                Ok(ConstVal::Int(ty, v))
            }
            Expr::BoolLit(b) => {
                if let Some(exp) = expected {
                    if exp != ScalarType::Bool {
                        return Err(ProjErr::err(
                            "TYPE",
                            format!("bool literal cannot initialize {:?}", exp),
                        ));
                    }
                }
                Ok(ConstVal::Bool(*b))
            }
            Expr::Var(name) => {
                let m = self
                    .mods
                    .get(mod_id)
                    .ok_or_else(|| ProjErr::err("MODULE", format!("unknown module '{}'", mod_id)))?;
                if m.consts.contains_key(name) {
                    return self.eval_const_decl(mod_id, name, depth + 1);
                }
                if m.statics.contains_key(name) {
                    return Err(ProjErr::err(
                        "CONST",
                        format!("cannot reference static '{}' in constant initializer", name),
                    ));
                }
                Err(ProjErr::err(
                    "CONST",
                    format!("undefined constant '{}'", name),
                ))
            }
            Expr::UnOp(UnOp::Neg, inner) => {
                if expected == Some(ScalarType::Bool) {
                    return Err(ProjErr::err("TYPE", "cannot negate bool constant"));
                }
                let val = if let Expr::IntLit(n) = inner.as_ref() {
                    if *n > i128::MAX as u128 {
                        return Err(ProjErr::err("CONST", "integer literal exceeds i128 range"));
                    }
                    let ty = expected.unwrap_or(ScalarType::I64);
                    let neg = -(*n as i128);
                    if !in_range(ty, neg) {
                        return Err(ProjErr::err(
                            "CONST",
                            format!("negated literal {} out of range for {:?}", neg, ty),
                        ));
                    }
                    ConstVal::Int(ty, neg)
                } else {
                    let iv = self.eval_const_expr(mod_id, file_idx, inner, expected, depth + 1)?;
                    let ConstVal::Int(ty, v) = iv else {
                        return Err(ProjErr::err("TYPE", "cannot negate bool constant"));
                    };
                    return eval_checked_bin(ty, BinOp::Sub, 0, v)
                        .map_err(|t| const_trap_err(t, ty))
                        .and_then(val_to_const_val);
                };
                self.check_compat(val, expected)
            }
            Expr::UnOp(UnOp::LogNot, inner) => {
                if let Some(exp) = expected {
                    if exp != ScalarType::Bool {
                        return Err(ProjErr::err("TYPE", "logical not produces bool"));
                    }
                }
                let iv = self.eval_const_expr(
                    mod_id,
                    file_idx,
                    inner,
                    Some(ScalarType::Bool),
                    depth + 1,
                )?;
                let ConstVal::Bool(b) = iv else {
                    return Err(ProjErr::err("TYPE", "logical not expects bool operand"));
                };
                Ok(ConstVal::Bool(!b))
            }
            Expr::UnOp(UnOp::BitNot, inner) => {
                if expected == Some(ScalarType::Bool) {
                    return Err(ProjErr::err("TYPE", "bitwise not expects integer"));
                }
                let iv = self.eval_const_expr(mod_id, file_idx, inner, expected, depth + 1)?;
                let ConstVal::Int(ty, v) = iv else {
                    return Err(ProjErr::err("TYPE", "bitwise not expects integer operand"));
                };
                let res = if is_unsigned(ty) {
                    ((!(v as u128)) & mask_for_unsigned(ty)) as i128
                } else {
                    !v
                };
                if !in_range(ty, res) {
                    return Err(ProjErr::err("CONST", "bitwise not out of range"));
                }
                Ok(ConstVal::Int(ty, res))
            }
            Expr::BinOp(op, l, r) => match op {
                BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem
                | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor => {
                    if expected == Some(ScalarType::Bool) {
                        return Err(ProjErr::err(
                            "TYPE",
                            "arithmetic/bitwise expression cannot initialize bool",
                        ));
                    }
                    let (lv, rv) = if !is_contextual_int_lit(l) && is_contextual_int_lit(r) {
                        let lv = self.eval_const_expr(mod_id, file_idx, l, expected, depth + 1)?;
                        let r_exp = match lv {
                            ConstVal::Int(lt, _) => Some(lt),
                            _ => expected,
                        };
                        let rv = self.eval_const_expr(mod_id, file_idx, r, r_exp, depth + 1)?;
                        (lv, rv)
                    } else if is_contextual_int_lit(l) && !is_contextual_int_lit(r) {
                        let rv = self.eval_const_expr(mod_id, file_idx, r, expected, depth + 1)?;
                        let l_exp = match rv {
                            ConstVal::Int(rt, _) => Some(rt),
                            _ => expected,
                        };
                        let lv = self.eval_const_expr(mod_id, file_idx, l, l_exp, depth + 1)?;
                        (lv, rv)
                    } else {
                        let lv = self.eval_const_expr(mod_id, file_idx, l, expected, depth + 1)?;
                        let rv = self.eval_const_expr(mod_id, file_idx, r, expected, depth + 1)?;
                        (lv, rv)
                    };
                    let (ConstVal::Int(lt, a), ConstVal::Int(rt, b)) = (lv, rv) else {
                        return Err(ProjErr::err(
                            "TYPE",
                            "arithmetic/bitwise constant expects integer operands",
                        ));
                    };
                    let ty = common_type(lt, rt)
                        .ok_or_else(|| ProjErr::err("TYPE", "incompatible operand types"))?;
                    eval_checked_bin(ty, *op, a, b)
                        .map_err(|t| const_trap_err(t, ty))
                        .and_then(val_to_const_val)
                }
                BinOp::Shl | BinOp::Shr => {
                    if expected == Some(ScalarType::Bool) {
                        return Err(ProjErr::err("TYPE", "shift expression expects integer"));
                    }
                    let lv = self.eval_const_expr(mod_id, file_idx, l, expected, depth + 1)?;
                    let rv = self.eval_const_expr(mod_id, file_idx, r, None, depth + 1)?;
                    let (ConstVal::Int(ty, a), ConstVal::Int(_, k)) = (lv, rv) else {
                        return Err(ProjErr::err("TYPE", "shift constant expects integer operands"));
                    };
                    eval_shift(ty, matches!(op, BinOp::Shl), a, k)
                        .map_err(|t| const_trap_err(t, ty))
                        .and_then(val_to_const_val)
                }
                BinOp::And | BinOp::Or => {
                    if let Some(exp) = expected {
                        if exp != ScalarType::Bool {
                            return Err(ProjErr::err("TYPE", "logical op produces bool"));
                        }
                    }
                    let lv = self.eval_const_expr(
                        mod_id,
                        file_idx,
                        l,
                        Some(ScalarType::Bool),
                        depth + 1,
                    )?;
                    let rv = self.eval_const_expr(
                        mod_id,
                        file_idx,
                        r,
                        Some(ScalarType::Bool),
                        depth + 1,
                    )?;
                    let (ConstVal::Bool(a), ConstVal::Bool(b)) = (lv, rv) else {
                        return Err(ProjErr::err("TYPE", "logical op expects bool operands"));
                    };
                    Ok(ConstVal::Bool(if matches!(op, BinOp::And) {
                        a && b
                    } else {
                        a || b
                    }))
                }
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                    if let Some(exp) = expected {
                        if exp != ScalarType::Bool {
                            return Err(ProjErr::err("TYPE", "comparison produces bool"));
                        }
                    }
                    let lv = self.eval_const_expr(mod_id, file_idx, l, None, depth + 1)?;
                    let rv = self.eval_const_expr(mod_id, file_idx, r, None, depth + 1)?;
                    let b = match (lv, rv) {
                        (ConstVal::Bool(a), ConstVal::Bool(b))
                            if matches!(op, BinOp::Eq | BinOp::Ne) =>
                        {
                            if matches!(op, BinOp::Eq) { a == b } else { a != b }
                        }
                        (ConstVal::Int(lt, a), ConstVal::Int(rt, b)) => {
                            if common_type(lt, rt).is_none() {
                                return Err(ProjErr::err(
                                    "TYPE",
                                    "incompatible comparison operand types",
                                ));
                            }
                            match op {
                                BinOp::Eq => a == b,
                                BinOp::Ne => a != b,
                                BinOp::Lt => a < b,
                                BinOp::Le => a <= b,
                                BinOp::Gt => a > b,
                                BinOp::Ge => a >= b,
                                _ => unreachable!(),
                            }
                        }
                        _ => {
                            return Err(ProjErr::err(
                                "TYPE",
                                "incompatible comparison operand types",
                            ));
                        }
                    };
                    Ok(ConstVal::Bool(b))
                }
            },
            Expr::Cast(inner, dst) => {
                let iv = self.eval_const_expr(mod_id, file_idx, inner, None, depth + 1)?;
                let v = match iv {
                    ConstVal::Int(ty, n) => Val::Int(ty, n),
                    ConstVal::Bool(b) => Val::Bool(b),
                };
                eval_cast(*dst, v)
                    .map_err(|t| const_trap_err(t, *dst))
                    .and_then(val_to_const_val)
            }
            Expr::Call(_, _) => Err(ProjErr::err(
                "CONST",
                "function calls are forbidden in static initializers",
            )),
            _ => Err(ProjErr::err(
                "CONST",
                "unsupported expression in static initializer",
            )),
        }
    }
}

// ---------------------------------------------------------------------------
// Cross-Module Semantic Checking
// ---------------------------------------------------------------------------

struct FnSigInfo {
    params: Vec<PType>,
    ret: PType,
    is_pub: bool,
    is_extern: bool,
    elf_sym: String,
}

#[derive(Clone, Debug)]
struct LocalInfo {
    ty: PType,
    is_mut: bool,
    init: bool,
    /// `Some((root_local_name, is_mut_loan))` when this local holds a pointer
    /// borrowed from a local variable of the current function.
    loan_origin: Option<(String, bool)>,
}

struct ExprCheck {
    ty: PType,
    loan_origin: Option<(String, bool)>,
}

impl ExprCheck {
    fn plain(ty: PType) -> Self {
        Self {
            ty,
            loan_origin: None,
        }
    }
    fn loan(ty: PType, root: String, is_mut: bool) -> Self {
        Self {
            ty,
            loan_origin: Some((root, is_mut)),
        }
    }
}

fn int_lit_value(expr: &Expr) -> Option<i128> {
    match expr {
        Expr::IntLit(n) if *n <= i128::MAX as u128 => Some(*n as i128),
        Expr::UnOp(UnOp::Neg, inner) => match inner.as_ref() {
            Expr::IntLit(n) if *n <= i128::MAX as u128 => Some(-(*n as i128)),
            _ => None,
        },
        _ => None,
    }
}

fn types_compatible(got: &PType, expected: &PType, expr: Option<&Expr>) -> bool {
    if got == expected {
        return true;
    }
    match (got, expected) {
        (PType::Scalar(ScalarType::Bool), PType::Scalar(dst)) if *dst != ScalarType::Bool => false,
        (PType::Scalar(src), PType::Scalar(ScalarType::Bool)) if *src != ScalarType::Bool => false,
        (PType::Scalar(src), PType::Scalar(dst)) => {
            if can_widen(*src, *dst) {
                return true;
            }
            if is_int_type(*dst) {
                if let Some(e) = expr {
                    if let Some(v) = int_lit_value(e) {
                        return in_range(*dst, v);
                    }
                }
            }
            false
        }
        (
            PType::Ptr {
                is_mut: true,
                inner: a,
            },
            PType::Ptr {
                is_mut: false,
                inner: b,
            },
        ) => a == b,
        _ => false,
    }
}

struct ProjectChecked {
    const_vals: BTreeMap<(CanonicalModId, String), ConstVal>,
    static_vals: BTreeMap<(CanonicalModId, String), ConstVal>,
    entry_sym: String,
    is_raw_entry: bool,
}

fn check_project_semantics(
    manifest: &Manifest,
    mods: &BTreeMap<String, ModUnit>,
    order: &[String],
) -> Result<ProjectChecked, ProjErr> {
    let mut export_syms: BTreeMap<String, String> = BTreeMap::new();
    let mut const_vals: BTreeMap<(CanonicalModId, String), ConstVal> = BTreeMap::new();
    let mut static_vals: BTreeMap<(CanonicalModId, String), ConstVal> = BTreeMap::new();
    let mut const_eval = ConstEval::new(mods);

    // 1. Validate exports, extern ABIs, ALL const declarations (including unused),
    //    and all static initializers across all reachable modules.
    for mod_id in order {
        let m = &mods[mod_id];
        for (ex_name, (ex, fidx)) in &m.externs {
            if ex.abi != "sysv64" {
                return Err(ProjErr::err(
                    "ABI",
                    format!("unsupported extern ABI '{}' on '{}'", ex.abi, ex_name),
                ));
            }
            if ex.params.len() > 6 {
                return Err(ProjErr::err(
                    "ABI",
                    format!("extern fn '{}' has {} params (max 6)", ex_name, ex.params.len()),
                ));
            }
            let rty = resolve_type(mods, mod_id, *fidx, &ex.ret_ty)?;
            if !matches!(rty, PType::Scalar(ScalarType::Void)) && !rty.is_one_word_abi() {
                return Err(ProjErr::err(
                    "ABI",
                    format!("unsupported extern return type on '{}'", ex_name),
                ));
            }
            for p in &ex.params {
                let pty = resolve_type(mods, mod_id, *fidx, &p.ty)?;
                if !pty.is_one_word_abi() {
                    return Err(ProjErr::err(
                        "ABI",
                        format!("unsupported extern param type on '{}'", ex_name),
                    ));
                }
            }
        }
        for (fn_name, (fd, _)) in &m.fns {
            if let Some(ref sym) = fd.export_sym {
                if fd.params.len() > 6 {
                    return Err(ProjErr::err(
                        "ABI",
                        format!("export fn '{}' has {} params (max 6)", fn_name, fd.params.len()),
                    ));
                }
                if let Some(prev) = export_syms.insert(sym.clone(), format!("{}.{}", mod_id, fn_name)) {
                    return Err(ProjErr::err(
                        "SYMBOL",
                        format!("duplicate export symbol '{}' ({} and {}.{})", sym, prev, mod_id, fn_name),
                    ));
                }
            }
        }
        for cname in m.consts.keys() {
            let val = const_eval.eval_const_decl(mod_id, cname, 0)?;
            const_vals.insert((m.canon_id.clone(), cname.clone()), val);
        }
        for (st_name, (st, fidx)) in &m.statics {
            let st_ty = st.ty.as_scalar().ok_or_else(|| {
                ProjErr::err("CONST", format!("non-scalar static '{}' unsupported", st_name))
            })?;
            let val = const_eval.eval_const_expr(mod_id, *fidx, &st.init, Some(st_ty), 0)?;
            let val = const_eval.check_compat(val, Some(st_ty))?;
            // Verify materialization fits exact target scalar layout before lowering.
            let _ = val.to_le_bytes(st_ty)?;
            static_vals.insert((m.canon_id.clone(), st_name.clone()), val);
        }
    }

    // 2. Validate entry point contract.
    let (entry_sym, is_raw_entry) = if manifest.kind == "lib" {
        (String::new(), false)
    } else if let Some(rest) = manifest.entry.strip_prefix("raw:") {
        let (emod, efn) = rest
            .rsplit_once('.')
            .ok_or_else(|| ProjErr::err("ENTRY", format!("invalid raw entry '{}'", rest)))?;
        let m = mods
            .get(emod)
            .ok_or_else(|| ProjErr::err("ENTRY", format!("entry module '{}' missing", emod)))?;
        let (fd, _) = m
            .fns
            .get(efn)
            .ok_or_else(|| ProjErr::err("ENTRY", format!("raw entry fn '{}' missing", rest)))?;
        if !fd.is_raw || !fd.params.is_empty() {
            return Err(ProjErr::err(
                "ENTRY",
                format!("raw entry '{}' must be `raw fn {}() -> void`", rest, efn),
            ));
        }
        if fd.ret_ty.as_ref().and_then(|t| t.as_scalar()) != Some(ScalarType::Void) {
            return Err(ProjErr::err(
                "ENTRY",
                format!("raw entry '{}' must return void", rest),
            ));
        }
        (String::from("_start"), true)
    } else {
        let (emod, efn) = manifest
            .entry
            .rsplit_once('.')
            .ok_or_else(|| ProjErr::err("ENTRY", format!("invalid entry '{}'", manifest.entry)))?;
        let m = mods
            .get(emod)
            .ok_or_else(|| ProjErr::err("ENTRY", format!("entry module '{}' missing", emod)))?;
        let (fd, _) = m
            .fns
            .get(efn)
            .ok_or_else(|| ProjErr::err("ENTRY", format!("entry fn '{}' missing", manifest.entry)))?;
        if !fd.is_pub
            || !fd.params.is_empty()
            || fd.ret_ty.as_ref().and_then(|t| t.as_scalar()) != Some(ScalarType::U64)
        {
            return Err(ProjErr::err(
                "ENTRY",
                format!(
                    "entry '{}' must be `pub fn {}() -> u64`",
                    manifest.entry, efn
                ),
            ));
        }
        (mangle_fn(&m.canon_id, efn), false)
    };

    // 3. Build function signature index and check every body in every reachable module.
    let mut sigs: BTreeMap<(String, String), FnSigInfo> = BTreeMap::new();
    for mod_id in order {
        let m = &mods[mod_id];
        for (fname, (fd, fidx)) in &m.fns {
            let mut params = Vec::new();
            for p in &fd.params {
                params.push(resolve_type(mods, mod_id, *fidx, &p.ty)?);
            }
            let ret = match &fd.ret_ty {
                Some(t) => resolve_type(mods, mod_id, *fidx, t)?,
                None => PType::Scalar(ScalarType::Void),
            };
            let elf_sym = if is_raw_entry && manifest.entry == format!("raw:{}.{}", mod_id, fname) {
                String::from("_start")
            } else if let Some(ref ex_sym) = fd.export_sym {
                ex_sym.clone()
            } else {
                mangle_fn(&m.canon_id, fname)
            };
            sigs.insert(
                (mod_id.clone(), fname.clone()),
                FnSigInfo {
                    params,
                    ret,
                    is_pub: fd.is_pub,
                    is_extern: false,
                    elf_sym,
                },
            );
        }
        for (ename, (ex, fidx)) in &m.externs {
            let mut params = Vec::new();
            for p in &ex.params {
                params.push(resolve_type(mods, mod_id, *fidx, &p.ty)?);
            }
            let ret = resolve_type(mods, mod_id, *fidx, &ex.ret_ty)?;
            sigs.insert(
                (mod_id.clone(), ename.clone()),
                FnSigInfo {
                    params,
                    ret,
                    is_pub: false,
                    is_extern: true,
                    elf_sym: ename.clone(),
                },
            );
        }
    }

    for mod_id in order {
        let m = &mods[mod_id];
        for (fname, (fd, fidx)) in &m.fns {
            let mut locals: BTreeMap<String, LocalInfo> = BTreeMap::new();
            for p in &fd.params {
                let pty = resolve_type(mods, mod_id, *fidx, &p.ty)?;
                locals.insert(
                    p.name.clone(),
                    LocalInfo {
                        ty: pty,
                        is_mut: false,
                        init: true,
                        loan_origin: None,
                    },
                );
            }
            let ret_ty = sigs[&(mod_id.clone(), fname.clone())].ret.clone();
            let definitely_returns = check_block(
                mods,
                &sigs,
                &const_vals,
                mod_id,
                *fidx,
                &fd.body,
                &mut locals,
                &ret_ty,
                false,
                fd.is_raw,
                false,
            )?;
            if ret_ty != PType::Scalar(ScalarType::Void) && !fd.is_raw && !definitely_returns {
                return Err(ProjErr::err(
                    "RETURN",
                    format!("missing return in function '{}.{}'", mod_id, fname),
                ));
            }
            check_project_fn_borrows(mods, mod_id, *fidx, fd)?;
        }
    }

    Ok(ProjectChecked {
        const_vals,
        static_vals,
        entry_sym,
        is_raw_entry,
    })
}

#[allow(clippy::too_many_arguments)]
fn check_expr_ty(
    mods: &BTreeMap<String, ModUnit>,
    sigs: &BTreeMap<(String, String), FnSigInfo>,
    const_vals: &BTreeMap<(CanonicalModId, String), ConstVal>,
    cur_mod: &str,
    file_idx: usize,
    e: &Expr,
    locals: &BTreeMap<String, LocalInfo>,
    in_unsafe: bool,
    is_raw: bool,
) -> Result<ExprCheck, ProjErr> {
    match e {
        Expr::IntLit(_) => Ok(ExprCheck::plain(PType::Scalar(ScalarType::U64))),
        Expr::BoolLit(_) => Ok(ExprCheck::plain(PType::Scalar(ScalarType::Bool))),
        Expr::Var(name) => {
            if let Some(info) = locals.get(name) {
                if !info.init {
                    return Err(ProjErr::err(
                        "UNINIT",
                        format!("use of uninitialized local '{}'", name),
                    ));
                }
                return Ok(ExprCheck {
                    ty: info.ty.clone(),
                    loan_origin: info.loan_origin.clone(),
                });
            }
            let m = &mods[cur_mod];
            if let Some(cv) = const_vals.get(&(m.canon_id.clone(), name.clone())) {
                return Ok(ExprCheck::plain(PType::Scalar(cv.scalar_ty())));
            }
            if let Some((st, _)) = m.statics.get(name) {
                if st.is_mut && !in_unsafe {
                    return Err(ProjErr::err(
                        "UNSAFE",
                        format!("reading static mut '{}' requires unsafe", name),
                    ));
                }
                return Ok(ExprCheck::plain(resolve_type(mods, cur_mod, file_idx, &st.ty)?));
            }
            Err(ProjErr::err("NAME", format!("unknown identifier '{}'", name)))
        }
        Expr::StructLit { name, fields } => {
            let (target_mod, tname) = if let Some((tm, tn)) = name.rsplit_once('.') {
                if !mods[cur_mod].files[file_idx].imports.contains(tm) {
                    return Err(ProjErr::err("IMPORT", format!("module '{}' not imported", tm)));
                }
                let target = mods
                    .get(tm)
                    .ok_or_else(|| ProjErr::err("MODULE", format!("unknown module '{}'", tm)))?;
                let (sd, _) = target
                    .structs
                    .get(tn)
                    .ok_or_else(|| ProjErr::err("NAME", format!("unknown struct '{}'", name)))?;
                if !sd.is_pub {
                    return Err(ProjErr::err("VISIBILITY", format!("struct '{}' is private", name)));
                }
                (target, tn)
            } else {
                if !mods[cur_mod].structs.contains_key(name) {
                    return Err(ProjErr::err("NAME", format!("unknown struct '{}'", name)));
                }
                (&mods[cur_mod], name.as_str())
            };
            let (sd, sfidx) = &target_mod.structs[tname];
            let mut seen_fields: BTreeSet<String> = BTreeSet::new();
            for (fname, fval) in fields {
                if !seen_fields.insert(fname.clone()) {
                    return Err(ProjErr::err(
                        "TYPE",
                        format!("duplicate field '{}' in struct literal '{}'", fname, name),
                    ));
                }
                let (_, fty_ast) = sd
                    .fields
                    .iter()
                    .find(|(n, _)| n == fname)
                    .ok_or_else(|| ProjErr::err("NAME", format!("unknown field '{}'", fname)))?;
                let expected_fty = resolve_type(mods, &target_mod.id, *sfidx, fty_ast)?;
                let fc = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, fval, locals, in_unsafe, is_raw)?;
                if !types_compatible(&fc.ty, &expected_fty, Some(fval)) {
                    return Err(ProjErr::err(
                        "TYPE",
                        format!(
                            "struct field '{}.{}' type mismatch: got {:?}, expected {:?}",
                            name, fname, fc.ty, expected_fty
                        ),
                    ));
                }
            }
            if seen_fields.len() != sd.fields.len() {
                return Err(ProjErr::err(
                    "TYPE",
                    format!("missing field(s) in struct literal '{}'", name),
                ));
            }
            Ok(ExprCheck::plain(PType::Struct {
                mod_id: target_mod.canon_id.clone(),
                name: tname.to_string(),
            }))
        }
        Expr::Field(base, fname) => {
            let bc = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, base, locals, in_unsafe, is_raw)?;
            match bc.ty {
                PType::Struct { mod_id, name } => struct_field_offset(mods, &mod_id, &name, fname)
                    .map(|(_, fty)| ExprCheck::plain(fty))
                    .ok_or_else(|| ProjErr::err("NAME", format!("unknown field '{}'", fname))),
                _ => Err(ProjErr::err("TYPE", "field access on non-struct")),
            }
        }
        Expr::UnOp(UnOp::Neg, inner) => {
            if let Expr::IntLit(n) = inner.as_ref() {
                if *n > i128::MAX as u128 {
                    return Err(ProjErr::err("CONST", "integer literal exceeds i128 range"));
                }
                return Ok(ExprCheck::plain(PType::Scalar(ScalarType::I64)));
            }
            let ic = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, inner, locals, in_unsafe, is_raw)?;
            match ic.ty {
                PType::Scalar(s) if is_int_type(s) => Ok(ExprCheck::plain(ic.ty)),
                _ => Err(ProjErr::err("TYPE", "unary negation requires integer operand")),
            }
        }
        Expr::UnOp(UnOp::BitNot, inner) => {
            let ic = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, inner, locals, in_unsafe, is_raw)?;
            match ic.ty {
                PType::Scalar(s) if is_int_type(s) => Ok(ExprCheck::plain(ic.ty)),
                _ => Err(ProjErr::err("TYPE", "bitwise not requires integer operand")),
            }
        }
        Expr::UnOp(UnOp::LogNot, inner) => {
            let ic = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, inner, locals, in_unsafe, is_raw)?;
            if ic.ty != PType::Scalar(ScalarType::Bool) {
                return Err(ProjErr::err("TYPE", "logical not requires bool operand"));
            }
            Ok(ExprCheck::plain(PType::Scalar(ScalarType::Bool)))
        }
        Expr::BinOp(op, l, r) => {
            let lc = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, l, locals, in_unsafe, is_raw)?;
            let rc = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, r, locals, in_unsafe, is_raw)?;
            match op {
                BinOp::And | BinOp::Or => {
                    if lc.ty != PType::Scalar(ScalarType::Bool)
                        || rc.ty != PType::Scalar(ScalarType::Bool)
                    {
                        return Err(ProjErr::err("TYPE", "logical operator requires bool operands"));
                    }
                    Ok(ExprCheck::plain(PType::Scalar(ScalarType::Bool)))
                }
                BinOp::Eq | BinOp::Ne => {
                    let ok = (lc.ty == PType::Scalar(ScalarType::Bool)
                        && rc.ty == PType::Scalar(ScalarType::Bool))
                        || types_compatible(&rc.ty, &lc.ty, Some(r))
                        || types_compatible(&lc.ty, &rc.ty, Some(l));
                    if !ok {
                        return Err(ProjErr::err(
                            "TYPE",
                            format!("incompatible comparison operands: {:?} and {:?}", lc.ty, rc.ty),
                        ));
                    }
                    Ok(ExprCheck::plain(PType::Scalar(ScalarType::Bool)))
                }
                BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                    let (PType::Scalar(ls), PType::Scalar(rs)) = (&lc.ty, &rc.ty) else {
                        return Err(ProjErr::err("TYPE", "ordering comparison requires integers"));
                    };
                    if !is_int_type(*ls) || !is_int_type(*rs) {
                        return Err(ProjErr::err("TYPE", "ordering comparison requires integers"));
                    }
                    if !types_compatible(&rc.ty, &lc.ty, Some(r))
                        && !types_compatible(&lc.ty, &rc.ty, Some(l))
                        && common_type(*ls, *rs).is_none()
                    {
                        return Err(ProjErr::err(
                            "TYPE",
                            format!("incompatible ordering operands: {:?} and {:?}", ls, rs),
                        ));
                    }
                    Ok(ExprCheck::plain(PType::Scalar(ScalarType::Bool)))
                }
                _ => {
                    let (PType::Scalar(ls), PType::Scalar(rs)) = (&lc.ty, &rc.ty) else {
                        return Err(ProjErr::err("TYPE", "arithmetic/bitwise operator requires integers"));
                    };
                    if !is_int_type(*ls) || !is_int_type(*rs) {
                        return Err(ProjErr::err("TYPE", "arithmetic/bitwise operator requires integers"));
                    }
                    if types_compatible(&rc.ty, &lc.ty, Some(r)) {
                        Ok(ExprCheck::plain(lc.ty))
                    } else if types_compatible(&lc.ty, &rc.ty, Some(l)) {
                        Ok(ExprCheck::plain(rc.ty))
                    } else if let Some(ct) = common_type(*ls, *rs) {
                        Ok(ExprCheck::plain(PType::Scalar(ct)))
                    } else {
                        Err(ProjErr::err(
                            "TYPE",
                            format!("incompatible binary operand types: {:?} and {:?}", ls, rs),
                        ))
                    }
                }
            }
        }
        Expr::Cast(inner, dst) => {
            let _ = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, inner, locals, in_unsafe, is_raw)?;
            Ok(ExprCheck::plain(PType::Scalar(*dst)))
        }
        Expr::Call(segs, args) => {
            if segs.len() == 1 {
                let name = &segs[0];
                if name == "address_of" {
                    if args.len() != 1 {
                        return Err(ProjErr::err("TYPE", "address_of expects 1 argument"));
                    }
                    if let Expr::Var(v) = &args[0] {
                        let info = locals
                            .get(v)
                            .ok_or_else(|| ProjErr::err("NAME", format!("unknown var '{}'", v)))?;
                        if !info.init {
                            return Err(ProjErr::err(
                                "UNINIT",
                                format!("cannot take address of uninitialized local '{}'", v),
                            ));
                        }
                        return Ok(ExprCheck::loan(
                            PType::Ptr {
                                is_mut: info.is_mut,
                                inner: Box::new(info.ty.clone()),
                            },
                            v.clone(),
                            info.is_mut,
                        ));
                    }
                    return Err(ProjErr::err("TYPE", "address_of expects a local place"));
                }
                if name == "load" {
                    if args.len() != 1 {
                        return Err(ProjErr::err("TYPE", "load expects 1 argument"));
                    }
                    let pc = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, &args[0], locals, in_unsafe, is_raw)?;
                    return match pc.ty {
                        PType::Ptr { inner, .. } => Ok(ExprCheck::plain(*inner)),
                        _ => Err(ProjErr::err("TYPE", "load expects a pointer")),
                    };
                }
                if name == "store" {
                    if args.len() != 2 {
                        return Err(ProjErr::err("TYPE", "store expects 2 arguments"));
                    }
                    let pc = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, &args[0], locals, in_unsafe, is_raw)?;
                    let vc = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, &args[1], locals, in_unsafe, is_raw)?;
                    return match pc.ty {
                        PType::Ptr {
                            is_mut: true,
                            inner,
                        } => {
                            if !types_compatible(&vc.ty, &inner, Some(&args[1])) {
                                return Err(ProjErr::err(
                                    "TYPE",
                                    format!(
                                        "store value type mismatch: got {:?}, expected {:?}",
                                        vc.ty, inner
                                    ),
                                ));
                            }
                            if vc.loan_origin.is_some() && pc.loan_origin.is_none() {
                                return Err(ProjErr::err(
                                    "BORROW",
                                    "escaping local loan via store through non-local pointer",
                                ));
                            }
                            Ok(ExprCheck::plain(PType::Scalar(ScalarType::Void)))
                        }
                        PType::Ptr { is_mut: false, .. } => {
                            Err(ProjErr::err("WRITE", "store expects a mutable pointer"))
                        }
                        _ => Err(ProjErr::err("TYPE", "store expects a pointer")),
                    };
                }
                if name == "raw_exit" {
                    if !is_raw {
                        return Err(ProjErr::err("ENTRY", "raw_exit is only allowed inside raw entry"));
                    }
                    if args.len() != 1 {
                        return Err(ProjErr::err("TYPE", "raw_exit expects 1 argument"));
                    }
                    let cc = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, &args[0], locals, in_unsafe, is_raw)?;
                    match cc.ty {
                        PType::Scalar(s) if is_int_type(s) => {}
                        _ => return Err(ProjErr::err("TYPE", "raw_exit expects an integer code")),
                    }
                    return Ok(ExprCheck::plain(PType::Scalar(ScalarType::Void)));
                }
                let sig = sigs
                    .get(&(cur_mod.to_string(), name.clone()))
                    .ok_or_else(|| ProjErr::err("NAME", format!("unknown function '{}'", name)))?;
                check_call_args(mods, sigs, const_vals, cur_mod, file_idx, name, sig, args, locals, in_unsafe, is_raw)?;
                Ok(ExprCheck::plain(sig.ret.clone()))
            } else {
                let target_mod = segs[..segs.len() - 1].join(".");
                let fn_name = &segs[segs.len() - 1];
                if !mods[cur_mod].files[file_idx].imports.contains(&target_mod) {
                    return Err(ProjErr::err(
                        "IMPORT",
                        format!("module '{}' is not imported", target_mod),
                    ));
                }
                let sig = sigs
                    .get(&(target_mod.clone(), fn_name.clone()))
                    .ok_or_else(|| ProjErr::err("NAME", format!("unknown function '{}.{}'", target_mod, fn_name)))?;
                if !sig.is_pub {
                    return Err(ProjErr::err(
                        "VISIBILITY",
                        format!("function '{}.{}' is private", target_mod, fn_name),
                    ));
                }
                check_call_args(mods, sigs, const_vals, cur_mod, file_idx, fn_name, sig, args, locals, in_unsafe, is_raw)?;
                Ok(ExprCheck::plain(sig.ret.clone()))
            }
        }
        _ => Err(ProjErr::err("TYPE", "unsupported expression in v0.4 project mode")),
    }
}

#[allow(clippy::too_many_arguments)]
fn check_call_args(
    mods: &BTreeMap<String, ModUnit>,
    sigs: &BTreeMap<(String, String), FnSigInfo>,
    const_vals: &BTreeMap<(CanonicalModId, String), ConstVal>,
    cur_mod: &str,
    file_idx: usize,
    name: &str,
    sig: &FnSigInfo,
    args: &[Expr],
    locals: &BTreeMap<String, LocalInfo>,
    in_unsafe: bool,
    is_raw: bool,
) -> Result<(), ProjErr> {
    if args.len() != sig.params.len() {
        return Err(ProjErr::err(
            "TYPE",
            format!("call '{}' expected {} args, got {}", name, sig.params.len(), args.len()),
        ));
    }
    for (i, (arg, param_ty)) in args.iter().zip(sig.params.iter()).enumerate() {
        let ac = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, arg, locals, in_unsafe, is_raw)?;
        if !types_compatible(&ac.ty, param_ty, Some(arg)) {
            return Err(ProjErr::err(
                "TYPE",
                format!(
                    "call '{}' arg {} type mismatch: got {:?}, expected {:?}",
                    name, i, ac.ty, param_ty
                ),
            ));
        }
    }
    // Escape and simultaneous call-argument loan conflicts are checked by the
    // shared borrow authority (`laras_semantic::borrow::check_borrow_cfg`).
    Ok(())
}

// ---------------------------------------------------------------------------
// Shared Borrow Checker Adapter for Project Functions
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct BorrowBinding {
    id: usize,
    is_borrow: bool,
    ptr_is_mut: bool,
}

#[derive(Default)]
struct ProjBorrowBuilder {
    next_id: usize,
    scopes: Vec<BTreeMap<String, BorrowBinding>>,
    bindings: BTreeMap<usize, BorrowBinding>,
    param_ids: Vec<usize>,
    nodes: Vec<BorrowCfgNode>,
}

impl ProjBorrowBuilder {
    fn new_binding(&mut self, name: &str, is_borrow: bool, ptr_is_mut: bool) -> BorrowBinding {
        let id = self.next_id;
        self.next_id += 1;
        let b = BorrowBinding {
            id,
            is_borrow,
            ptr_is_mut,
        };
        if let Some(sc) = self.scopes.last_mut() {
            sc.insert(name.to_string(), b);
        }
        self.bindings.insert(id, b);
        b
    }

    fn lookup(&self, name: &str) -> Option<BorrowBinding> {
        for sc in self.scopes.iter().rev() {
            if let Some(b) = sc.get(name) {
                return Some(*b);
            }
        }
        None
    }

    fn push_scope(&mut self) {
        self.scopes.push(BTreeMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn collect_expr(&self, e: &Expr, node: &mut BorrowCfgNode) {
        match e {
            Expr::Var(name) => {
                if let Some(b) = self.lookup(name) {
                    if !node.uses.contains(&b.id) {
                        node.uses.push(b.id);
                    }
                    if !b.is_borrow && !node.owner_reads.contains(&b.id) {
                        node.owner_reads.push(b.id);
                    }
                }
            }
            Expr::UnOp(_, inner) | Expr::Cast(inner, _) | Expr::Field(inner, _) => {
                self.collect_expr(inner, node);
            }
            Expr::BinOp(_, l, r) => {
                self.collect_expr(l, node);
                self.collect_expr(r, node);
            }
            Expr::StructLit { fields, .. } => {
                for (_, fv) in fields {
                    self.collect_expr(fv, node);
                }
            }
            Expr::ArrayLit(elems) => {
                for el in elems {
                    self.collect_expr(el, node);
                }
            }
            Expr::Index(base, idx) => {
                self.collect_expr(base, node);
                self.collect_expr(idx, node);
            }
            Expr::Call(segs, args) => {
                if segs.len() == 1 && segs[0] == "address_of" {
                    if let Some(Expr::Var(v)) = args.first() {
                        if let Some(b) = self.lookup(v) {
                            node.temp_borrows.push((b.id, b.ptr_is_mut));
                        }
                    }
                    return;
                }
                if segs.len() == 1 && segs[0] == "load" {
                    if let Some(arg) = args.first() {
                        self.collect_expr(arg, node);
                    }
                    return;
                }
                if segs.len() == 1 && segs[0] == "store" {
                    if args.len() == 2 {
                        self.collect_expr(&args[0], node);
                        self.collect_expr(&args[1], node);
                        let dst_is_local_holder = matches!(&args[0], Expr::Var(v) if self.lookup(v).is_some_and(|b| !self.param_ids.contains(&b.id)));
                        let dst_is_temp_local = matches!(&args[0], Expr::Call(s, a) if s.len() == 1 && s[0] == "address_of" && matches!(a.first(), Some(Expr::Var(v)) if self.lookup(v).is_some_and(|b| !self.param_ids.contains(&b.id))));
                        if !dst_is_local_holder && !dst_is_temp_local {
                            self.record_escape_expr(&args[1], node);
                        }
                    }
                    return;
                }
                if segs.len() == 1 && segs[0] == "raw_exit" {
                    for a in args {
                        self.collect_expr(a, node);
                    }
                    return;
                }
                let mut group = Vec::new();
                for a in args {
                    match a {
                        Expr::Call(s, inner) if s.len() == 1 && s[0] == "address_of" => {
                            if let Some(Expr::Var(v)) = inner.first() {
                                if let Some(b) = self.lookup(v) {
                                    group.push(CallArgLoan::Temp {
                                        root: b.id,
                                        is_mut: b.ptr_is_mut,
                                    });
                                }
                            }
                        }
                        Expr::Var(v) => {
                            if let Some(b) = self.lookup(v) {
                                if b.is_borrow {
                                    group.push(CallArgLoan::Holder {
                                        holder: b.id,
                                        is_mut: b.ptr_is_mut,
                                    });
                                }
                            }
                        }
                        _ => {}
                    }
                    self.collect_expr(a, node);
                }
                if group.len() >= 2 {
                    node.call_arg_groups.push(group);
                }
            }
            Expr::IntLit(_)
            | Expr::BoolLit(_)
            | Expr::SizeOf(_)
            | Expr::AlignOf(_)
            | Expr::OffsetOf(_, _) => {}
        }
    }

    fn record_escape_expr(&self, e: &Expr, node: &mut BorrowCfgNode) {
        match e {
            Expr::Call(s, args) if s.len() == 1 && s[0] == "address_of" => {
                if let Some(Expr::Var(v)) = args.first() {
                    if let Some(b) = self.lookup(v) {
                        node.escapes.push(EscapeRef::TempLocal(b.id));
                    }
                }
            }
            Expr::Var(v) => {
                if let Some(b) = self.lookup(v) {
                    if b.is_borrow {
                        node.escapes.push(EscapeRef::Holder(b.id));
                    }
                }
            }
            _ => {}
        }
    }

    fn resolve_stmt_list(&mut self, stmts: &[Stmt]) -> Vec<ProjBorrowStmt> {
        let mut out = Vec::with_capacity(stmts.len());
        for st in stmts {
            match st {
                Stmt::Decl {
                    is_mut,
                    name,
                    ty,
                    init,
                } => {
                    let mut node = BorrowCfgNode::default();
                    let (mut is_borrow, mut ptr_is_mut) = match ty {
                        Some(Type::Ptr { is_mut: pm, .. }) => (true, *pm),
                        _ => (false, *is_mut),
                    };
                    if let Some(e) = init {
                        match e {
                            Expr::Call(s, args) if s.len() == 1 && s[0] == "address_of" => {
                                is_borrow = true;
                                let src = args.first().and_then(|a| {
                                    if let Expr::Var(v) = a {
                                        self.lookup(v)
                                    } else {
                                        None
                                    }
                                });
                                let eff_mut = if matches!(ty, Some(Type::Ptr { .. })) {
                                    ptr_is_mut
                                } else {
                                    src.is_some_and(|b| b.ptr_is_mut)
                                };
                                ptr_is_mut = eff_mut;
                                let b = self.new_binding(name, is_borrow, ptr_is_mut);
                                node.defs.push(b.id);
                                if let Some(s_bind) = src {
                                    node.creates_loan = Some(Loan {
                                        holder: b.id,
                                        root: s_bind.id,
                                        is_mut: eff_mut,
                                    });
                                }
                                out.push(ProjBorrowStmt::Node(node));
                                continue;
                            }
                            Expr::Var(v) => {
                                if let Some(src) = self.lookup(v) {
                                    if src.is_borrow {
                                        is_borrow = true;
                                        let eff_mut = if matches!(ty, Some(Type::Ptr { .. })) {
                                            ptr_is_mut
                                        } else {
                                            src.ptr_is_mut
                                        };
                                        ptr_is_mut = eff_mut;
                                        let b = self.new_binding(name, is_borrow, ptr_is_mut);
                                        node.defs.push(b.id);
                                        node.copy_loan = Some(LoanCopy {
                                            dst: b.id,
                                            src: src.id,
                                            dst_is_mut: eff_mut,
                                        });
                                        if !node.uses.contains(&src.id) {
                                            node.uses.push(src.id);
                                        }
                                        out.push(ProjBorrowStmt::Node(node));
                                        continue;
                                    }
                                }
                            }
                            _ => {}
                        }
                        self.collect_expr(e, &mut node);
                    }
                    let b = self.new_binding(name, is_borrow, ptr_is_mut);
                    node.defs.push(b.id);
                    out.push(ProjBorrowStmt::Node(node));
                }
                Stmt::Assign { name, op, val } => {
                    let mut node = BorrowCfgNode::default();
                    if let Some(target) = self.lookup(name) {
                        node.defs.push(target.id);
                        node.owner_writes.push(target.id);
                        if *op != AssignOp::Assign {
                            if !node.uses.contains(&target.id) {
                                node.uses.push(target.id);
                            }
                        }
                        match val {
                            Expr::Call(s, args)
                                if *op == AssignOp::Assign
                                    && s.len() == 1
                                    && s[0] == "address_of" =>
                            {
                                if let Some(Expr::Var(v)) = args.first() {
                                    if let Some(src) = self.lookup(v) {
                                        node.creates_loan = Some(Loan {
                                            holder: target.id,
                                            root: src.id,
                                            is_mut: target.ptr_is_mut,
                                        });
                                    }
                                }
                            }
                            Expr::Var(v)
                                if *op == AssignOp::Assign && target.is_borrow =>
                            {
                                if let Some(src) = self.lookup(v) {
                                    if src.is_borrow {
                                        node.copy_loan = Some(LoanCopy {
                                            dst: target.id,
                                            src: src.id,
                                            dst_is_mut: target.ptr_is_mut,
                                        });
                                    }
                                    if !node.uses.contains(&src.id) {
                                        node.uses.push(src.id);
                                    }
                                }
                            }
                            other => self.collect_expr(other, &mut node),
                        }
                    } else {
                        // Assigning to a static variable: any local loan escapes.
                        self.collect_expr(val, &mut node);
                        self.record_escape_expr(val, &mut node);
                    }
                    out.push(ProjBorrowStmt::Node(node));
                }
                Stmt::Call { callee, args } => {
                    let mut node = BorrowCfgNode::default();
                    self.collect_expr(&Expr::Call(callee.clone(), args.clone()), &mut node);
                    out.push(ProjBorrowStmt::Node(node));
                }
                Stmt::Return(Some(e)) => {
                    let mut node = BorrowCfgNode::default();
                    self.collect_expr(e, &mut node);
                    self.record_escape_expr(e, &mut node);
                    out.push(ProjBorrowStmt::Return(node));
                }
                Stmt::Return(None) => {
                    out.push(ProjBorrowStmt::Return(BorrowCfgNode::default()));
                }
                Stmt::Break => out.push(ProjBorrowStmt::Break),
                Stmt::Continue => out.push(ProjBorrowStmt::Continue),
                Stmt::Unsafe(body) => {
                    self.push_scope();
                    let inner = self.resolve_stmt_list(body);
                    self.pop_scope();
                    out.push(ProjBorrowStmt::Seq(inner));
                }
                Stmt::Match { .. } => {}
                Stmt::If {
                    branches,
                    else_body,
                } => {
                    let mut rbranches = Vec::with_capacity(branches.len());
                    for (cond, body) in branches {
                        let mut cnode = BorrowCfgNode::default();
                        self.collect_expr(cond, &mut cnode);
                        self.push_scope();
                        let rbody = self.resolve_stmt_list(body);
                        self.pop_scope();
                        rbranches.push((cnode, rbody));
                    }
                    let relse = else_body.as_ref().map(|eb| {
                        self.push_scope();
                        let rb = self.resolve_stmt_list(eb);
                        self.pop_scope();
                        rb
                    });
                    out.push(ProjBorrowStmt::If {
                        branches: rbranches,
                        else_body: relse,
                    });
                }
                Stmt::While { cond, body } => {
                    let mut hnode = BorrowCfgNode::default();
                    self.collect_expr(cond, &mut hnode);
                    self.push_scope();
                    let rbody = self.resolve_stmt_list(body);
                    self.pop_scope();
                    out.push(ProjBorrowStmt::While {
                        cond: hnode,
                        body: rbody,
                    });
                }
                _ => {}
            }
        }
        out
    }

    fn build_seq(
        &mut self,
        stmts: &[ProjBorrowStmt],
        loop_break: Option<usize>,
        loop_cont: Option<usize>,
        fallthrough: Option<usize>,
    ) -> Option<usize> {
        let mut next = fallthrough;
        for st in stmts.iter().rev() {
            next = self.build_stmt(st, loop_break, loop_cont, next);
        }
        next
    }

    fn build_stmt(
        &mut self,
        st: &ProjBorrowStmt,
        loop_break: Option<usize>,
        loop_cont: Option<usize>,
        next: Option<usize>,
    ) -> Option<usize> {
        match st {
            ProjBorrowStmt::Node(n) => {
                let mut node = n.clone();
                if let Some(nx) = next {
                    node.succs.push(nx);
                }
                let idx = self.nodes.len();
                self.nodes.push(node);
                Some(idx)
            }
            ProjBorrowStmt::Return(n) => {
                let mut node = n.clone();
                node.succs.clear();
                let idx = self.nodes.len();
                self.nodes.push(node);
                Some(idx)
            }
            ProjBorrowStmt::Break => {
                let mut node = BorrowCfgNode::default();
                if let Some(b) = loop_break {
                    node.succs.push(b);
                }
                let idx = self.nodes.len();
                self.nodes.push(node);
                Some(idx)
            }
            ProjBorrowStmt::Continue => {
                let mut node = BorrowCfgNode::default();
                if let Some(c) = loop_cont {
                    node.succs.push(c);
                }
                let idx = self.nodes.len();
                self.nodes.push(node);
                Some(idx)
            }
            ProjBorrowStmt::Seq(inner) => self.build_seq(inner, loop_break, loop_cont, next),
            ProjBorrowStmt::If {
                branches,
                else_body,
            } => {
                let mut head = next;
                if let Some(eb) = else_body {
                    head = self.build_seq(eb, loop_break, loop_cont, next);
                }
                for (cnode, body) in branches.iter().rev() {
                    let b_entry = self.build_seq(body, loop_break, loop_cont, next);
                    let mut cn = cnode.clone();
                    if let Some(be) = b_entry {
                        cn.succs.push(be);
                    }
                    if let Some(alt) = head {
                        if !cn.succs.contains(&alt) {
                            cn.succs.push(alt);
                        }
                    }
                    let cidx = self.nodes.len();
                    self.nodes.push(cn);
                    head = Some(cidx);
                }
                head
            }
            ProjBorrowStmt::While { cond, body } => {
                let hdr_idx = self.nodes.len();
                self.nodes.push(BorrowCfgNode::default());
                let body_entry = self.build_seq(body, next, Some(hdr_idx), Some(hdr_idx));
                let mut hn = cond.clone();
                if let Some(be) = body_entry {
                    hn.succs.push(be);
                }
                if let Some(nx) = next {
                    if !hn.succs.contains(&nx) {
                        hn.succs.push(nx);
                    }
                }
                self.nodes[hdr_idx] = hn;
                Some(hdr_idx)
            }
        }
    }
}

enum ProjBorrowStmt {
    Node(BorrowCfgNode),
    Return(BorrowCfgNode),
    Break,
    Continue,
    Seq(Vec<ProjBorrowStmt>),
    If {
        branches: Vec<(BorrowCfgNode, Vec<ProjBorrowStmt>)>,
        else_body: Option<Vec<ProjBorrowStmt>>,
    },
    While {
        cond: BorrowCfgNode,
        body: Vec<ProjBorrowStmt>,
    },
}

fn check_project_fn_borrows(
    _mods: &BTreeMap<String, ModUnit>,
    _cur_mod: &str,
    _file_idx: usize,
    fd: &FnDecl,
) -> Result<(), ProjErr> {
    let mut b = ProjBorrowBuilder::default();
    b.push_scope();
    for p in &fd.params {
        let (is_borrow, ptr_is_mut) = match &p.ty {
            Type::Ptr { is_mut, .. } => (true, *is_mut),
            _ => (false, false),
        };
        let bind = b.new_binding(&p.name, is_borrow, ptr_is_mut);
        b.param_ids.push(bind.id);
    }
    let resolved = b.resolve_stmt_list(&fd.body);
    let entry = b.build_seq(&resolved, None, None, None);
    let cfg = BorrowCfg {
        entry,
        nodes: b.nodes,
        param_ids: b.param_ids,
    };
    check_borrow_cfg(&cfg).map_err(|e| ProjErr::err("BORROW", e.msg))
}

#[allow(clippy::too_many_arguments)]
fn check_block(
    mods: &BTreeMap<String, ModUnit>,
    sigs: &BTreeMap<(String, String), FnSigInfo>,
    const_vals: &BTreeMap<(CanonicalModId, String), ConstVal>,
    cur_mod: &str,
    file_idx: usize,
    stmts: &[Stmt],
    locals: &mut BTreeMap<String, LocalInfo>,
    ret_ty: &PType,
    in_unsafe: bool,
    is_raw: bool,
    in_loop: bool,
) -> Result<bool, ProjErr> {
    let mut definitely_returns = false;
    for st in stmts {
        match st {
            Stmt::Decl { is_mut, name, ty, init } => {
                let (final_ty, loan_origin) = match (ty, init) {
                    (Some(t), Some(e)) => {
                        let pt = resolve_type(mods, cur_mod, file_idx, t)?;
                        let ec = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, e, locals, in_unsafe, is_raw)?;
                        if !types_compatible(&ec.ty, &pt, Some(e)) {
                            return Err(ProjErr::err(
                                "TYPE",
                                format!(
                                    "initializer type mismatch for '{}': got {:?}, expected {:?}",
                                    name, ec.ty, pt
                                ),
                            ));
                        }
                        (pt, ec.loan_origin)
                    }
                    (None, Some(e)) => {
                        let ec = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, e, locals, in_unsafe, is_raw)?;
                        (ec.ty, ec.loan_origin)
                    }
                    (Some(t), None) => (resolve_type(mods, cur_mod, file_idx, t)?, None),
                    (None, None) => return Err(ProjErr::err("TYPE", "declaration needs type or init")),
                };
                locals.insert(
                    name.clone(),
                    LocalInfo {
                        ty: final_ty,
                        is_mut: *is_mut,
                        init: init.is_some(),
                        loan_origin,
                    },
                );
            }
            Stmt::Assign { name, op, val } => {
                let vc = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, val, locals, in_unsafe, is_raw)?;
                if let Some(info) = locals.get_mut(name) {
                    if !info.is_mut {
                        return Err(ProjErr::err("WRITE", format!("cannot assign immutable local '{}'", name)));
                    }
                    if *op != AssignOp::Assign && !info.init {
                        return Err(ProjErr::err(
                            "UNINIT",
                            format!("compound assignment to uninitialized local '{}'", name),
                        ));
                    }
                    if !types_compatible(&vc.ty, &info.ty, Some(val)) {
                        return Err(ProjErr::err(
                            "TYPE",
                            format!(
                                "assignment type mismatch for '{}': got {:?}, expected {:?}",
                                name, vc.ty, info.ty
                            ),
                        ));
                    }
                    info.init = true;
                    info.loan_origin = vc.loan_origin;
                } else if let Some((st_decl, _)) = mods[cur_mod].statics.get(name) {
                    if !st_decl.is_mut {
                        return Err(ProjErr::err("WRITE", format!("cannot assign immutable static '{}'", name)));
                    }
                    if !in_unsafe {
                        return Err(ProjErr::err("UNSAFE", format!("writing static mut '{}' requires unsafe", name)));
                    }
                    let st_ty = resolve_type(mods, cur_mod, file_idx, &st_decl.ty)?;
                    if !types_compatible(&vc.ty, &st_ty, Some(val)) {
                        return Err(ProjErr::err(
                            "TYPE",
                            format!(
                                "static assignment type mismatch for '{}': got {:?}, expected {:?}",
                                name, vc.ty, st_ty
                            ),
                        ));
                    }
                    if vc.loan_origin.is_some() {
                        return Err(ProjErr::err(
                            "BORROW",
                            format!("escaping local loan into static '{}'", name),
                        ));
                    }
                } else {
                    return Err(ProjErr::err("NAME", format!("unknown variable '{}'", name)));
                }
            }
            Stmt::Unsafe(body) => {
                let r = check_block(mods, sigs, const_vals, cur_mod, file_idx, body, locals, ret_ty, true, is_raw, in_loop)?;
                if r {
                    definitely_returns = true;
                }
            }
            Stmt::Match { .. } => {
                return Err(ProjErr::err(
                    "RESULT",
                    "match statement is only supported in profile 0.5 projects",
                ));
            }
            Stmt::If { branches, else_body } => {
                let mut all_return = else_body.is_some();
                let mut init_intersect: Option<BTreeSet<String>> = None;
                for (cond, body) in branches {
                    let cc = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, cond, locals, in_unsafe, is_raw)?;
                    if cc.ty != PType::Scalar(ScalarType::Bool) {
                        return Err(ProjErr::err("TYPE", "if condition must be bool"));
                    }
                    let mut sub = locals.clone();
                    let br_ret = check_block(mods, sigs, const_vals, cur_mod, file_idx, body, &mut sub, ret_ty, in_unsafe, is_raw, in_loop)?;
                    all_return &= br_ret;
                    if !br_ret {
                        let inited: BTreeSet<String> = sub
                            .iter()
                            .filter(|(k, v)| v.init && locals.contains_key(*k))
                            .map(|(k, _)| k.clone())
                            .collect();
                        init_intersect = Some(match init_intersect {
                            None => inited,
                            Some(prev) => prev.intersection(&inited).cloned().collect(),
                        });
                    }
                }
                if let Some(eb) = else_body {
                    let mut sub = locals.clone();
                    let eb_ret = check_block(mods, sigs, const_vals, cur_mod, file_idx, eb, &mut sub, ret_ty, in_unsafe, is_raw, in_loop)?;
                    all_return &= eb_ret;
                    if !eb_ret {
                        let inited: BTreeSet<String> = sub
                            .iter()
                            .filter(|(k, v)| v.init && locals.contains_key(*k))
                            .map(|(k, _)| k.clone())
                            .collect();
                        init_intersect = Some(match init_intersect {
                            None => inited,
                            Some(prev) => prev.intersection(&inited).cloned().collect(),
                        });
                    }
                    if let Some(common_init) = init_intersect {
                        for k in common_init {
                            if let Some(info) = locals.get_mut(&k) {
                                info.init = true;
                            }
                        }
                    }
                }
                if all_return {
                    definitely_returns = true;
                }
            }
            Stmt::While { cond, body } => {
                let cc = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, cond, locals, in_unsafe, is_raw)?;
                if cc.ty != PType::Scalar(ScalarType::Bool) {
                    return Err(ProjErr::err("TYPE", "while condition must be bool"));
                }
                let mut sub = locals.clone();
                let _ = check_block(mods, sigs, const_vals, cur_mod, file_idx, body, &mut sub, ret_ty, in_unsafe, is_raw, true)?;
            }
            Stmt::Break => {
                if !in_loop {
                    return Err(ProjErr::err("TYPE", "break outside loop"));
                }
            }
            Stmt::Continue => {
                if !in_loop {
                    return Err(ProjErr::err("TYPE", "continue outside loop"));
                }
            }
            Stmt::Call { callee, args } => {
                let _ = check_expr_ty(
                    mods,
                    sigs,
                    const_vals,
                    cur_mod,
                    file_idx,
                    &Expr::Call(callee.clone(), args.clone()),
                    locals,
                    in_unsafe,
                    is_raw,
                )?;
                if callee.len() == 1 && callee[0] == "raw_exit" {
                    definitely_returns = true;
                }
            }
            Stmt::Return(Some(e)) => {
                if *ret_ty == PType::Scalar(ScalarType::Void) {
                    return Err(ProjErr::err("TYPE", "void function cannot return a value"));
                }
                let ec = check_expr_ty(mods, sigs, const_vals, cur_mod, file_idx, e, locals, in_unsafe, is_raw)?;
                if !types_compatible(&ec.ty, ret_ty, Some(e)) {
                    return Err(ProjErr::err(
                        "TYPE",
                        format!("return type mismatch: got {:?}, expected {:?}", ec.ty, ret_ty),
                    ));
                }
                if ec.loan_origin.is_some() {
                    return Err(ProjErr::err(
                        "BORROW",
                        "cannot return pointer to local variable",
                    ));
                }
                definitely_returns = true;
            }
            Stmt::Return(None) => {
                if *ret_ty != PType::Scalar(ScalarType::Void) {
                    return Err(ProjErr::err("TYPE", "non-void function must return a value"));
                }
                definitely_returns = true;
            }
            _ => {
                return Err(ProjErr::err(
                    "TYPE",
                    "unsupported statement in v0.4 project mode",
                ));
            }
        }
    }
    Ok(definitely_returns)
}

// ---------------------------------------------------------------------------
// Direct Project SIR Lowering (per module, separate compilation ready)
// ---------------------------------------------------------------------------

#[derive(Clone)]
enum VarLoc {
    Slot(usize, PType),
    StackObj(usize, PType),
    PtrParam(usize, PType),
}

fn collect_addr_taken_expr(e: &Expr, out: &mut BTreeSet<String>) {
    match e {
        Expr::Call(segs, args) => {
            if segs.len() == 1 && segs[0] == "address_of" {
                if let Some(Expr::Var(v)) = args.first() {
                    out.insert(v.clone());
                }
            }
            for a in args {
                collect_addr_taken_expr(a, out);
            }
        }
        Expr::UnOp(_, inner) | Expr::Cast(inner, _) | Expr::Field(inner, _) => {
            collect_addr_taken_expr(inner, out);
        }
        Expr::BinOp(_, l, r) => {
            collect_addr_taken_expr(l, out);
            collect_addr_taken_expr(r, out);
        }
        Expr::StructLit { fields, .. } => {
            for (_, v) in fields {
                collect_addr_taken_expr(v, out);
            }
        }
        _ => {}
    }
}

fn collect_addr_taken_stmts(stmts: &[Stmt], out: &mut BTreeSet<String>) {
    for st in stmts {
        match st {
            Stmt::Decl { init: Some(e), .. } => collect_addr_taken_expr(e, out),
            Stmt::Assign { val, .. } => collect_addr_taken_expr(val, out),
            Stmt::Unsafe(b) => collect_addr_taken_stmts(b, out),
            Stmt::Match { .. } => {}
            Stmt::If { branches, else_body } => {
                for (c, b) in branches {
                    collect_addr_taken_expr(c, out);
                    collect_addr_taken_stmts(b, out);
                }
                if let Some(eb) = else_body {
                    collect_addr_taken_stmts(eb, out);
                }
            }
            Stmt::While { cond, body } => {
                collect_addr_taken_expr(cond, out);
                collect_addr_taken_stmts(body, out);
            }
            Stmt::Call { args, .. } => {
                for a in args {
                    collect_addr_taken_expr(a, out);
                }
            }
            Stmt::Return(Some(e)) => collect_addr_taken_expr(e, out),
            _ => {}
        }
    }
}

struct ModLower<'a> {
    mods: &'a BTreeMap<String, ModUnit>,
    const_vals: &'a BTreeMap<(CanonicalModId, String), ConstVal>,
    cur_mod: &'a str,
    file_idx: usize,
    is_raw_entry: bool,
    raw_entry_mod: &'a str,
    raw_entry_fn: &'a str,
    addr_taken: BTreeSet<String>,
    loop_stack: Vec<(usize, usize)>, // (head_bb, exit_bb)
    next_slot: usize,
    slot_types: Vec<(usize, ScalarType)>,
    next_bb: usize,
    next_obj: usize,
    cur_bb: usize,
    blocks: Vec<SirBlock>,
    cur_instrs: Vec<SirInstr>,
    stack_objs: Vec<StackObjSpec>,
    locals: BTreeMap<String, VarLoc>,
    sealed: bool,
}

impl<'a> ModLower<'a> {
    #[allow(clippy::too_many_arguments)]
    fn new(
        mods: &'a BTreeMap<String, ModUnit>,
        const_vals: &'a BTreeMap<(CanonicalModId, String), ConstVal>,
        cur_mod: &'a str,
        file_idx: usize,
        is_raw_entry: bool,
        raw_entry_mod: &'a str,
        raw_entry_fn: &'a str,
        addr_taken: BTreeSet<String>,
    ) -> Self {
        Self {
            mods,
            const_vals,
            cur_mod,
            file_idx,
            is_raw_entry,
            raw_entry_mod,
            raw_entry_fn,
            addr_taken,
            loop_stack: Vec::new(),
            next_slot: 0,
            slot_types: Vec::new(),
            next_bb: 1,
            next_obj: 0,
            cur_bb: 0,
            blocks: Vec::new(),
            cur_instrs: Vec::new(),
            stack_objs: Vec::new(),
            locals: BTreeMap::new(),
            sealed: false,
        }
    }
    fn fresh_slot_ty(&mut self, ty: ScalarType) -> usize {
        let s = self.next_slot;
        self.next_slot += 1;
        self.slot_types.push((s, ty));
        s
    }
    fn fresh_slot(&mut self) -> usize {
        self.fresh_slot_ty(ScalarType::U64)
    }
    fn fresh_obj(&mut self, size: u32, align: u32) -> usize {
        let id = self.next_obj;
        self.next_obj += 1;
        self.stack_objs.push(StackObjSpec { id, size, align });
        id
    }
    fn fresh_bb(&mut self) -> usize {
        let id = self.next_bb;
        self.next_bb += 1;
        id
    }
    fn emit(&mut self, ins: SirInstr) {
        if !self.sealed {
            self.cur_instrs.push(ins);
        }
    }
    fn seal(&mut self, term: SirTerm) {
        if !self.sealed {
            let instrs = std::mem::take(&mut self.cur_instrs);
            self.blocks.push(SirBlock {
                id: self.cur_bb,
                instrs,
                term,
            });
            self.sealed = true;
        }
    }
    fn switch_bb(&mut self, bb: usize) {
        self.cur_bb = bb;
        self.cur_instrs.clear();
        self.sealed = false;
    }

    fn resolve_callee_sym(&self, segs: &[String]) -> Result<String, ProjErr> {
        if segs.len() == 1 {
            let name = &segs[0];
            if self.mods[self.cur_mod].externs.contains_key(name) {
                return Ok(name.clone());
            }
            if let Some((fd, _)) = self.mods[self.cur_mod].fns.get(name) {
                if self.is_raw_entry && self.cur_mod == self.raw_entry_mod && name == self.raw_entry_fn {
                    return Ok(String::from("_start"));
                }
                if let Some(ref sym) = fd.export_sym {
                    return Ok(sym.clone());
                }
                return Ok(mangle_fn(&self.mods[self.cur_mod].canon_id, name));
            }
            Err(ProjErr::err("NAME", format!("unknown callee '{}'", name)))
        } else {
            let tmod = segs[..segs.len() - 1].join(".");
            let fname = &segs[segs.len() - 1];
            let tm = self
                .mods
                .get(&tmod)
                .ok_or_else(|| ProjErr::err("MODULE", format!("unknown module '{}'", tmod)))?;
            let (fd, _) = tm
                .fns
                .get(fname)
                .ok_or_else(|| ProjErr::err("NAME", format!("unknown function '{}.{}'", tmod, fname)))?;
            if let Some(ref sym) = fd.export_sym {
                return Ok(sym.clone());
            }
            Ok(mangle_fn(&tm.canon_id, fname))
        }
    }

    fn lower_expr(&mut self, e: &Expr) -> Result<(Option<usize>, PType), ProjErr> {
        match e {
            Expr::IntLit(n) => {
                let d = self.fresh_slot();
                self.emit(SirInstr::ConstInt {
                    dst: d,
                    ty: ScalarType::U64,
                    val: *n as i128,
                    orig: 0,
                });
                Ok((Some(d), PType::Scalar(ScalarType::U64)))
            }
            Expr::BoolLit(b) => {
                let d = self.fresh_slot_ty(ScalarType::Bool);
                self.emit(SirInstr::ConstBool {
                    dst: d,
                    val: *b,
                    orig: 0,
                });
                Ok((Some(d), PType::Scalar(ScalarType::Bool)))
            }
            Expr::Var(name) => {
                match self.locals.get(name).cloned() {
                    Some(VarLoc::Slot(s, ty)) => Ok((Some(s), ty)),
                    Some(VarLoc::StackObj(oid, ty)) => {
                        let addr = self.fresh_slot();
                        self.emit(SirInstr::AddrOfLocal {
                            dst: addr,
                            obj_id: oid,
                            orig: 0,
                        });
                        if let Some(sc) = ty.as_scalar() {
                            let d = self.fresh_slot();
                            self.emit(SirInstr::LoadMem {
                                dst: d,
                                addr,
                                offset: 0,
                                ty: sc,
                                orig: 0,
                            });
                            Ok((Some(d), ty))
                        } else {
                            Ok((Some(addr), ty))
                        }
                    }
                    Some(VarLoc::PtrParam(s, ty)) => Ok((Some(s), ty)),
                    None => {
                        let m = self
                            .mods
                            .get(self.cur_mod)
                            .ok_or_else(|| ProjErr::err("MODULE", format!("unknown module '{}'", self.cur_mod)))?;
                        if let Some(cv) = self.const_vals.get(&(m.canon_id.clone(), name.clone())) {
                            match *cv {
                                ConstVal::Int(ty, v) => {
                                    let d = self.fresh_slot_ty(ty);
                                    self.emit(SirInstr::ConstInt {
                                        dst: d,
                                        ty,
                                        val: v,
                                        orig: 0,
                                    });
                                    return Ok((Some(d), PType::Scalar(ty)));
                                }
                                ConstVal::Bool(b) => {
                                    let d = self.fresh_slot_ty(ScalarType::Bool);
                                    self.emit(SirInstr::ConstBool {
                                        dst: d,
                                        val: b,
                                        orig: 0,
                                    });
                                    return Ok((Some(d), PType::Scalar(ScalarType::Bool)));
                                }
                            }
                        }
                        let st = &m
                            .statics
                            .get(name)
                            .ok_or_else(|| ProjErr::err("NAME", format!("unknown identifier '{}'", name)))?
                            .0;
                        let sc = st.ty.as_scalar().unwrap_or(ScalarType::U64);
                        let addr = self.fresh_slot();
                        self.emit(SirInstr::AddrOfGlobal {
                            dst: addr,
                            sym: mangle_static(&m.canon_id, name),
                            orig: 0,
                        });
                        let d = self.fresh_slot_ty(sc);
                        self.emit(SirInstr::LoadMem {
                            dst: d,
                            addr,
                            offset: 0,
                            ty: sc,
                            orig: 0,
                        });
                        Ok((Some(d), PType::Scalar(sc)))
                    }
                }
            }
            Expr::StructLit { name, fields } => {
                let target_mod = if let Some((tm, _)) = name.rsplit_once('.') {
                    self.mods
                        .get(tm)
                        .ok_or_else(|| ProjErr::err("MODULE", format!("unknown module '{}'", tm)))?
                } else {
                    self.mods
                        .get(self.cur_mod)
                        .ok_or_else(|| ProjErr::err("MODULE", format!("unknown module '{}'", self.cur_mod)))?
                };
                let tname = if let Some((_, tn)) = name.rsplit_once('.') {
                    tn.to_string()
                } else {
                    name.clone()
                };
                let sty = PType::Struct {
                    mod_id: target_mod.canon_id.clone(),
                    name: tname.clone(),
                };
                let sz = sty.byte_size(self.mods).max(1) as u32;
                let align = sty.byte_align(self.mods).max(1) as u32;
                let oid = self.fresh_obj(sz, align);
                let base = self.fresh_slot();
                self.emit(SirInstr::AddrOfLocal {
                    dst: base,
                    obj_id: oid,
                    orig: 0,
                });
                for (fname, fexpr) in fields {
                    let (fslot, _) = self.lower_expr(fexpr)?;
                    let (off, fty) = struct_field_offset(self.mods, &target_mod.canon_id, &tname, fname)
                        .ok_or_else(|| ProjErr::err("NAME", format!("unknown field '{}'", fname)))?;
                    if let (Some(v), Some(sc)) = (fslot, fty.as_scalar()) {
                        self.emit(SirInstr::StoreMem {
                            addr: base,
                            offset: off,
                            src: v,
                            ty: sc,
                            orig: 0,
                        });
                    }
                }
                Ok((Some(base), sty))
            }
            Expr::Field(base, fname) => {
                let (bval, bty) = self.lower_expr(base)?;
                let base_slot = bval.ok_or_else(|| ProjErr::err("TYPE", "void base"))?;
                if let PType::Struct { mod_id, name } = bty {
                    let (off, fty) = struct_field_offset(self.mods, &mod_id, &name, fname)
                        .ok_or_else(|| ProjErr::err("NAME", format!("unknown field '{}'", fname)))?;
                    let sc = fty.as_scalar().unwrap_or(ScalarType::U64);
                    let d = self.fresh_slot();
                    self.emit(SirInstr::LoadMem {
                        dst: d,
                        addr: base_slot,
                        offset: off,
                        ty: sc,
                        orig: 0,
                    });
                    Ok((Some(d), fty))
                } else {
                    Err(ProjErr::err("TYPE", "field access on non-struct"))
                }
            }
            Expr::UnOp(UnOp::Neg, inner) => {
                if let Expr::IntLit(n) = inner.as_ref() {
                    let d = self.fresh_slot_ty(ScalarType::I64);
                    self.emit(SirInstr::ConstInt {
                        dst: d,
                        ty: ScalarType::I64,
                        val: -(*n as i128),
                        orig: 0,
                    });
                    return Ok((Some(d), PType::Scalar(ScalarType::I64)));
                }
                let (v, ty) = self.lower_expr(inner)?;
                let s = v.ok_or_else(|| ProjErr::err("TYPE", "neg operand produced void"))?;
                let sc = ty.as_scalar().unwrap_or(ScalarType::I64);
                let z = self.fresh_slot_ty(sc);
                self.emit(SirInstr::ConstInt {
                    dst: z,
                    ty: sc,
                    val: 0,
                    orig: 0,
                });
                let d = self.fresh_slot_ty(sc);
                let ok_bb = self.fresh_bb();
                let trap_bb = self.fresh_bb();
                self.seal(SirTerm::CheckedBin {
                    dst: d,
                    op: BinOp::Sub,
                    lhs: z,
                    rhs: s,
                    op_ty: sc,
                    ok_next: ok_bb,
                    trap_bb,
                    orig: 0,
                });
                self.switch_bb(trap_bb);
                self.seal(SirTerm::Trap {
                    reason: laras_semantic::TrapReason::Overflow,
                    orig: 0,
                });
                self.switch_bb(ok_bb);
                Ok((Some(d), ty))
            }
            Expr::UnOp(UnOp::LogNot, inner) => {
                let (v, _) = self.lower_expr(inner)?;
                let s = v.ok_or_else(|| ProjErr::err("TYPE", "logical not operand produced void"))?;
                let d = self.fresh_slot_ty(ScalarType::Bool);
                self.emit(SirInstr::LogNot {
                    dst: d,
                    src: s,
                    orig: 0,
                });
                Ok((Some(d), PType::Scalar(ScalarType::Bool)))
            }
            Expr::UnOp(UnOp::BitNot, inner) => {
                let (v, ty) = self.lower_expr(inner)?;
                let s = v.ok_or_else(|| ProjErr::err("TYPE", "bitwise not operand produced void"))?;
                let sc = ty.as_scalar().unwrap_or(ScalarType::U64);
                let d = self.fresh_slot_ty(sc);
                self.emit(SirInstr::BitNot {
                    dst: d,
                    src: s,
                    ty: sc,
                    orig: 0,
                });
                Ok((Some(d), ty))
            }
            Expr::BinOp(op, l, r) => {
                let (lv, lty) = self.lower_expr(l)?;
                let (rv, _rty) = self.lower_expr(r)?;
                let ls = lv.unwrap();
                let rs = rv.unwrap();
                let sc = lty.as_scalar().unwrap_or(ScalarType::U64);
                let is_cmp = matches!(
                    op,
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::And | BinOp::Or
                );
                let out_ty = if is_cmp {
                    PType::Scalar(ScalarType::Bool)
                } else {
                    lty
                };
                if is_cmp || matches!(op, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr) {
                    let d = self.fresh_slot_ty(if is_cmp { ScalarType::Bool } else { sc });
                    self.emit(SirInstr::PureBin {
                        dst: d,
                        op: *op,
                        lhs: ls,
                        rhs: rs,
                        op_ty: sc,
                        orig: 0,
                    });
                    Ok((Some(d), out_ty))
                } else {
                    let d = self.fresh_slot_ty(sc);
                    let ok_bb = self.fresh_bb();
                    let trap_bb = self.fresh_bb();
                    self.seal(SirTerm::CheckedBin {
                        dst: d,
                        op: *op,
                        lhs: ls,
                        rhs: rs,
                        op_ty: sc,
                        ok_next: ok_bb,
                        trap_bb,
                        orig: 0,
                    });
                    self.switch_bb(trap_bb);
                    self.seal(SirTerm::Trap {
                        reason: laras_semantic::TrapReason::Overflow,
                        orig: 0,
                    });
                    self.switch_bb(ok_bb);
                    Ok((Some(d), out_ty))
                }
            }
            Expr::Cast(inner, dst_ty) => {
                let (v, _) = self.lower_expr(inner)?;
                let d = self.fresh_slot();
                self.emit(SirInstr::Copy {
                    dst: d,
                    src: v.unwrap(),
                    orig: 0,
                });
                Ok((Some(d), PType::Scalar(*dst_ty)))
            }
            Expr::Call(segs, args) => {
                if segs.len() == 1 && segs[0] == "address_of" {
                    if let Expr::Var(v) = &args[0] {
                        match self.locals.get(v).cloned() {
                            Some(VarLoc::StackObj(oid, ty)) => {
                                let d = self.fresh_slot();
                                self.emit(SirInstr::AddrOfLocal {
                                    dst: d,
                                    obj_id: oid,
                                    orig: 0,
                                });
                                return Ok((
                                    Some(d),
                                    PType::Ptr {
                                        is_mut: true,
                                        inner: Box::new(ty),
                                    },
                                ));
                            }
                            _ => return Err(ProjErr::err("TYPE", "address_of requires stack local")),
                        }
                    }
                }
                if segs.len() == 1 && segs[0] == "load" {
                    let (p, pty) = self.lower_expr(&args[0])?;
                    let inner_ty = match pty {
                        PType::Ptr { inner, .. } => *inner,
                        _ => PType::Scalar(ScalarType::U64),
                    };
                    let sc = inner_ty.as_scalar().unwrap_or(ScalarType::U64);
                    let d = self.fresh_slot_ty(sc);
                    self.emit(SirInstr::LoadMem {
                        dst: d,
                        addr: p.ok_or_else(|| ProjErr::err("TYPE", "load address produced void"))?,
                        offset: 0,
                        ty: sc,
                        orig: 0,
                    });
                    return Ok((Some(d), inner_ty));
                }
                if segs.len() == 1 && segs[0] == "store" {
                    let (p, pty) = self.lower_expr(&args[0])?;
                    let (v, _) = self.lower_expr(&args[1])?;
                    let sc = match pty {
                        PType::Ptr { inner, .. } => inner.as_scalar().unwrap_or(ScalarType::U64),
                        _ => ScalarType::U64,
                    };
                    self.emit(SirInstr::StoreMem {
                        addr: p.ok_or_else(|| ProjErr::err("TYPE", "store address produced void"))?,
                        offset: 0,
                        src: v.ok_or_else(|| ProjErr::err("TYPE", "store value produced void"))?,
                        ty: sc,
                        orig: 0,
                    });
                    return Ok((None, PType::Scalar(ScalarType::Void)));
                }
                if segs.len() == 1 && segs[0] == "raw_exit" {
                    let (c, _) = self.lower_expr(&args[0])?;
                    self.seal(SirTerm::RawExit {
                        code: c.ok_or_else(|| ProjErr::err("TYPE", "raw_exit code produced void"))?,
                        orig: 0,
                    });
                    return Ok((None, PType::Scalar(ScalarType::Void)));
                }

                let callee_sym = self.resolve_callee_sym(segs)?;
                let ret_ty = self.lookup_call_ret(segs);
                let mut arg_slots = Vec::new();
                for a in args {
                    let (av, _) = self.lower_expr(a)?;
                    arg_slots.push(av.ok_or_else(|| ProjErr::err("TYPE", "call arg produced void"))?);
                }
                let dst = if matches!(ret_ty, PType::Scalar(ScalarType::Void)) {
                    None
                } else {
                    Some(self.fresh_slot_ty(ret_ty.as_scalar().unwrap_or(ScalarType::U64)))
                };
                self.emit(SirInstr::Call {
                    dst,
                    callee: callee_sym,
                    args: arg_slots,
                    orig: 0,
                });
                Ok((dst, ret_ty))
            }
            _ => Err(ProjErr::err("TYPE", "unsupported expr in project lowering")),
        }
    }

    fn lookup_call_ret(&self, segs: &[String]) -> PType {
        let (tmod, fname) = if segs.len() == 1 {
            (self.cur_mod.to_string(), segs[0].clone())
        } else {
            (segs[..segs.len() - 1].join("."), segs[segs.len() - 1].clone())
        };
        if let Some(m) = self.mods.get(&tmod) {
            if let Some((fd, fidx)) = m.fns.get(&fname) {
                if let Some(ref rt) = fd.ret_ty {
                    return resolve_type(self.mods, &tmod, *fidx, rt)
                        .unwrap_or(PType::Scalar(ScalarType::Void));
                }
                return PType::Scalar(ScalarType::Void);
            }
            if let Some((ex, fidx)) = m.externs.get(&fname) {
                return resolve_type(self.mods, &tmod, *fidx, &ex.ret_ty)
                    .unwrap_or(PType::Scalar(ScalarType::Void));
            }
        }
        PType::Scalar(ScalarType::U64)
    }

    fn lower_stmts(&mut self, stmts: &[Stmt]) -> Result<(), ProjErr> {
        for st in stmts {
            if self.sealed {
                break;
            }
            match st {
                Stmt::Decl { is_mut, name, ty, init } => {
                    let (val_opt, inferred_ty) = match init {
                        Some(e) => self.lower_expr(e)?,
                        None => (None, resolve_type(self.mods, self.cur_mod, self.file_idx, ty.as_ref().unwrap())?),
                    };
                    let final_ty = match ty {
                        Some(t) => resolve_type(self.mods, self.cur_mod, self.file_idx, t)?,
                        None => inferred_ty,
                    };
                    if let PType::Struct { .. } = final_ty {
                        // lower_expr already allocated a stack object and returned its address.
                        if let Some(s) = val_opt {
                            self.locals.insert(name.clone(), VarLoc::PtrParam(s, final_ty));
                        }
                    } else if *is_mut || self.addr_taken.contains(name) {
                        let sc = final_ty.as_scalar().unwrap_or(ScalarType::U64);
                        let sz = final_ty.byte_size(self.mods).max(8) as u32;
                        let oid = self.fresh_obj(sz, 8);
                        if let Some(v) = val_opt {
                            let addr = self.fresh_slot();
                            self.emit(SirInstr::AddrOfLocal {
                                dst: addr,
                                obj_id: oid,
                                orig: 0,
                            });
                            self.emit(SirInstr::StoreMem {
                                addr,
                                offset: 0,
                                src: v,
                                ty: sc,
                                orig: 0,
                            });
                        }
                        self.locals.insert(name.clone(), VarLoc::StackObj(oid, final_ty));
                    } else if let Some(s) = val_opt {
                        self.locals.insert(name.clone(), VarLoc::Slot(s, final_ty));
                    }
                }
                Stmt::Assign { name, op, val } => {
                    let (rv, _) = self.lower_expr(val)?;
                    let rslot = rv.unwrap();
                    if let Some(loc) = self.locals.get(name).cloned() {
                        match loc {
                            VarLoc::StackObj(oid, ty) => {
                                let sc = ty.as_scalar().unwrap_or(ScalarType::U64);
                                let addr = self.fresh_slot();
                                self.emit(SirInstr::AddrOfLocal {
                                    dst: addr,
                                    obj_id: oid,
                                    orig: 0,
                                });
                                let new_val = apply_assign_op(self, *op, addr, sc, rslot);
                                self.emit(SirInstr::StoreMem {
                                    addr,
                                    offset: 0,
                                    src: new_val,
                                    ty: sc,
                                    orig: 0,
                                });
                            }
                            VarLoc::Slot(_, ty) => {
                                self.locals.insert(name.clone(), VarLoc::Slot(rslot, ty));
                            }
                            VarLoc::PtrParam(_, _) => {}
                        }
                    } else {
                        let m = self
                            .mods
                            .get(self.cur_mod)
                            .ok_or_else(|| ProjErr::err("MODULE", format!("unknown module '{}'", self.cur_mod)))?;
                        let st = &m
                            .statics
                            .get(name)
                            .ok_or_else(|| ProjErr::err("NAME", format!("unknown variable '{}'", name)))?
                            .0;
                        let sc = st.ty.as_scalar().unwrap_or(ScalarType::U64);
                        let addr = self.fresh_slot();
                        self.emit(SirInstr::AddrOfGlobal {
                            dst: addr,
                            sym: mangle_static(&m.canon_id, name),
                            orig: 0,
                        });
                        let new_val = apply_assign_op(self, *op, addr, sc, rslot);
                        self.emit(SirInstr::StoreMem {
                            addr,
                            offset: 0,
                            src: new_val,
                            ty: sc,
                            orig: 0,
                        });
                    }
                }
                Stmt::Unsafe(body) => {
                    self.lower_stmts(body)?;
                }
                Stmt::Match { .. } => {
                    return Err(ProjErr::err(
                        "LOWER",
                        "match statement is only supported in profile 0.5 projects",
                    ));
                }
                Stmt::If { branches, else_body } => {
                    let join_bb = self.fresh_bb();
                    for (cond, body) in branches {
                        let (cv, _) = self.lower_expr(cond)?;
                        let then_bb = self.fresh_bb();
                        let next_bb = self.fresh_bb();
                        self.seal(SirTerm::Branch {
                            cond: cv.unwrap(),
                            then_bb,
                            else_bb: next_bb,
                            orig: 0,
                        });
                        self.switch_bb(then_bb);
                        self.lower_stmts(body)?;
                        if !self.sealed {
                            self.seal(SirTerm::Goto {
                                target: join_bb,
                                orig: 0,
                            });
                        }
                        self.switch_bb(next_bb);
                    }
                    if let Some(eb) = else_body {
                        self.lower_stmts(eb)?;
                    }
                    if !self.sealed {
                        self.seal(SirTerm::Goto {
                            target: join_bb,
                            orig: 0,
                        });
                    }
                    self.switch_bb(join_bb);
                }
                Stmt::While { cond, body } => {
                    let head_bb = self.fresh_bb();
                    let body_bb = self.fresh_bb();
                    let exit_bb = self.fresh_bb();
                    if !self.sealed {
                        self.seal(SirTerm::Goto {
                            target: head_bb,
                            orig: 0,
                        });
                    }
                    self.switch_bb(head_bb);
                    let (cv, _) = self.lower_expr(cond)?;
                    let cslot = cv.ok_or_else(|| ProjErr::err("TYPE", "while condition produced void"))?;
                    self.seal(SirTerm::Branch {
                        cond: cslot,
                        then_bb: body_bb,
                        else_bb: exit_bb,
                        orig: 0,
                    });
                    self.switch_bb(body_bb);
                    self.loop_stack.push((head_bb, exit_bb));
                    self.lower_stmts(body)?;
                    self.loop_stack.pop();
                    if !self.sealed {
                        self.seal(SirTerm::Goto {
                            target: head_bb,
                            orig: 0,
                        });
                    }
                    self.switch_bb(exit_bb);
                }
                Stmt::Break => {
                    let &(_, exit_bb) = self
                        .loop_stack
                        .last()
                        .ok_or_else(|| ProjErr::err("TYPE", "break outside loop"))?;
                    self.seal(SirTerm::Goto {
                        target: exit_bb,
                        orig: 0,
                    });
                }
                Stmt::Continue => {
                    let &(head_bb, _) = self
                        .loop_stack
                        .last()
                        .ok_or_else(|| ProjErr::err("TYPE", "continue outside loop"))?;
                    self.seal(SirTerm::Goto {
                        target: head_bb,
                        orig: 0,
                    });
                }
                Stmt::Call { callee, args } => {
                    let _ = self.lower_expr(&Expr::Call(callee.clone(), args.clone()))?;
                }
                Stmt::Return(Some(e)) => {
                    let (v, _) = self.lower_expr(e)?;
                    self.seal(SirTerm::Ret { val: v, orig: 0 });
                }
                Stmt::Return(None) => {
                    self.seal(SirTerm::Ret { val: None, orig: 0 });
                }
                _ => {
                    return Err(ProjErr::err(
                        "TYPE",
                        "unsupported statement in project lowering",
                    ));
                }
            }
        }
        Ok(())
    }
}

fn apply_assign_op(
    ctx: &mut ModLower<'_>,
    op: AssignOp,
    addr: usize,
    sc: ScalarType,
    rhs: usize,
) -> usize {
    let bin = match op {
        AssignOp::Assign => return rhs,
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
    };
    let old = ctx.fresh_slot();
    ctx.emit(SirInstr::LoadMem {
        dst: old,
        addr,
        offset: 0,
        ty: sc,
        orig: 0,
    });
    let res = ctx.fresh_slot_ty(sc);
    if matches!(bin, BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor | BinOp::Shl | BinOp::Shr) {
        ctx.emit(SirInstr::PureBin {
            dst: res,
            op: bin,
            lhs: old,
            rhs,
            op_ty: sc,
            orig: 0,
        });
    } else {
        let ok_bb = ctx.fresh_bb();
        let trap_bb = ctx.fresh_bb();
        ctx.seal(SirTerm::CheckedBin {
            dst: res,
            op: bin,
            lhs: old,
            rhs,
            op_ty: sc,
            ok_next: ok_bb,
            trap_bb,
            orig: 0,
        });
        ctx.switch_bb(trap_bb);
        ctx.seal(SirTerm::Trap {
            reason: laras_semantic::TrapReason::Overflow,
            orig: 0,
        });
        ctx.switch_bb(ok_bb);
    }
    res
}

fn lower_module_to_sir(
    mods: &BTreeMap<String, ModUnit>,
    mod_id: &str,
    const_vals: &BTreeMap<(CanonicalModId, String), ConstVal>,
    static_vals: &BTreeMap<(CanonicalModId, String), ConstVal>,
    is_raw_entry: bool,
    raw_entry_mod: &str,
    raw_entry_fn: &str,
) -> Result<(SirModule, Vec<ModuleFnMeta>, Vec<StaticDataSpec>), ProjErr> {
    let m = &mods[mod_id];
    let mut sir_fns = Vec::new();
    let mut fn_metas = Vec::new();

    for (fname, (fd, fidx)) in &m.fns {
        let mut addr_taken = BTreeSet::new();
        collect_addr_taken_stmts(&fd.body, &mut addr_taken);
        let mut ctx = ModLower::new(
            mods,
            const_vals,
            mod_id,
            *fidx,
            is_raw_entry,
            raw_entry_mod,
            raw_entry_fn,
            addr_taken,
        );
        let mut params = Vec::new();
        for p in &fd.params {
            let pty = resolve_type(mods, mod_id, *fidx, &p.ty)?;
            let slot = ctx.fresh_slot();
            let sc = pty.as_scalar().unwrap_or(ScalarType::U64);
            params.push((slot, sc));
            match pty {
                PType::Struct { .. } | PType::Ptr { .. } => {
                    ctx.locals.insert(p.name.clone(), VarLoc::PtrParam(slot, pty));
                }
                _ => {
                    ctx.locals.insert(p.name.clone(), VarLoc::Slot(slot, pty));
                }
            }
        }
        let ret_ty = match &fd.ret_ty {
            Some(t) => resolve_type(mods, mod_id, *fidx, t)?
                .as_scalar()
                .unwrap_or(ScalarType::U64),
            None => ScalarType::Void,
        };
        ctx.lower_stmts(&fd.body)?;
        if !ctx.sealed {
            ctx.seal(SirTerm::Ret { val: None, orig: 0 });
        }
        let is_raw_fn = is_raw_entry && mod_id == raw_entry_mod && fname == raw_entry_fn;
        let elf_sym = if is_raw_fn {
            String::from("_start")
        } else if let Some(ref sym) = fd.export_sym {
            sym.clone()
        } else {
            mangle_fn(&m.canon_id, fname)
        };
        // In kind=lib, only `export "sym"` functions are exported globally;
        // ordinary `pub fn` remain STB_LOCAL unless called cross-module.
        let global = is_raw_fn || fd.export_sym.is_some() || fd.is_pub;
        fn_metas.push(ModuleFnMeta {
            mir_fn_name: elf_sym.clone(),
            elf_sym: elf_sym.clone(),
            global,
        });
        sir_fns.push(SirFn {
            name: elf_sym,
            params,
            ret_ty,
            slot_types: ctx.slot_types,
            stack_objs: ctx.stack_objs,
            entry: 0,
            blocks: ctx.blocks,
        });
    }

    let mut statics = Vec::new();
    for (st_name, (st, _)) in &m.statics {
        let st_ty = st.ty.as_scalar().ok_or_else(|| {
            ProjErr::err("CONST", format!("non-scalar static '{}' unsupported", st_name))
        })?;
        let val = static_vals
            .get(&(m.canon_id.clone(), st_name.clone()))
            .copied()
            .ok_or_else(|| {
                ProjErr::err(
                    "CONST",
                    format!("missing evaluated initializer for static '{}.{}'", mod_id, st_name),
                )
            })?;
        let bytes = val.to_le_bytes(st_ty)?;
        statics.push(StaticDataSpec {
            elf_sym: mangle_static(&m.canon_id, st_name),
            is_mut: st.is_mut,
            global: st.is_pub,
            bytes,
        });
    }

    Ok((SirModule { fns: sir_fns }, fn_metas, statics))
}

// ---------------------------------------------------------------------------
// Atomic publish & temp staging
// ---------------------------------------------------------------------------

pub(crate) fn write_evidence_copy(evidence_dir: &Path, ld_inputs: &[PathBuf]) {
    let _ = fs::create_dir_all(evidence_dir);
    let mut list = String::new();
    for p in ld_inputs {
        if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
            let dst = evidence_dir.join(name);
            let _ = fs::copy(p, &dst);
            list.push_str(name);
            list.push('\n');
        }
    }
    let _ = fs::write(evidence_dir.join("ld_inputs.txt"), list);
}

pub(crate) fn atomic_publish(out_path: &Path, bytes: &[u8], executable: bool) -> Result<(), ProjErr> {
    let parent = out_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)
        .map_err(|e| ProjErr::err("IO", format!("cannot create output dir: {}", e)))?;
    let tmp_name = format!(
        ".laras_tmp_{}_{}",
        std::process::id(),
        out_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("out")
    );
    let tmp_path = parent.join(tmp_name);
    {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(if executable { 0o755 } else { 0o644 })
            .open(&tmp_path)
            .map_err(|e| ProjErr::err("IO", format!("cannot create temp output: {}", e)))?;
        f.write_all(bytes)
            .map_err(|e| ProjErr::err("IO", format!("cannot write temp output: {}", e)))?;
        f.sync_all()
            .map_err(|e| ProjErr::err("IO", format!("cannot sync temp output: {}", e)))?;
    }
    if executable {
        let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o755));
    }
    fs::rename(&tmp_path, out_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        ProjErr::err("IO", format!("atomic rename failed: {}", e))
    })?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Entrypoints
// ---------------------------------------------------------------------------

fn parse_project_args(
    args: &[String],
    require_out: bool,
) -> Result<(PathBuf, Option<PathBuf>, Option<PathBuf>), ProjErr> {
    let mut manifest: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut sysroot: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "-o" && i + 1 < args.len() {
            out = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if args[i] == "--sysroot" && i + 1 < args.len() {
            sysroot = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if args[i] == "--diagnostic-format" && i + 1 < args.len() {
            if args[i + 1] != "json" {
                return Err(ProjErr::err(
                    "CLI",
                    format!("unsupported diagnostic format '{}'", args[i + 1]),
                ));
            }
            i += 2;
        } else if manifest.is_none() {
            manifest = Some(PathBuf::from(&args[i]));
            i += 1;
        } else {
            return Err(ProjErr::err("CLI", format!("unexpected argument '{}'", args[i])));
        }
    }
    let m = manifest.ok_or_else(|| ProjErr::err("CLI", "missing path to laras.mod"))?;
    if require_out && out.is_none() {
        return Err(ProjErr::err("CLI", "missing -o OUTPUT"));
    }
    Ok((m, out, sysroot))
}

fn run_project_inner(args: &[String], do_build: bool) -> Result<(), ProjErr> {
    let (manifest_path, out_path, sysroot_opt) = parse_project_args(args, do_build)?;
    let manifest_abs = fs::canonicalize(&manifest_path)
        .map_err(|e| ProjErr::err("MANIFEST", format!("cannot open manifest: {}", e)))?;
    let manifest_dir = manifest_abs
        .parent()
        .ok_or_else(|| ProjErr::err("MANIFEST", "manifest has no parent dir"))?;
    let unified = crate::manifest::parse_path(&manifest_abs)?;
    let manifest_text = unified.to_legacy_text();

    // Dispatch profile=0.5 projects to the v0.5 pipeline; keep v0.4 untouched.
    if unified.profile == "0.5" {
        return crate::v05::run_v05_project(
            manifest_dir,
            &manifest_text,
            sysroot_opt.as_deref(),
            out_path.as_deref(),
            do_build,
        );
    }
    // Dispatch profile=0.6 projects to the v0.6 pipeline; keep v0.4/v0.5 untouched.
    if unified.profile == "0.6" {
        return crate::v06::run_v06_project(
            manifest_dir,
            &manifest_text,
            sysroot_opt.as_deref(),
            out_path.as_deref(),
            do_build,
        );
    }
    if sysroot_opt.is_some() {
        return Err(ProjErr::err(
            "CLI",
            "--sysroot is only valid for profile=0.5 projects",
        ));
    }

    // 1. Validate manifest (policy rc 3, schema/entry/root rc 1).
    let manifest = parse_manifest(&manifest_text)?;

    // 2. Snapshot project directory & verify laras.lock (all subsequent reads use snapshot).
    let mut snapshot: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    collect_snapshot(manifest_dir, manifest_dir, &mut snapshot)?;
    let ld_path = verify_lock(manifest_dir, &snapshot, &manifest.deps, &manifest.native)?;

    // 3. Determine entry module and load module graph.
    let (entry_mod, raw_entry_mod, raw_entry_fn) = if manifest.kind == "lib" {
        (String::from("app"), String::new(), String::new())
    } else if let Some(rest) = manifest.entry.strip_prefix("raw:") {
        let (em, ef) = rest
            .rsplit_once('.')
            .ok_or_else(|| ProjErr::err("ENTRY", "invalid raw entry"))?;
        (em.to_string(), em.to_string(), ef.to_string())
    } else {
        let (em, _ef) = manifest
            .entry
            .rsplit_once('.')
            .ok_or_else(|| ProjErr::err("ENTRY", "invalid entry"))?;
        (em.to_string(), String::new(), String::new())
    };
    let (mods, order) = load_module_graph(&snapshot, &manifest, &entry_mod)?;

    // 4. Cross-module semantic check.
    let checked = check_project_semantics(&manifest, &mods, &order)?;

    if !do_build {
        return Ok(());
    }

    // 5. Separate compilation: one validated ET_REL object per reachable module.
    let target = resolve_target(&manifest.target)
        .map_err(|e| ProjErr::policy(format!("target error: {:?}", e)))?;
    let stage = env::temp_dir().join(format!("laras_proj_{}", std::process::id()));
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage)
        .map_err(|e| ProjErr::err("IO", format!("cannot create stage dir: {}", e)))?;

    let mut ld_inputs: Vec<PathBuf> = Vec::new();
    let mut seen_obj_paths: BTreeSet<PathBuf> = BTreeSet::new();
    let mut seen_global_syms: BTreeSet<String> = BTreeSet::new();
    let cfg = AllocConfig::default();

    for mod_id in &order {
        let (sir, mut fn_metas, statics) = lower_module_to_sir(
            &mods,
            mod_id,
            &checked.const_vals,
            &checked.static_vals,
            checked.is_raw_entry,
            &raw_entry_mod,
            &raw_entry_fn,
        )?;
        // For kind=lib, only `export "sym"` functions should be STB_GLOBAL so
        // `nm -g --defined-only` exposes exactly the exported ABI symbols.
        if manifest.kind == "lib" {
            let m = &mods[mod_id];
            for (meta, (_, (fd, _))) in fn_metas.iter_mut().zip(m.fns.iter()) {
                meta.global = fd.export_sym.is_some();
            }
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
        let fn_triples: Vec<_> = mir
            .fns
            .iter()
            .zip(allocs.iter())
            .zip(fn_metas.iter())
            .map(|((f, a), m)| (f, a, m))
            .collect();
        let obj_spec = compile_module_object(&target, &fn_triples, &statics, &[])
            .map_err(|e| ProjErr::err("CODEGEN", format!("{}", e)))?;
        let obj_bytes = emit_elf64_rel_full(&obj_spec);
        validate_elf64_rel_full(&obj_bytes)
            .map_err(|e| ProjErr::err("ELF_REL", format!("{:?}", e)))?;

        for meta in &fn_metas {
            if meta.global && !seen_global_syms.insert(meta.elf_sym.clone()) {
                let _ = fs::remove_dir_all(&stage);
                return Err(ProjErr::err(
                    "SYMBOL",
                    format!("duplicate global symbol '{}' across modules", meta.elf_sym),
                ));
            }
        }
        for st in &statics {
            if st.global && !seen_global_syms.insert(st.elf_sym.clone()) {
                let _ = fs::remove_dir_all(&stage);
                return Err(ProjErr::err(
                    "SYMBOL",
                    format!("duplicate global static symbol '{}' across modules", st.elf_sym),
                ));
            }
        }
        let obj_path = stage.join(format!("mod__{}.o", mods[mod_id].canon_id.encode()));
        if !seen_obj_paths.insert(obj_path.clone()) {
            let _ = fs::remove_dir_all(&stage);
            return Err(ProjErr::err(
                "IO",
                format!("object path collision for '{}'", obj_path.display()),
            ));
        }
        fs::write(&obj_path, &obj_bytes)
            .map_err(|e| ProjErr::err("IO", format!("write {}: {}", obj_path.display(), e)))?;
        ld_inputs.push(obj_path);
    }

    let out_p = out_path.unwrap();
    if manifest.kind == "lib" {
        let lib_bytes = if ld_inputs.len() == 1 {
            fs::read(&ld_inputs[0])
                .map_err(|e| ProjErr::err("IO", format!("read lib obj: {}", e)))?
        } else {
            let combined = stage.join("combined.o");
            let status = Command::new(&ld_path)
                .arg("-r")
                .arg("-o")
                .arg(&combined)
                .args(&ld_inputs)
                .status()
                .map_err(|e| ProjErr::err("LINK", format!("invoke ld -r: {}", e)))?;
            if !status.success() {
                let _ = fs::remove_dir_all(&stage);
                return Err(ProjErr::err("LINK", "ld -r failed"));
            }
            fs::read(&combined)
                .map_err(|e| ProjErr::err("IO", format!("read combined lib: {}", e)))?
        };
        validate_elf64_rel_full(&lib_bytes)
            .map_err(|e| ProjErr::err("ELF_REL", format!("{:?}", e)))?;
        if let Ok(ev) = env::var("LARAS_EVIDENCE_DIR") {
            if !ev.is_empty() {
                write_evidence_copy(Path::new(&ev), &ld_inputs);
            }
        }
        atomic_publish(&out_p, &lib_bytes, false)?;
        let _ = fs::remove_dir_all(&stage);
        return Ok(());
    }

    // Executable: emit `_start.o` for normal entry, write declared native `.o` from snapshot.
    if !checked.is_raw_entry {
        let stub_spec = emit_project_start_stub_obj(&checked.entry_sym);
        let stub_bytes = emit_elf64_rel_full(&stub_spec);
        validate_elf64_rel_full(&stub_bytes)
            .map_err(|e| ProjErr::err("ELF_REL", format!("start stub: {:?}", e)))?;
        let stub_path = stage.join("stub___start.o");
        if !seen_obj_paths.insert(stub_path.clone()) {
            let _ = fs::remove_dir_all(&stage);
            return Err(ProjErr::err("IO", "start stub object path collision"));
        }
        fs::write(&stub_path, &stub_bytes)
            .map_err(|e| ProjErr::err("IO", format!("write stub___start.o: {}", e)))?;
        ld_inputs.insert(0, stub_path);
    }
    for nat in &manifest.native {
        let bytes = snapshot
            .get(nat)
            .ok_or_else(|| ProjErr::err("LOCK", format!("native object '{}' missing from snapshot", nat)))?;
        let nat_path = stage.join(format!("native__{}.o", encode_len_hex(nat)));
        if !seen_obj_paths.insert(nat_path.clone()) {
            let _ = fs::remove_dir_all(&stage);
            return Err(ProjErr::err(
                "IO",
                format!("native object path collision for '{}'", nat),
            ));
        }
        fs::write(&nat_path, bytes)
            .map_err(|e| ProjErr::err("IO", format!("write native obj: {}", e)))?;
        ld_inputs.push(nat_path);
    }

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

    atomic_publish(&out_p, &exe_bytes, true)?;
    let _ = fs::remove_dir_all(&stage);
    Ok(())
}

fn wants_json_diagnostics(args: &[String]) -> bool {
    args.windows(2)
        .any(|w| w[0] == "--diagnostic-format" && w[1] == "json")
}

pub(crate) fn report_proj_err(e: &ProjErr, json: bool) {
    if let Some(d) = &e.diag {
        if json {
            eprintln!("{}", crate::diag::render_json(d.code, d.span, &d.cause));
        } else {
            eprintln!("{}", crate::diag::render_text(d.code, d.span, &d.cause));
        }
        return;
    }
    eprintln!("{}", e.msg);
}

pub fn run_check_project(args: &[String]) -> ExitCode {
    let json = wants_json_diagnostics(args);
    match run_project_inner(args, false) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            report_proj_err(&e, json);
            ExitCode::from(e.rc)
        }
    }
}

pub fn run_build_project(args: &[String]) -> ExitCode {
    let json = wants_json_diagnostics(args);
    match run_project_inner(args, true) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            report_proj_err(&e, json);
            ExitCode::from(e.rc)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_excludes_local_sources_and_outputs() {
        let mut snap: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        snap.insert(String::from("laras.toml"), b"manifest".to_vec());
        snap.insert(String::from("src/app/main.laras"), b"source".to_vec());
        snap.insert(String::from("target/app"), b"artifact".to_vec());
        snap.insert(String::from("@linux/linux.laras"), b"sysroot".to_vec());
        snap.insert(String::from("vendor/math/lib.laras"), b"dep".to_vec());
        snap.insert(String::from("native/code.o"), b"native".to_vec());
        let deps = vec![(String::from("math"), String::from("vendor/math"))];
        let native = vec![String::from("native/code.o")];
        let approved = approval_inputs(&snap, &deps, &native);
        assert!(approved.contains_key("laras.toml"));
        assert!(approved.contains_key("@linux/linux.laras"));
        assert!(approved.contains_key("vendor/math/lib.laras"));
        assert!(approved.contains_key("native/code.o"));
        assert!(!approved.contains_key("src/app/main.laras"));
        assert!(!approved.contains_key("target/app"));
    }

    #[test]
    fn source_fingerprint_tracks_edits_but_lock_does_not() {
        let mut snap: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        snap.insert(String::from("laras.toml"), b"manifest".to_vec());
        snap.insert(String::from("src/app/main.laras"), b"v1".to_vec());
        let f1 = source_fingerprint(&snap, "src");
        let approved1 = approval_inputs(&snap, &[], &[]);
        snap.insert(String::from("src/app/main.laras"), b"v2".to_vec());
        let f2 = source_fingerprint(&snap, "src");
        let approved2 = approval_inputs(&snap, &[], &[]);
        assert_ne!(f1, f2, "a source edit changes the fingerprint");
        assert_eq!(approved1, approved2, "a source edit keeps the approval set");
        snap.insert(String::from("laras.toml"), b"changed".to_vec());
        let approved3 = approval_inputs(&snap, &[], &[]);
        assert_ne!(approved2, approved3, "a manifest edit changes the approval set");
    }

    #[test]
    fn sha256_known_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn f01_canonical_mod_id_is_injective() {
        let m = Manifest {
            target: "baseline64".to_string(),
            root: "src".to_string(),
            kind: "exe".to_string(),
            entry: "app.main".to_string(),
            deps: vec![("math".to_string(), "vendor/math".to_string())],
            native: Vec::new(),
        };
        let a = canonical_mod_id(&m, "math.core");
        let b = canonical_mod_id(&m, "math_core");
        assert_ne!(a, b);
        assert_ne!(a.encode(), b.encode());
        assert_ne!(mangle_fn(&a, "value"), mangle_fn(&b, "value"));
        assert_ne!(mangle_static(&a, "data"), mangle_static(&b, "data"));
    }

    #[test]
    fn f02_const_eval_overflow_and_materialization() {
        let mods = BTreeMap::new();
        let mut ev = ConstEval::new(&mods);
        let ok = ev
            .eval_const_expr(
                "app",
                0,
                &Expr::BinOp(
                    BinOp::Mul,
                    Box::new(Expr::IntLit(6)),
                    Box::new(Expr::IntLit(7)),
                ),
                Some(ScalarType::U64),
                0,
            )
            .expect("6 * 7");
        assert_eq!(
            ok.to_le_bytes(ScalarType::U64).expect("bytes"),
            vec![42, 0, 0, 0, 0, 0, 0, 0]
        );
        let ov = ev.eval_const_expr(
            "app",
            0,
            &Expr::BinOp(
                BinOp::Add,
                Box::new(Expr::IntLit(u64::MAX as u128)),
                Box::new(Expr::IntLit(1)),
            ),
            Some(ScalarType::U64),
            0,
        );
        assert!(ov.is_err());
        let ty_err = ev.eval_const_expr(
            "app",
            0,
            &Expr::BoolLit(true),
            Some(ScalarType::U64),
            0,
        );
        assert!(ty_err.is_err());
    }

    #[test]
    fn f03_types_compatible_rejects_bool_to_int() {
        assert!(!types_compatible(
            &PType::Scalar(ScalarType::Bool),
            &PType::Scalar(ScalarType::U64),
            Some(&Expr::BoolLit(true))
        ));
        assert!(types_compatible(
            &PType::Scalar(ScalarType::U64),
            &PType::Scalar(ScalarType::I64),
            Some(&Expr::IntLit(42))
        ));
    }

    #[test]
    fn f021_shift_uses_shared_operand_width_semantics() {
        let mods = BTreeMap::new();
        let mut ev = ConstEval::new(&mods);
        let u8_shl = ev
            .eval_const_expr(
                "app",
                0,
                &Expr::BinOp(
                    BinOp::Shl,
                    Box::new(Expr::IntLit(128)),
                    Box::new(Expr::IntLit(1)),
                ),
                Some(ScalarType::U8),
                0,
            )
            .expect("128u8 << 1");
        assert_eq!(u8_shl.to_le_bytes(ScalarType::U8).expect("u8"), vec![0x00]);

        let i8_shl = ev
            .eval_const_expr(
                "app",
                0,
                &Expr::BinOp(
                    BinOp::Shl,
                    Box::new(Expr::IntLit(64)),
                    Box::new(Expr::IntLit(1)),
                ),
                Some(ScalarType::I8),
                0,
            )
            .expect("64i8 << 1");
        assert_eq!(i8_shl.to_le_bytes(ScalarType::I8).expect("i8"), vec![0x80]);

        let i8_shr = ev
            .eval_const_expr(
                "app",
                0,
                &Expr::BinOp(
                    BinOp::Shr,
                    Box::new(Expr::UnOp(UnOp::Neg, Box::new(Expr::IntLit(4)))),
                    Box::new(Expr::IntLit(1)),
                ),
                Some(ScalarType::I8),
                0,
            )
            .expect("-4i8 >> 1");
        assert_eq!(i8_shr.to_le_bytes(ScalarType::I8).expect("i8"), vec![0xfe]);

        let oob = ev.eval_const_expr(
            "app",
            0,
            &Expr::BinOp(
                BinOp::Shl,
                Box::new(Expr::IntLit(1)),
                Box::new(Expr::IntLit(8)),
            ),
            Some(ScalarType::U8),
            0,
        );
        assert!(oob.unwrap_err().msg.contains("shift count"));

        let neg = ev.eval_const_expr(
            "app",
            0,
            &Expr::BinOp(
                BinOp::Shl,
                Box::new(Expr::IntLit(1)),
                Box::new(Expr::UnOp(UnOp::Neg, Box::new(Expr::IntLit(1)))),
            ),
            Some(ScalarType::U8),
            0,
        );
        assert!(neg.unwrap_err().msg.contains("shift count"));
    }

    #[test]
    fn f022_div_rem_min_neg_one_overflows_on_operand_width() {
        let mods = BTreeMap::new();
        let mut ev = ConstEval::new(&mods);
        let min_rem = ev.eval_const_expr(
            "app",
            0,
            &Expr::BinOp(
                BinOp::Rem,
                Box::new(Expr::UnOp(UnOp::Neg, Box::new(Expr::IntLit(128)))),
                Box::new(Expr::UnOp(UnOp::Neg, Box::new(Expr::IntLit(1)))),
            ),
            Some(ScalarType::I8),
            0,
        );
        assert!(min_rem.unwrap_err().msg.contains("overflow"));

        let min_div = ev.eval_const_expr(
            "app",
            0,
            &Expr::BinOp(
                BinOp::Div,
                Box::new(Expr::UnOp(UnOp::Neg, Box::new(Expr::IntLit(128)))),
                Box::new(Expr::UnOp(UnOp::Neg, Box::new(Expr::IntLit(1)))),
            ),
            Some(ScalarType::I8),
            0,
        );
        assert!(min_div.unwrap_err().msg.contains("overflow"));

        let near_rem = ev
            .eval_const_expr(
                "app",
                0,
                &Expr::BinOp(
                    BinOp::Rem,
                    Box::new(Expr::UnOp(UnOp::Neg, Box::new(Expr::IntLit(127)))),
                    Box::new(Expr::UnOp(UnOp::Neg, Box::new(Expr::IntLit(1)))),
                ),
                Some(ScalarType::I8),
                0,
            )
            .expect("-127i8 % -1");
        assert_eq!(near_rem.to_le_bytes(ScalarType::I8).expect("i8"), vec![0x00]);

        let zero_div = ev.eval_const_expr(
            "app",
            0,
            &Expr::BinOp(
                BinOp::Rem,
                Box::new(Expr::IntLit(7)),
                Box::new(Expr::IntLit(0)),
            ),
            Some(ScalarType::I8),
            0,
        );
        assert!(zero_div.unwrap_err().msg.contains("zero"));
    }

    #[test]
    fn f031_project_borrow_adapter_uses_shared_cfg_engine() {
        let src_bad = "\
pub fn main() -> u64:
    mut x: u64 := 41
    p: ptr<mut u64> := address_of(x)
    x = 9
    util.inc(p)
    return x
";
        let m_bad = parse_source(src_bad).expect("parse bad");
        let fd_bad = match &m_bad.items[0] {
            Item::Fn(f) => f,
            _ => panic!("expected fn"),
        };
        let mods = BTreeMap::new();
        let err = check_project_fn_borrows(&mods, "app", 0, fd_bad).unwrap_err();
        assert_eq!(err.rc, 1);
        assert!(err.msg.contains("BORROW"), "got: {}", err.msg);

        let src_ok = "\
pub fn main() -> u64:
    mut x: u64 := 41
    p: ptr<mut u64> := address_of(x)
    util.inc(p)
    x = 42
    return x
";
        let m_ok = parse_source(src_ok).expect("parse ok");
        let fd_ok = match &m_ok.items[0] {
            Item::Fn(f) => f,
            _ => panic!("expected fn"),
        };
        assert!(check_project_fn_borrows(&mods, "app", 0, fd_ok).is_ok());
    }
}
