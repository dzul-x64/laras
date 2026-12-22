//! v0.9 alpha user path: `laras new` and `laras lock`.
//!
//! Both commands write only into the user's project directory and share the
//! lock computation with `check-project`/`build-project` (project::computed_lock),
//! so a lock written here is exactly the lock those commands verify.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use crate::manifest::{self, Manifest};
use crate::project::{approval_inputs, collect_snapshot, computed_lock, ProjErr};
use crate::sysroot::{resolve_sysroot, verify_and_collect_sysroot};
use crate::v05::parse_v05_manifest;

const ALPHA_MANIFEST: &str = "\
# Laras project manifest.
profile = \"0.5\"
target = \"baseline64\"
os = \"linux\"
abi = \"sysv64\"
features = \"\"
opt = \"none\"
root = \"src\"
kind = \"exe\"
entry = \"app.main\"
policy = \"experimental\"
dep = []
native = []
caps = [\"stdout\"]
";

const ALPHA_MAIN: &str = "\
import linux
pub fn main() -> u64:
    mut b: [u8; 14] := [72, 101, 108, 108, 111, 44, 32, 76, 65, 82, 65, 83, 33, 10]
    match linux.write_all(linux.stdout(), slice(b, 0, 14)):
        ok(n):
            return 0
        err(e):
            return 1
";

fn parse_args(args: &[String], usage: &str) -> Result<(PathBuf, Option<PathBuf>), ProjErr> {
    let mut target: Option<PathBuf> = None;
    let mut sysroot: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "--sysroot" && i + 1 < args.len() {
            sysroot = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if target.is_none() {
            target = Some(PathBuf::from(&args[i]));
            i += 1;
        } else {
            return Err(ProjErr::err(
                "CLI",
                format!("unexpected argument '{}'", args[i]),
            ));
        }
    }
    target
        .map(|t| (t, sysroot))
        .ok_or_else(|| ProjErr::err("CLI", usage))
}

fn finish(r: Result<(), ProjErr>) -> ExitCode {
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{}", e.msg);
            ExitCode::from(e.rc)
        }
    }
}

