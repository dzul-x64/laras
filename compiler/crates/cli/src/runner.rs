//! v0.10 one-command flow: `laras run [input]` and `laras build [input]`.
//!
//! `run` builds into a private temporary directory, executes exactly the
//! artifact it just built and removes the directory afterwards. A stale
//! artifact can never be launched because no artifact is reused. The lock
//! approves trusted inputs (manifest, dependencies, sysroot, compiler, ld);
//! local source edits change the build result without relocking.

use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, ExitStatus};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::alpha;
use crate::manifest::{self, Manifest, ManifestFormat};
use crate::project::ProjErr;

static SEQ: AtomicU64 = AtomicU64::new(0);

/// Single-file mode starts from zero configuration: the script is the whole
/// program and gets the standard Linux surface without a manifest.
const SCRIPT_MANIFEST: &str = "\
profile=0.5
target=baseline64
os=linux
abi=sysv64
features=
opt=none
root=src
kind=exe
entry=app.main
policy=experimental
dep=
native=
caps=args,stdin,stdout,stderr,fs_read,heap
";

struct TempTree(PathBuf);

impl Drop for TempTree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scratch_dir(tag: &str) -> Result<TempTree, ProjErr> {
    let n = SEQ.fetch_add(1, Ordering::SeqCst);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let p = env::temp_dir().join(format!(
        "laras_{}_{}_{}_{}",
        tag,
        std::process::id(),
        stamp,
        n
    ));
    fs::create_dir(&p)
        .map_err(|e| ProjErr::err("IO", format!("cannot create '{}': {}", p.display(), e)))?;
    fs::set_permissions(&p, fs::Permissions::from_mode(0o700))
        .map_err(|e| ProjErr::err("IO", format!("cannot secure '{}': {}", p.display(), e)))?;
    Ok(TempTree(p))
}

struct RunArgs {
    input: Option<PathBuf>,
    out: Option<PathBuf>,
    sysroot: Option<PathBuf>,
    prog: Vec<String>,
}

fn parse_args(args: &[String], allow_out: bool, allow_prog: bool) -> Result<RunArgs, ProjErr> {
    let mut input: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut sysroot: Option<PathBuf> = None;
    let mut prog: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--" if allow_prog => {
                prog.extend(args[i + 1..].iter().cloned());
                break;
            }
            "-o" if allow_out => {
                let v = args
                    .get(i + 1)
                    .ok_or_else(|| ProjErr::err("CLI", "missing value after -o"))?;
                out = Some(PathBuf::from(v));
                i += 2;
            }
            "--sysroot" => {
                let v = args
                    .get(i + 1)
                    .ok_or_else(|| ProjErr::err("CLI", "missing value after --sysroot"))?;
                sysroot = Some(PathBuf::from(v));
                i += 2;
            }
            other => {
                if input.is_none() {
                    input = Some(PathBuf::from(other));
                    i += 1;
                } else {
                    return Err(ProjErr::err("CLI", format!("unexpected argument '{}'", other)));
                }
            }
        }
    }
    Ok(RunArgs {
        input,
        out,
        sysroot,
        prog,
    })
}

fn is_manifest_file(p: &Path) -> bool {
    matches!(p.file_name().and_then(|s| s.to_str()), Some("laras.mod") | Some("laras.toml"))
}

fn build_project(
    dir: &Path,
    manifest: &Manifest,
    sysroot: Option<&Path>,
    out: &Path,
) -> Result<(), ProjErr> {
    let legacy = manifest.to_legacy_text();
    match manifest.profile.as_str() {
        "0.5" => crate::v05::run_v05_project(dir, &legacy, sysroot, Some(out), true),
        "0.6" => crate::v06::run_v06_project(dir, &legacy, sysroot, Some(out), true),
        other => Err(ProjErr::err(
            "MANIFEST",
            format!("unsupported profile '{}'", other),
        )),
    }
}

fn exit_code(status: ExitStatus) -> ExitCode {
    if let Some(code) = status.code() {
        return ExitCode::from(code as u8);
    }
    if let Some(sig) = status.signal() {
        return ExitCode::from((128 + sig) as u8);
    }
    ExitCode::from(1)
}

