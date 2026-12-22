//! End-to-end controls for the v0.9 alpha user path (`new`, `lock`,
//! `check-project`, `build-project`) against the real CLI binary.
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn sysroot() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sysroot/linux")
}

fn scratch(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::SeqCst);
    let d = std::env::temp_dir().join(format!(
        "laras_alpha_test_{}_{}_{}",
        std::process::id(),
        tag,
        n
    ));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn laras(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_laras"))
        .args(args)
        .output()
        .expect("run laras")
}

fn laras_in(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_laras"))
        .current_dir(dir)
        .args(args)
        .output()
        .expect("run laras")
}

fn ok(out: &Output) {
    assert!(
        out.status.success(),
        "stdout={}\nstderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn new_project(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    ok(&laras(&[
        "new",
        p.to_str().unwrap(),
        "--sysroot",
        sysroot().to_str().unwrap(),
    ]));
    p
}

fn check_build_run(project: &Path, out_name: &str, want: &str) {
    ok(&laras_in(
        project,
        &[
            "check-project",
            "laras.mod",
            "--sysroot",
            sysroot().to_str().unwrap(),
        ],
    ));
    ok(&laras_in(
        project,
        &[
            "build-project",
            "laras.mod",
            "--sysroot",
            sysroot().to_str().unwrap(),
            "-o",
            out_name,
        ],
    ));
    let exe = project.join(out_name);
    let run = Command::new(&exe).output().expect("run hello");
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&run.stdout), want);
    assert!(run.stderr.is_empty());
}

#[test]
fn version_and_help_are_public() {
    let v = laras(&["--version"]);
    ok(&v);
    let first = String::from_utf8_lossy(&v.stdout)
        .lines()
        .next()
        .unwrap()
        .to_string();
    assert_eq!(first, "laras 0.9.0-alpha.1");
    let h = laras(&["--help"]);
    ok(&h);
    let text = String::from_utf8_lossy(&h.stdout);
    assert!(text.contains("build-project"));
    assert!(text.contains("laras new"));
    assert!(h.stderr.is_empty());
}

