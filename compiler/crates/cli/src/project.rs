//! HOVA v0.4 multi-module project driver (`check-project` / `build-project`).
//!
//! Enforces the frozen I0–I5 contract:
//! - Strict `hova.mod` manifest validation (policy rc 3, schema/entry/root rc 1)
//! - In-memory immutable snapshot + `hova.lock` SHA-256 verification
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

use hova_encode::elf::{emit_elf64_rel_full, validate_elf64_rel_full};
use hova_encode::target::resolve_target;
use hova_ext::{require_authorized, ExtRow};
use hova_frontend::ast::{AssignOp, BinOp, Expr, FnDecl, Item, Module, ScalarType, Stmt, StaticDecl, StructDecl, Type, UnOp};
use hova_frontend::parse_source;
use hova_link::validate_elf64_exec_multi;
use hova_mir::lower_sir_module_to_mir;
use hova_mir::{validate_mir_module, BASELINE64};
use hova_regalloc::linear::{alloc_fn, validate_alloc, AllocConfig, ValidatedAlloc};
use hova_sir::ir::{SirBlock, SirFn, SirInstr, SirModule, SirTerm, StackObjSpec};
use hova_sir::validate_sir_module;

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

struct ProjErr {
    rc: u8,
    msg: String,
}

impl ProjErr {
    fn err(cat: &str, msg: impl Into<String>) -> Self {
        Self {
            rc: 1,
            msg: format!("PROJECT_ERR {}: {}", cat, msg.into()),
        }
    }
    fn policy(msg: impl Into<String>) -> Self {
        Self {
            rc: 3,
            msg: format!("ERR_POLICY {}", msg.into()),
        }
    }
}

// ---------------------------------------------------------------------------
// Manifest & Lock Verification
// ---------------------------------------------------------------------------