fn execute(exe: &Path, prog: &[String]) -> Result<ExitCode, ProjErr> {
    let status = Command::new(exe)
        .args(prog)
        .status()
        .map_err(|e| ProjErr::err("RUN", format!("cannot execute '{}': {}", exe.display(), e)))?;
    Ok(exit_code(status))
}

fn default_build_path(dir: &Path) -> PathBuf {
    let name = dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("app")
        .to_string();
    dir.join("target").join(name)
}

fn run_inner(args: &[String], is_run: bool) -> Result<ExitCode, ProjErr> {
    let a = parse_args(args, !is_run, is_run)?;

    // Single-file mode: `laras run hello.laras` (and `laras build x.laras`).
    if let Some(input) = &a.input {
        if !input.is_dir() && !is_manifest_file(input) {
            let file = fs::canonicalize(input)
                .map_err(|e| ProjErr::err("IO", format!("cannot open '{}': {}", input.display(), e)))?;
            let tree = scratch_dir("script")?;
            let exe = match &a.out {
                Some(p) => p.clone(),
                None if is_run => tree.0.join("prog"),
                None => {
                    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("app");
                    env::current_dir()
                        .map_err(|e| ProjErr::err("IO", format!("cannot get cwd: {}", e)))?
                        .join("target")
                        .join(stem)
                }
            };
            let proj = tree.0.join("project");
            let bytes = fs::read(&file)
                .map_err(|e| ProjErr::err("IO", format!("cannot read '{}': {}", file.display(), e)))?;
            fs::create_dir_all(proj.join("src/app"))
                .map_err(|e| ProjErr::err("IO", format!("cannot create project dirs: {}", e)))?;
            fs::write(proj.join("src/app/main.laras"), &bytes)
                .map_err(|e| ProjErr::err("IO", format!("cannot write source: {}", e)))?;
            fs::write(proj.join("laras.mod"), SCRIPT_MANIFEST)
                .map_err(|e| ProjErr::err("IO", format!("cannot write manifest: {}", e)))?;
            let m = manifest::parse_text(SCRIPT_MANIFEST, ManifestFormat::Mod)?;
            alpha::write_lock(&proj, a.sysroot.as_deref(), &m)?;
            crate::v05::run_v05_project(
                &proj,
                SCRIPT_MANIFEST,
                a.sysroot.as_deref(),
                Some(&exe),
                true,
            )?;
            if !is_run {
                println!("BUILD_OK {}", exe.display());
                return Ok(ExitCode::SUCCESS);
            }
            let code = execute(&exe, &a.prog)?;
            drop(tree);
            return Ok(code);
        }
    }

    // Project mode: the directory of an explicit manifest, an input
    // directory, or the current directory.
    let dir = match &a.input {
        Some(p) if is_manifest_file(p) => {
            let abs = fs::canonicalize(p)
                .map_err(|e| ProjErr::err("MANIFEST", format!("cannot open '{}': {}", p.display(), e)))?;
            abs.parent()
                .ok_or_else(|| ProjErr::err("MANIFEST", "manifest has no parent dir"))?
                .to_path_buf()
        }
        Some(p) => fs::canonicalize(p)
            .map_err(|e| ProjErr::err("IO", format!("cannot open '{}': {}", p.display(), e)))?,
        None => env::current_dir()
            .map_err(|e| ProjErr::err("IO", format!("cannot get cwd: {}", e)))?,
    };
    let (manifest, _manifest_path) = manifest::discover(&dir)?;

    if is_run {
        let tree = scratch_dir("run")?;
        let exe = tree.0.join("prog");
        build_project(&dir, &manifest, a.sysroot.as_deref(), &exe)?;
        let code = execute(&exe, &a.prog)?;
        drop(tree);
        return Ok(code);
    }

    let out = a.out.unwrap_or_else(|| default_build_path(&dir));
    build_project(&dir, &manifest, a.sysroot.as_deref(), &out)?;
    println!("BUILD_OK {}", out.display());
    Ok(ExitCode::SUCCESS)
}

fn report(r: Result<ExitCode, ProjErr>) -> ExitCode {
    match r {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{}", e.msg);
            ExitCode::from(e.rc)
        }
    }
}

pub fn run_run(args: &[String]) -> ExitCode {
    report(run_inner(args, true))
}

pub fn run_build(args: &[String]) -> ExitCode {
    report(run_inner(args, false))
}