#[test]
fn new_edit_relock_and_rebuild() {
    let dir = scratch("flow");
    let project = new_project(&dir, "hello");
    assert!(project.join("laras.mod").is_file());
    assert!(project.join("src/app/main.laras").is_file());
    assert!(project.join("laras.lock").is_file());
    check_build_run(&project, "hello", "Hello, LARAS!\n");

    let src = project.join("src/app/main.laras");
    let text = fs::read_to_string(&src).unwrap();
    fs::write(&src, text.replace("33, 10", "63, 10")).unwrap();
    let stale = laras_in(
        &project,
        &[
            "build-project",
            "laras.mod",
            "--sysroot",
            sysroot().to_str().unwrap(),
            "-o",
            "stale",
        ],
    );
    assert!(!stale.status.success());
    let diag = format!(
        "{}{}",
        String::from_utf8_lossy(&stale.stdout),
        String::from_utf8_lossy(&stale.stderr)
    );
    assert!(diag.to_lowercase().contains("lock"), "{}", diag);
    assert!(!project.join("stale").exists());

    ok(&laras_in(
        &project,
        &["lock", "laras.mod", "--sysroot", sysroot().to_str().unwrap()],
    ));
    check_build_run(&project, "changed", "Hello, LARAS?\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn new_refuses_existing_target_and_symlink() {
    let dir = scratch("exists");
    let first = new_project(&dir, "hello");
    let again = laras(&[
        "new",
        first.to_str().unwrap(),
        "--sysroot",
        sysroot().to_str().unwrap(),
    ]);
    assert!(!again.status.success());
    assert!(String::from_utf8_lossy(&again.stderr).contains("already exists"));

    let link = dir.join("link");
    symlink(&first, &link).unwrap();
    let via_link = laras(&[
        "new",
        link.to_str().unwrap(),
        "--sysroot",
        sysroot().to_str().unwrap(),
    ]);
    assert!(!via_link.status.success());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn modified_sysroot_is_rejected_and_new_cleans_up() {
    let dir = scratch("sysroot");
    let copy = dir.join("linux");
    fs::create_dir_all(&copy).unwrap();
    for ent in fs::read_dir(sysroot()).unwrap() {
        let ent = ent.unwrap();
        fs::copy(ent.path(), copy.join(ent.file_name())).unwrap();
    }
    let first = copy.join("linux.laras");
    let mut bytes = fs::read(&first).unwrap();
    bytes.push(b'\n');
    fs::write(&first, bytes).unwrap();
    let target = dir.join("bad");
    let out = laras(&[
        "new",
        target.to_str().unwrap(),
        "--sysroot",
        copy.to_str().unwrap(),
    ]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("PRIVILEGE"));
    assert!(!target.exists(), "new must clean up its own partial tree");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn missing_ld_is_reported() {
    let dir = scratch("nold");
    let project = new_project(&dir, "hello");
    let empty = dir.join("empty-path");
    fs::create_dir_all(&empty).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_laras"))
        .current_dir(&project)
        .env("PATH", &empty)
        .args(["lock", "laras.mod", "--sysroot", sysroot().to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let text = String::from_utf8_lossy(&out.stderr);
    assert!(text.contains("ld"), "{}", text);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn compound_assignment_advances_loop_variables() {
    let dir = scratch("compound");
    let project = new_project(&dir, "loops");
    let src = project.join("src/app/main.laras");
    fs::write(
        &src,
        "pub fn main() -> u64:\n    mut i: u64 := 0\n    while i < 5:\n        if i > 100:\n            return 99\n        i += 1\n    return i\n",
    )
    .unwrap();
    ok(&laras_in(&project, &["lock", "laras.mod", "--sysroot", sysroot().to_str().unwrap()]));
    ok(&laras_in(&project, &["build-project", "laras.mod", "--sysroot", sysroot().to_str().unwrap(), "-o", "loops"]));
    let run = Command::new(project.join("loops")).output().unwrap();
    assert_eq!(
        run.status.code(),
        Some(5),
        "i += 1 must advance the loop variable"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn broken_source_keeps_the_lock_and_diagnoses() {
    let dir = scratch("broken");
    let project = new_project(&dir, "hello");
    check_build_run(&project, "hello", "Hello, LARAS!\n");
    let lock = project.join("laras.lock");
    let before = fs::read(&lock).unwrap();
    let src = project.join("src/app/main.laras");
    let mut text = fs::read_to_string(&src).unwrap();
    let saved = text.clone();
    text.push_str("\n???\n");
    fs::write(&src, text).unwrap();

    let relock = laras_in(
        &project,
        &["lock", "laras.mod", "--sysroot", sysroot().to_str().unwrap()],
    );
    if !relock.status.success() {
        assert_eq!(fs::read(&lock).unwrap(), before, "lock must not be damaged");
    }

    let build = laras_in(
        &project,
        &[
            "build-project",
            "laras.mod",
            "--sysroot",
            sysroot().to_str().unwrap(),
            "-o",
            "broken",
        ],
    );
    assert!(!build.status.success());
    let diag = format!(
        "{}{}",
        String::from_utf8_lossy(&build.stdout),
        String::from_utf8_lossy(&build.stderr)
    );
    assert!(!diag.to_lowercase().contains("panicked"), "{}", diag);
    assert!(
        diag.contains("PROJECT_ERR") || diag.contains("SYNTAX"),
        "{}",
        diag
    );
    assert!(!project.join("broken").exists());

    // Recovery: restore the source, refresh the lock, build and run again.
    fs::write(&src, &saved).unwrap();
    ok(&laras_in(
        &project,
        &["lock", "laras.mod", "--sysroot", sysroot().to_str().unwrap()],
    ));
    check_build_run(&project, "restored", "Hello, LARAS!\n");
    let _ = fs::remove_dir_all(&dir);
}