const REQUIRED_KEYS: &[&str] = &[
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

fn validate_rel_path(raw: &str, label: &str) -> Result<String, ProjErr> {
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
        return Err(ProjErr::err("MANIFEST", "CRLF line endings forbidden in hova.mod"));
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
            return Err(ProjErr::err("MANIFEST", format!("foreign key '{}' in hova.mod", k)));
        }
        if map.contains_key(k) {
            return Err(ProjErr::err("MANIFEST", format!("duplicate key '{}' in hova.mod", k)));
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

fn find_ld_path() -> Result<PathBuf, ProjErr> {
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

fn collect_snapshot(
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
            if rel_str == "hova.lock" {
                continue;
            }
            let bytes = fs::read(&p)
                .map_err(|e| ProjErr::err("LOCK", format!("read '{}': {}", rel_str, e)))?;
            out.insert(rel_str, bytes);
        }
    }
    Ok(())
}

fn verify_lock(
    manifest_dir: &Path,
    snapshot: &BTreeMap<String, Vec<u8>>,
) -> Result<PathBuf, ProjErr> {
    let lock_path = manifest_dir.join("hova.lock");
    let lock_meta = fs::symlink_metadata(&lock_path)
        .map_err(|_| ProjErr::err("LOCK", "missing hova.lock"))?;
    if lock_meta.file_type().is_symlink() || !lock_meta.is_file() {
        return Err(ProjErr::err("LOCK", "hova.lock must be a regular file"));
    }
    let lock_bytes = fs::read(&lock_path)
        .map_err(|e| ProjErr::err("LOCK", format!("cannot read hova.lock: {}", e)))?;
    let lock_text = String::from_utf8(lock_bytes)
        .map_err(|_| ProjErr::err("LOCK", "hova.lock is not valid UTF-8"))?;
    if !lock_text.ends_with('\n') || lock_text.contains('\r') {
        return Err(ProjErr::err("LOCK", "hova.lock must use LF endings with trailing LF"));
    }

    let mut expected: BTreeMap<String, String> = BTreeMap::new();
    for line in lock_text[..lock_text.len() - 1].split('\n') {
        let (k, v) = line
            .split_once('=')
            .ok_or_else(|| ProjErr::err("LOCK", "malformed line in hova.lock"))?;
        if expected.insert(k.to_string(), v.to_string()).is_some() {
            return Err(ProjErr::err("LOCK", format!("duplicate lock key '{}'", k)));
        }
    }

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

    if actual.len() != expected.len() {
        return Err(ProjErr::err("LOCK", "hova.lock file set mismatch"));
    }
    for (k, av) in &actual {
        match expected.get(k) {
            Some(ev) if ev == av => {}
            Some(_) => {
                return Err(ProjErr::err("LOCK", format!("hash mismatch for '{}'", k)));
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
    id: String,            // e.g. "app", "math", "math.core"
    files: Vec<FileAst>,
    structs: BTreeMap<String, (StructDecl, usize)>, // name -> (decl, file_idx)
    fns: BTreeMap<String, (FnDecl, usize)>,         // name -> (decl, file_idx)
    statics: BTreeMap<String, (StaticDecl, usize)>, // name -> (decl, file_idx)
    externs: BTreeMap<String, (hova_frontend::ast::ExternFnDecl, usize)>,
}

fn discover_module_files(
    snapshot: &BTreeMap<String, Vec<u8>>,
    dir_prefix: &str,
) -> Vec<(String, Vec<u8>)> {
    let prefix = format!("{}/", dir_prefix);
    let mut out = Vec::new();
    for (k, v) in snapshot {
        if let Some(rest) = k.strip_prefix(&prefix) {
            if !rest.contains('/') && rest.ends_with(".hova") {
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
    let mut fns: BTreeMap<String, (FnDecl, usize)> = BTreeMap::new();
    let mut statics: BTreeMap<String, (StaticDecl, usize)> = BTreeMap::new();
    let mut externs: BTreeMap<String, (hova_frontend::ast::ExternFnDecl, usize)> = BTreeMap::new();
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
                Item::Const(_) => {}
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
        files,
        structs,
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

fn mangle_mod(mod_id: &str) -> String {
    mod_id.replace('.', "_")
}

fn mangle_fn(mod_id: &str, fn_name: &str) -> String {
    format!("__hova_m_{}__f_{}", mangle_mod(mod_id), fn_name)
}

fn mangle_static(mod_id: &str, name: &str) -> String {
    format!("__hova_m_{}__s_{}", mangle_mod(mod_id), name)
}

// ---------------------------------------------------------------------------
// Type representation & layout for v0.4 cross-module checking & lowering
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
enum PType {
    Scalar(ScalarType),
    Ptr { is_mut: bool, inner: Box<PType> },
    Struct { mod_id: String, name: String },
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
                if let Some((sd, fidx)) = mods.get(mod_id).and_then(|m| m.structs.get(name)) {
                    let mut off = 0usize;
                    for (_, fty) in &sd.fields {
                        if let Ok(pt) = resolve_type(mods, mod_id, *fidx, fty) {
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
                    off
                } else {
                    0
                }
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
                if let Some((sd, fidx)) = mods.get(mod_id).and_then(|m| m.structs.get(name)) {
                    sd.fields
                        .iter()
                        .filter_map(|(_, fty)| resolve_type(mods, mod_id, *fidx, fty).ok())
                        .map(|pt| pt.byte_align(mods))
                        .max()
                        .unwrap_or(1)
                } else {
                    1
                }
            }
        }
    }
}

fn struct_field_offset(
    mods: &BTreeMap<String, ModUnit>,
    mod_id: &str,
    name: &str,
    field: &str,
) -> Option<(u32, PType)> {
    let (sd, fidx) = mods.get(mod_id)?.structs.get(name)?;
    let mut off = 0usize;
    for (fname, fty) in &sd.fields {
        let pt = resolve_type(mods, mod_id, *fidx, fty).ok()?;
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
                    mod_id: tmod.to_string(),
                    name: tname.to_string(),
                })
            } else {
                let target = &mods[cur_mod];
                if target.structs.contains_key(full) {
                    Ok(PType::Struct {
                        mod_id: cur_mod.to_string(),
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

fn eval_static_expr(e: &Expr, ty: ScalarType) -> Result<i128, ProjErr> {
    match e {
        Expr::IntLit(n) => Ok(*n as i128),
        Expr::BoolLit(b) => Ok(if *b { 1 } else { 0 }),
        Expr::UnOp(UnOp::Neg, inner) => {
            let v = eval_static_expr(inner, ty)?;
            Ok(-v)
        }
        Expr::BinOp(op, l, r) => {
            let a = eval_static_expr(l, ty)?;
            let b = eval_static_expr(r, ty)?;
            match op {
                BinOp::Add => a.checked_add(b).ok_or_else(|| ProjErr::err("CONST", "add overflow")),
                BinOp::Sub => a.checked_sub(b).ok_or_else(|| ProjErr::err("CONST", "sub overflow")),
                BinOp::Mul => a.checked_mul(b).ok_or_else(|| ProjErr::err("CONST", "mul overflow")),
                BinOp::Div => {
                    if b == 0 {
                        Err(ProjErr::err("CONST", "div by zero"))
                    } else {
                        Ok(a / b)
                    }
                }
                BinOp::Rem => {
                    if b == 0 {
                        Err(ProjErr::err("CONST", "rem by zero"))
                    } else {
                        Ok(a % b)
                    }
                }
                BinOp::BitAnd => Ok(a & b),
                BinOp::BitOr => Ok(a | b),
                BinOp::BitXor => Ok(a ^ b),
                _ => Err(ProjErr::err("CONST", "unsupported operator in static initializer")),
            }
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

fn check_project_semantics(
    manifest: &Manifest,
    mods: &BTreeMap<String, ModUnit>,
    order: &[String],
) -> Result<(BTreeMap<String, i128>, String, bool), ProjErr> {
    let mut export_syms: BTreeMap<String, String> = BTreeMap::new();
    let mut static_vals: BTreeMap<String, i128> = BTreeMap::new();

    // 1. Validate exports, extern ABIs, and static initializers across all reachable modules.
    for mod_id in order {
        let m = &mods[mod_id];
        for (ex_name, (ex, _)) in &m.externs {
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
            let rty = resolve_type(mods, mod_id, 0, &ex.ret_ty)?;
            if !matches!(rty, PType::Scalar(ScalarType::Void)) && !rty.is_one_word_abi() {
                return Err(ProjErr::err(
                    "ABI",
                    format!("unsupported extern return type on '{}'", ex_name),
                ));
            }
            for p in &ex.params {
                let pty = resolve_type(mods, mod_id, 0, &p.ty)?;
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
        for (st_name, (st, _)) in &m.statics {
            let st_ty = st.ty.as_scalar().ok_or_else(|| {
                ProjErr::err("CONST", format!("non-scalar static '{}' unsupported", st_name))
            })?;
            let val = eval_static_expr(&st.init, st_ty)?;
            static_vals.insert(format!("{}.{}", mod_id, st_name), val);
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
        (mangle_fn(emod, efn), false)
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
                mangle_fn(mod_id, fname)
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
            let mut locals: BTreeMap<String, (PType, bool)> = BTreeMap::new();
            for p in &fd.params {
                let pty = resolve_type(mods, mod_id, *fidx, &p.ty)?;
                locals.insert(p.name.clone(), (pty, false));
            }
            let ret_ty = sigs[&(mod_id.clone(), fname.clone())].ret.clone();
            check_block(mods, &sigs, mod_id, *fidx, &fd.body, &mut locals, &ret_ty, false, fd.is_raw)?;
        }
    }

    Ok((static_vals, entry_sym, is_raw_entry))
}

#[allow(clippy::too_many_arguments)]
fn check_expr_ty(
    mods: &BTreeMap<String, ModUnit>,
    sigs: &BTreeMap<(String, String), FnSigInfo>,
    cur_mod: &str,
    file_idx: usize,
    e: &Expr,
    locals: &BTreeMap<String, (PType, bool)>,
    in_unsafe: bool,
    is_raw: bool,
) -> Result<PType, ProjErr> {
    match e {
        Expr::IntLit(_) => Ok(PType::Scalar(ScalarType::U64)),
        Expr::BoolLit(_) => Ok(PType::Scalar(ScalarType::Bool)),
        Expr::Var(name) => {
            if let Some((ty, _)) = locals.get(name) {
                return Ok(ty.clone());
            }
            if let Some((st, _)) = mods[cur_mod].statics.get(name) {
                if st.is_mut && !in_unsafe {
                    return Err(ProjErr::err(
                        "UNSAFE",
                        format!("reading static mut '{}' requires unsafe", name),
                    ));
                }
                return resolve_type(mods, cur_mod, file_idx, &st.ty);
            }
            Err(ProjErr::err("NAME", format!("unknown identifier '{}'", name)))
        }
        Expr::StructLit { name, fields } => {
            let (tmod, tname) = if let Some((tm, tn)) = name.rsplit_once('.') {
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
                (tm, tn)
            } else {
                if !mods[cur_mod].structs.contains_key(name) {
                    return Err(ProjErr::err("NAME", format!("unknown struct '{}'", name)));
                }
                (cur_mod, name.as_str())
            };
            for (_, fval) in fields {
                check_expr_ty(mods, sigs, cur_mod, file_idx, fval, locals, in_unsafe, is_raw)?;
            }
            Ok(PType::Struct {
                mod_id: tmod.to_string(),
                name: tname.to_string(),
            })
        }
        Expr::Field(base, fname) => {
            let bty = check_expr_ty(mods, sigs, cur_mod, file_idx, base, locals, in_unsafe, is_raw)?;
            match bty {
                PType::Struct { mod_id, name } => struct_field_offset(mods, &mod_id, &name, fname)
                    .map(|(_, fty)| fty)
                    .ok_or_else(|| ProjErr::err("NAME", format!("unknown field '{}'", fname))),
                _ => Err(ProjErr::err("TYPE", "field access on non-struct")),
            }
        }
        Expr::UnOp(UnOp::Neg, inner) => {
            check_expr_ty(mods, sigs, cur_mod, file_idx, inner, locals, in_unsafe, is_raw)
        }
        Expr::UnOp(UnOp::BitNot, inner) => {
            check_expr_ty(mods, sigs, cur_mod, file_idx, inner, locals, in_unsafe, is_raw)
        }
        Expr::UnOp(UnOp::LogNot, _) => Ok(PType::Scalar(ScalarType::Bool)),
        Expr::BinOp(op, l, r) => {
            let lt = check_expr_ty(mods, sigs, cur_mod, file_idx, l, locals, in_unsafe, is_raw)?;
            let _rt = check_expr_ty(mods, sigs, cur_mod, file_idx, r, locals, in_unsafe, is_raw)?;
            match op {
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::And | BinOp::Or => {
                    Ok(PType::Scalar(ScalarType::Bool))
                }
                _ => Ok(lt),
            }
        }
        Expr::Cast(inner, dst) => {
            let _ = check_expr_ty(mods, sigs, cur_mod, file_idx, inner, locals, in_unsafe, is_raw)?;
            Ok(PType::Scalar(*dst))
        }
        Expr::Call(segs, args) => {
            if segs.len() == 1 {
                let name = &segs[0];
                if name == "address_of" {
                    if args.len() != 1 {
                        return Err(ProjErr::err("TYPE", "address_of expects 1 argument"));
                    }
                    if let Expr::Var(v) = &args[0] {
                        let (ty, is_mut) = locals
                            .get(v)
                            .ok_or_else(|| ProjErr::err("NAME", format!("unknown var '{}'", v)))?;
                        return Ok(PType::Ptr {
                            is_mut: *is_mut,
                            inner: Box::new(ty.clone()),
                        });
                    }
                    return Err(ProjErr::err("TYPE", "address_of expects a local place"));
                }
                if name == "load" {
                    if args.len() != 1 {
                        return Err(ProjErr::err("TYPE", "load expects 1 argument"));
                    }
                    let pt = check_expr_ty(mods, sigs, cur_mod, file_idx, &args[0], locals, in_unsafe, is_raw)?;
                    return match pt {
                        PType::Ptr { inner, .. } => Ok(*inner),
                        _ => Err(ProjErr::err("TYPE", "load expects a pointer")),
                    };
                }
                if name == "store" {
                    if args.len() != 2 {
                        return Err(ProjErr::err("TYPE", "store expects 2 arguments"));
                    }
                    let pt = check_expr_ty(mods, sigs, cur_mod, file_idx, &args[0], locals, in_unsafe, is_raw)?;
                    let _ = check_expr_ty(mods, sigs, cur_mod, file_idx, &args[1], locals, in_unsafe, is_raw)?;
                    return match pt {
                        PType::Ptr { is_mut: true, .. } => Ok(PType::Scalar(ScalarType::Void)),
                        _ => Err(ProjErr::err("WRITE", "store expects a mutable pointer")),
                    };
                }
                if name == "raw_exit" {
                    if !is_raw {
                        return Err(ProjErr::err("ENTRY", "raw_exit is only allowed inside raw entry"));
                    }
                    if args.len() != 1 {
                        return Err(ProjErr::err("TYPE", "raw_exit expects 1 argument"));
                    }
                    let _ = check_expr_ty(mods, sigs, cur_mod, file_idx, &args[0], locals, in_unsafe, is_raw)?;
                    return Ok(PType::Scalar(ScalarType::Void));
                }
                let sig = sigs
                    .get(&(cur_mod.to_string(), name.clone()))
                    .ok_or_else(|| ProjErr::err("NAME", format!("unknown function '{}'", name)))?;
                check_call_args(mods, sigs, cur_mod, file_idx, name, sig, args, locals, in_unsafe, is_raw)?;
                Ok(sig.ret.clone())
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
                check_call_args(mods, sigs, cur_mod, file_idx, fn_name, sig, args, locals, in_unsafe, is_raw)?;
                Ok(sig.ret.clone())
            }
        }
        _ => Err(ProjErr::err("TYPE", "unsupported expression in v0.4 project mode")),
    }
}

#[allow(clippy::too_many_arguments)]
fn check_call_args(
    mods: &BTreeMap<String, ModUnit>,
    sigs: &BTreeMap<(String, String), FnSigInfo>,
    cur_mod: &str,
    file_idx: usize,
    name: &str,
    sig: &FnSigInfo,
    args: &[Expr],
    locals: &BTreeMap<String, (PType, bool)>,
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
        let arg_ty = check_expr_ty(mods, sigs, cur_mod, file_idx, arg, locals, in_unsafe, is_raw)?;
        let ok = match (&arg_ty, param_ty) {
            (PType::Scalar(ScalarType::U64), PType::Scalar(ScalarType::I64))
                if matches!(arg, Expr::IntLit(_) | Expr::UnOp(UnOp::Neg, _)) =>
            {
                true
            }
            (PType::Scalar(ScalarType::Bool), PType::Scalar(ScalarType::U64 | ScalarType::I64)) => false,
            (a, b) => a == b,
        };
        if !ok {
            return Err(ProjErr::err(
                "TYPE",
                format!("call '{}' arg {} type mismatch: got {:?}, expected {:?}", name, i, arg_ty, param_ty),
            ));
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn check_block(
    mods: &BTreeMap<String, ModUnit>,
    sigs: &BTreeMap<(String, String), FnSigInfo>,
    cur_mod: &str,
    file_idx: usize,
    stmts: &[Stmt],
    locals: &mut BTreeMap<String, (PType, bool)>,
    ret_ty: &PType,
    in_unsafe: bool,
    is_raw: bool,
) -> Result<(), ProjErr> {
    for st in stmts {
        match st {
            Stmt::Decl { is_mut, name, ty, init } => {
                let final_ty = match (ty, init) {
                    (Some(t), Some(e)) => {
                        let pt = resolve_type(mods, cur_mod, file_idx, t)?;
                        let _ = check_expr_ty(mods, sigs, cur_mod, file_idx, e, locals, in_unsafe, is_raw)?;
                        pt
                    }
                    (None, Some(e)) => {
                        check_expr_ty(mods, sigs, cur_mod, file_idx, e, locals, in_unsafe, is_raw)?
                    }
                    (Some(t), None) => resolve_type(mods, cur_mod, file_idx, t)?,
                    (None, None) => return Err(ProjErr::err("TYPE", "declaration needs type or init")),
                };
                locals.insert(name.clone(), (final_ty, *is_mut));
            }
            Stmt::Assign { name, val, .. } => {
                let _ = check_expr_ty(mods, sigs, cur_mod, file_idx, val, locals, in_unsafe, is_raw)?;
                if let Some((_, is_mut)) = locals.get(name) {
                    if !*is_mut {
                        return Err(ProjErr::err("WRITE", format!("cannot assign immutable local '{}'", name)));
                    }
                } else if let Some((st_decl, _)) = mods[cur_mod].statics.get(name) {
                    if !st_decl.is_mut {
                        return Err(ProjErr::err("WRITE", format!("cannot assign immutable static '{}'", name)));
                    }
                    if !in_unsafe {
                        return Err(ProjErr::err("UNSAFE", format!("writing static mut '{}' requires unsafe", name)));
                    }
                } else {
                    return Err(ProjErr::err("NAME", format!("unknown variable '{}'", name)));
                }
            }
            Stmt::Unsafe(body) => {
                check_block(mods, sigs, cur_mod, file_idx, body, locals, ret_ty, true, is_raw)?;
            }
            Stmt::If { branches, else_body } => {
                for (cond, body) in branches {
                    let _ = check_expr_ty(mods, sigs, cur_mod, file_idx, cond, locals, in_unsafe, is_raw)?;
                    let mut sub = locals.clone();
                    check_block(mods, sigs, cur_mod, file_idx, body, &mut sub, ret_ty, in_unsafe, is_raw)?;
                }
                if let Some(eb) = else_body {
                    let mut sub = locals.clone();
                    check_block(mods, sigs, cur_mod, file_idx, eb, &mut sub, ret_ty, in_unsafe, is_raw)?;
                }
            }
            Stmt::Call { callee, args } => {
                let _ = check_expr_ty(
                    mods,
                    sigs,
                    cur_mod,
                    file_idx,
                    &Expr::Call(callee.clone(), args.clone()),
                    locals,
                    in_unsafe,
                    is_raw,
                )?;
            }
            Stmt::Return(Some(e)) => {
                let _ = check_expr_ty(mods, sigs, cur_mod, file_idx, e, locals, in_unsafe, is_raw)?;
            }
            Stmt::Return(None) => {}
            _ => {}
        }
    }
    Ok(())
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

struct ModLower<'a> {
    mods: &'a BTreeMap<String, ModUnit>,
    cur_mod: &'a str,
    file_idx: usize,
    is_raw_entry: bool,
    raw_entry_mod: &'a str,
    raw_entry_fn: &'a str,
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
    fn new(
        mods: &'a BTreeMap<String, ModUnit>,
        cur_mod: &'a str,
        file_idx: usize,
        is_raw_entry: bool,
        raw_entry_mod: &'a str,
        raw_entry_fn: &'a str,
    ) -> Self {
        Self {
            mods,
            cur_mod,
            file_idx,
            is_raw_entry,
            raw_entry_mod,
            raw_entry_fn,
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

    fn resolve_callee_sym(&self, segs: &[String]) -> String {
        if segs.len() == 1 {
            let name = &segs[0];
            if self.mods[self.cur_mod].externs.contains_key(name) {
                return name.clone();
            }
            if let Some((fd, _)) = self.mods[self.cur_mod].fns.get(name) {
                if self.is_raw_entry && self.cur_mod == self.raw_entry_mod && name == self.raw_entry_fn {
                    return String::from("_start");
                }
                if let Some(ref sym) = fd.export_sym {
                    return sym.clone();
                }
                return mangle_fn(self.cur_mod, name);
            }
            name.clone()
        } else {
            let tmod = segs[..segs.len() - 1].join(".");
            let fname = &segs[segs.len() - 1];
            if let Some(tm) = self.mods.get(&tmod) {
                if let Some((fd, _)) = tm.fns.get(fname) {
                    if let Some(ref sym) = fd.export_sym {
                        return sym.clone();
                    }
                }
            }
            mangle_fn(&tmod, fname)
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
                        let st = &self.mods[self.cur_mod].statics[name].0;
                        let sc = st.ty.as_scalar().unwrap_or(ScalarType::U64);
                        let addr = self.fresh_slot();
                        self.emit(SirInstr::AddrOfGlobal {
                            dst: addr,
                            sym: mangle_static(self.cur_mod, name),
                            orig: 0,
                        });
                        let d = self.fresh_slot();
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
                let (tmod, tname) = if let Some((tm, tn)) = name.rsplit_once('.') {
                    (tm.to_string(), tn.to_string())
                } else {
                    (self.cur_mod.to_string(), name.clone())
                };
                let sty = PType::Struct {
                    mod_id: tmod.clone(),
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
                    let (off, fty) = struct_field_offset(self.mods, &tmod, &tname, fname)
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
                    let d = self.fresh_slot();
                    self.emit(SirInstr::ConstInt {
                        dst: d,
                        ty: ScalarType::I64,
                        val: -(*n as i128),
                        orig: 0,
                    });
                    return Ok((Some(d), PType::Scalar(ScalarType::I64)));
                }
                let (v, ty) = self.lower_expr(inner)?;
                let s = v.unwrap();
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
                    reason: hova_semantic::TrapReason::Overflow,
                    orig: 0,
                });
                self.switch_bb(ok_bb);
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
                        reason: hova_semantic::TrapReason::Overflow,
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
                    let d = self.fresh_slot();
                    self.emit(SirInstr::LoadMem {
                        dst: d,
                        addr: p.unwrap(),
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
                        addr: p.unwrap(),
                        offset: 0,
                        src: v.unwrap(),
                        ty: sc,
                        orig: 0,
                    });
                    return Ok((None, PType::Scalar(ScalarType::Void)));
                }
                if segs.len() == 1 && segs[0] == "raw_exit" {
                    let (c, _) = self.lower_expr(&args[0])?;
                    self.seal(SirTerm::RawExit {
                        code: c.unwrap(),
                        orig: 0,
                    });
                    return Ok((None, PType::Scalar(ScalarType::Void)));
                }

                let callee_sym = self.resolve_callee_sym(segs);
                let ret_ty = self.lookup_call_ret(segs);
                let mut arg_slots = Vec::new();
                for a in args {
                    let (av, _) = self.lower_expr(a)?;
                    arg_slots.push(av.unwrap());
                }
                let dst = if matches!(ret_ty, PType::Scalar(ScalarType::Void)) {
                    None
                } else {
                    Some(self.fresh_slot())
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
                    } else if *is_mut {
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
                        let st = &self.mods[self.cur_mod].statics[name].0;
                        let sc = st.ty.as_scalar().unwrap_or(ScalarType::U64);
                        let addr = self.fresh_slot();
                        self.emit(SirInstr::AddrOfGlobal {
                            dst: addr,
                            sym: mangle_static(self.cur_mod, name),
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
                _ => {}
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
            reason: hova_semantic::TrapReason::Overflow,
            orig: 0,
        });
        ctx.switch_bb(ok_bb);
    }
    res
}

fn lower_module_to_sir(
    mods: &BTreeMap<String, ModUnit>,
    mod_id: &str,
    static_vals: &BTreeMap<String, i128>,
    is_raw_entry: bool,
    raw_entry_mod: &str,
    raw_entry_fn: &str,
) -> Result<(SirModule, Vec<ModuleFnMeta>, Vec<StaticDataSpec>), ProjErr> {
    let m = &mods[mod_id];
    let mut sir_fns = Vec::new();
    let mut fn_metas = Vec::new();

    for (fname, (fd, fidx)) in &m.fns {
        let mut ctx = ModLower::new(mods, mod_id, *fidx, is_raw_entry, raw_entry_mod, raw_entry_fn);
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
            mangle_fn(mod_id, fname)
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
        let key = format!("{}.{}", mod_id, st_name);
        let val = static_vals.get(&key).copied().unwrap_or(0);
        let bytes = (val as u64).to_le_bytes().to_vec();
        statics.push(StaticDataSpec {
            elf_sym: mangle_static(mod_id, st_name),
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

fn write_evidence_copy(evidence_dir: &Path, ld_inputs: &[PathBuf]) {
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

fn atomic_publish(out_path: &Path, bytes: &[u8], executable: bool) -> Result<(), ProjErr> {
    let parent = out_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)
        .map_err(|e| ProjErr::err("IO", format!("cannot create output dir: {}", e)))?;
    let tmp_name = format!(
        ".hova_tmp_{}_{}",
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

fn parse_project_args(args: &[String], require_out: bool) -> Result<(PathBuf, Option<PathBuf>), ProjErr> {
    let mut manifest: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "-o" && i + 1 < args.len() {
            out = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if manifest.is_none() {
            manifest = Some(PathBuf::from(&args[i]));
            i += 1;
        } else {
            return Err(ProjErr::err("CLI", format!("unexpected argument '{}'", args[i])));
        }
    }
    let m = manifest.ok_or_else(|| ProjErr::err("CLI", "missing path to hova.mod"))?;
    if require_out && out.is_none() {
        return Err(ProjErr::err("CLI", "missing -o OUTPUT"));
    }
    Ok((m, out))
}

fn run_project_inner(args: &[String], do_build: bool) -> Result<(), ProjErr> {
    let (manifest_path, out_path) = parse_project_args(args, do_build)?;
    let manifest_abs = fs::canonicalize(&manifest_path)
        .map_err(|e| ProjErr::err("MANIFEST", format!("cannot open manifest: {}", e)))?;
    let manifest_dir = manifest_abs
        .parent()
        .ok_or_else(|| ProjErr::err("MANIFEST", "manifest has no parent dir"))?;
    let manifest_bytes = fs::read(&manifest_abs)
        .map_err(|e| ProjErr::err("MANIFEST", format!("cannot read manifest: {}", e)))?;
    let manifest_text = String::from_utf8(manifest_bytes)
        .map_err(|_| ProjErr::err("MANIFEST", "hova.mod is not valid UTF-8"))?;

    // 1. Validate manifest (policy rc 3, schema/entry/root rc 1).
    let manifest = parse_manifest(&manifest_text)?;

    // 2. Snapshot project directory & verify hova.lock (all subsequent reads use snapshot).
    let mut snapshot: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    collect_snapshot(manifest_dir, manifest_dir, &mut snapshot)?;
    let ld_path = verify_lock(manifest_dir, &snapshot)?;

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
    let (static_vals, entry_sym, is_raw_entry) =
        check_project_semantics(&manifest, &mods, &order)?;

    if !do_build {
        return Ok(());
    }

    // 5. Separate compilation: one validated ET_REL object per reachable module.
    let target = resolve_target(&manifest.target)
        .map_err(|e| ProjErr::policy(format!("target error: {:?}", e)))?;
    let stage = env::temp_dir().join(format!("hova_proj_{}", std::process::id()));
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage)
        .map_err(|e| ProjErr::err("IO", format!("cannot create stage dir: {}", e)))?;

    let mut ld_inputs: Vec<PathBuf> = Vec::new();
    let cfg = AllocConfig::default();

    for mod_id in &order {
        let (sir, mut fn_metas, statics) = lower_module_to_sir(
            &mods,
            mod_id,
            &static_vals,
            is_raw_entry,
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

        let obj_path = stage.join(format!("{}.o", mangle_mod(mod_id)));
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
        if let Ok(ev) = env::var("HOVA_EVIDENCE_DIR") {
            if !ev.is_empty() {
                write_evidence_copy(Path::new(&ev), &ld_inputs);
            }
        }
        atomic_publish(&out_p, &lib_bytes, false)?;
        let _ = fs::remove_dir_all(&stage);
        return Ok(());
    }

    // Executable: emit `_start.o` for normal entry, write declared native `.o` from snapshot.
    if !is_raw_entry {
        let stub_spec = emit_project_start_stub_obj(&entry_sym);
        let stub_bytes = emit_elf64_rel_full(&stub_spec);
        validate_elf64_rel_full(&stub_bytes)
            .map_err(|e| ProjErr::err("ELF_REL", format!("start stub: {:?}", e)))?;
        let stub_path = stage.join("_start.o");
        fs::write(&stub_path, &stub_bytes)
            .map_err(|e| ProjErr::err("IO", format!("write _start.o: {}", e)))?;
        ld_inputs.insert(0, stub_path);
    }
    for nat in &manifest.native {
        let bytes = snapshot
            .get(nat)
            .ok_or_else(|| ProjErr::err("LOCK", format!("native object '{}' missing from snapshot", nat)))?;
        let nat_path = stage.join(
            Path::new(nat)
                .file_name()
                .ok_or_else(|| ProjErr::err("ROOT", "bad native filename"))?,
        );
        fs::write(&nat_path, bytes)
            .map_err(|e| ProjErr::err("IO", format!("write native obj: {}", e)))?;
        ld_inputs.push(nat_path);
    }

    if let Ok(ev) = env::var("HOVA_EVIDENCE_DIR") {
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

pub fn run_check_project(args: &[String]) -> ExitCode {
    match run_project_inner(args, false) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", e.msg);
            ExitCode::from(e.rc)
        }
    }
}

pub fn run_build_project(args: &[String]) -> ExitCode {
    match run_project_inner(args, true) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", e.msg);
            ExitCode::from(e.rc)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