fn write_new(path: &Path, data: &[u8]) -> Result<(), ProjErr> {
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o644)
        .open(path)
        .map_err(|e| ProjErr::err("IO", format!("cannot create '{}': {}", path.display(), e)))?;
    f.write_all(data)
        .map_err(|e| ProjErr::err("IO", format!("cannot write '{}': {}", path.display(), e)))?;
    f.sync_all()
        .map_err(|e| ProjErr::err("IO", format!("cannot sync '{}': {}", path.display(), e)))
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<(), ProjErr> {
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() {
            return Err(ProjErr::err(
                "LOCK",
                format!("refusing to write through symlink '{}'", path.display()),
            ));
        }
        if !meta.is_file() {
            return Err(ProjErr::err(
                "LOCK",
                format!("'{}' is not a regular file", path.display()),
            ));
        }
    }
    let parent = path
        .parent()
        .ok_or_else(|| ProjErr::err("LOCK", "lock path has no parent directory"))?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = parent.join(format!(".laras.lock.tmp-{}-{}", std::process::id(), stamp));
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o644)
        .open(&tmp)
        .map_err(|e| ProjErr::err("LOCK", format!("cannot create temp lock: {}", e)))?;
    let result = (|| {
        f.write_all(data)
            .map_err(|e| ProjErr::err("LOCK", format!("cannot write temp lock: {}", e)))?;
        f.sync_all()
            .map_err(|e| ProjErr::err("LOCK", format!("cannot sync temp lock: {}", e)))?;
        drop(f);
        fs::rename(&tmp, path)
            .map_err(|e| ProjErr::err("LOCK", format!("cannot publish lock: {}", e)))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub(crate) fn write_lock(
    dir: &Path,
    sysroot_opt: Option<&Path>,
    manifest: &Manifest,
) -> Result<(), ProjErr> {
    let sysroot = resolve_sysroot(sysroot_opt)?;
    let sysroot_files = verify_and_collect_sysroot(&sysroot)?;
    let mut snapshot: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    collect_snapshot(dir, dir, &mut snapshot)?;
    for (k, v) in sysroot_files {
        snapshot.insert(k, v);
    }
    let approved = approval_inputs(&snapshot, &manifest.dep, &manifest.native);
    let (actual, _ld) = computed_lock(&approved)?;
    let mut text = String::new();
    for (k, v) in &actual {
        text.push_str(k);
        text.push('=');
        text.push_str(v);
        text.push('\n');
    }
    atomic_write(&dir.join("laras.lock"), text.as_bytes())
}

fn populate(dir: &Path, sysroot_opt: Option<&Path>) -> Result<(), ProjErr> {
    fs::create_dir_all(dir.join("src/app"))
        .map_err(|e| ProjErr::err("IO", format!("cannot create project dirs: {}", e)))?;
    write_new(&dir.join("laras.toml"), ALPHA_MANIFEST.as_bytes())?;
    write_new(&dir.join("src/app/main.laras"), ALPHA_MAIN.as_bytes())?;
    let m = manifest::parse_text(ALPHA_MANIFEST, manifest::ManifestFormat::Toml)?;
    write_lock(dir, sysroot_opt, &m)
}

fn new_inner(args: &[String]) -> Result<(), ProjErr> {
    let (dir, sysroot_opt) = parse_args(args, "usage: laras new <dir> [--sysroot <dir>]")?;
    match fs::symlink_metadata(&dir) {
        Ok(_) => {
            return Err(ProjErr::err(
                "IO",
                format!("destination '{}' already exists", dir.display()),
            ))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => {
            return Err(ProjErr::err(
                "IO",
                format!("cannot inspect '{}': {}", dir.display(), e),
            ))
        }
    }
    let parent = match dir.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    };
    if !parent.is_dir() {
        return Err(ProjErr::err(
            "IO",
            format!("parent directory '{}' does not exist", parent.display()),
        ));
    }
    fs::create_dir(&dir)
        .map_err(|e| ProjErr::err("IO", format!("cannot create '{}': {}", dir.display(), e)))?;
    if let Err(e) = populate(&dir, sysroot_opt.as_deref()) {
        let _ = fs::remove_file(dir.join("laras.lock"));
        let _ = fs::remove_file(dir.join("src/app/main.laras"));
        let _ = fs::remove_file(dir.join("laras.toml"));
        let _ = fs::remove_dir(dir.join("src/app"));
        let _ = fs::remove_dir(dir.join("src"));
        let _ = fs::remove_dir(&dir);
        return Err(e);
    }
    println!("NEW_OK {}", dir.display());
    Ok(())
}

fn lock_inner(args: &[String]) -> Result<(), ProjErr> {
    let mut target: Option<PathBuf> = None;
    let mut sysroot: Option<PathBuf> = None;
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "--sysroot" && i + 1 < args.len() {
            sysroot = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if target.is_none() {
            target = Some(PathBuf::from(&args[i]));
            i += 1;
        } else {
            return Err(ProjErr::err(
                "CLI",
                format!("unexpected argument '{}'", args[i]),
            ));
        }
    }
    let (manifest, manifest_path) = match target {
        None => manifest::discover(Path::new("."))?,
        Some(p) if p.is_dir() => manifest::discover(&p)?,
        Some(p) => (manifest::parse_path(&p)?, p),
    };
    let manifest_abs = fs::canonicalize(&manifest_path)
        .map_err(|e| ProjErr::err("MANIFEST", format!("cannot open manifest: {}", e)))?;
    let dir = manifest_abs
        .parent()
        .ok_or_else(|| ProjErr::err("MANIFEST", "manifest has no parent dir"))?;
    let legacy = manifest.to_legacy_text();
    if manifest.profile == "0.5" {
        parse_v05_manifest(&legacy)?;
    } else if manifest.profile == "0.6" {
        crate::v06::parse_v06_manifest(&legacy)?;
    } else {
        return Err(ProjErr::err(
            "MANIFEST",
            format!("unsupported profile '{}'", manifest.profile),
        ));
    }
    write_lock(dir, sysroot.as_deref(), &manifest)?;
    println!("LOCK_OK {}", dir.join("laras.lock").display());
    Ok(())
}

pub fn run_new(args: &[String]) -> ExitCode {
    finish(new_inner(args))
}

pub fn run_lock(args: &[String]) -> ExitCode {
    finish(lock_inner(args))
}
