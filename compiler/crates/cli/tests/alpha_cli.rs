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
            "laras.toml",
            "--sysroot",
            sysroot().to_str().unwrap(),
        ],
    ));
    ok(&laras_in(
        project,
        &[
            "build-project",
            "laras.toml",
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
fn new_edit_rebuilds_without_relock() {
    let dir = scratch("flow");
    let project = new_project(&dir, "hello");
    assert!(project.join("laras.toml").is_file());
    assert!(project.join("src/app/main.laras").is_file());
    assert!(project.join("laras.lock").is_file());
    check_build_run(&project, "hello", "Hello, LARAS!\n");

    // A local source edit invalidates the build result, not the lock: the
    // lock approves trusted inputs, never the source tree.
    let src = project.join("src/app/main.laras");
    let text = fs::read_to_string(&src).unwrap();
    fs::write(&src, text.replace("33, 10", "63, 10")).unwrap();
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
        .args(["lock", "laras.toml", "--sysroot", sysroot().to_str().unwrap()])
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
    ok(&laras_in(&project, &["lock", "laras.toml", "--sysroot", sysroot().to_str().unwrap()]));
    ok(&laras_in(&project, &["build-project", "laras.toml", "--sysroot", sysroot().to_str().unwrap(), "-o", "loops"]));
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

    // The lock approves trusted inputs only; a broken source neither
    // invalidates nor changes it.
    ok(&laras_in(
        &project,
        &["lock", "laras.toml", "--sysroot", sysroot().to_str().unwrap()],
    ));
    assert_eq!(
        fs::read(&lock).unwrap(),
        before,
        "source edits must not change the lock"
    );

    let build = laras_in(
        &project,
        &[
            "build-project",
            "laras.toml",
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

    // Recovery: restore the source and build again without relocking.
    fs::write(&src, &saved).unwrap();
    check_build_run(&project, "restored", "Hello, LARAS!\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn division_keeps_the_divisor_when_it_lives_in_rax() {
    // The rhs of `/` was allocated to rax here; the encoder used to write the
    // dividend into rax before reading the rhs, so 45 / 10 became 45 / 45.
    let dir = scratch("divisor");
    let project = new_project(&dir, "digits");
    let src = project.join("src/app/main.laras");
    fs::write(
        &src,
        "import linux\n\
         pub fn main() -> u64:\n\
         \x20   ec: u64 := 45\n\
         \x20   ps: u64 := 40\n\
         \x20   mut b: [u8; 6] := [0, 0, 0, 0, 0, 10]\n\
         \x20   b[0] = (48 + ec / 10) as u8\n\
         \x20   b[1] = (48 + ec % 10) as u8\n\
         \x20   b[2] = (48 + ps / 10000 % 10) as u8\n\
         \x20   b[3] = (48 + ps / 1000 % 10) as u8\n\
         \x20   b[4] = (48 + ps / 10 % 10) as u8\n\
         \x20   match linux.write_all(linux.stdout(), slice(b, 0, 6)):\n\
         \x20       ok(n):\n\
         \x20           return 0\n\
         \x20       err(e):\n\
         \x20           return 1\n",
    )
    .unwrap();
    ok(&laras_in(
        &project,
        &["lock", "laras.toml", "--sysroot", sysroot().to_str().unwrap()],
    ));
    let out_name = "digits";
    ok(&laras_in(
        &project,
        &[
            "build-project",
            "laras.toml",
            "--sysroot",
            sysroot().to_str().unwrap(),
            "-o",
            out_name,
        ],
    ));
    let run = Command::new(project.join(out_name))
        .output()
        .expect("run digits");
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "45004\n",
        "division and remainder must use their own operands"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn run_single_file_forwards_exit_code() {
    let dir = scratch("runfile");
    let src = dir.join("prog.laras");
    fs::write(&src, "pub fn main() -> u64:\n    return 40 + 2\n").unwrap();
    let out = laras(&[
        "run",
        src.to_str().unwrap(),
        "--sysroot",
        sysroot().to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(42));
    assert!(out.stdout.is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn run_in_project_reflects_local_edit_without_relock() {
    let dir = scratch("runproj");
    let project = new_project(&dir, "hello");
    let first = laras_in(&project, &["run", "--sysroot", sysroot().to_str().unwrap()]);
    ok(&first);
    assert_eq!(String::from_utf8_lossy(&first.stdout), "Hello, LARAS!\n");

    let src = project.join("src/app/main.laras");
    let text = fs::read_to_string(&src).unwrap();
    fs::write(&src, text.replace("33, 10", "63, 10")).unwrap();
    let second = laras_in(&project, &["run", "--sysroot", sysroot().to_str().unwrap()]);
    ok(&second);
    assert_eq!(String::from_utf8_lossy(&second.stdout), "Hello, LARAS?\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn unapproved_trusted_input_change_blocks_run() {
    let dir = scratch("trust");
    let project = new_project(&dir, "hello");
    let m = project.join("laras.toml");
    let text = fs::read_to_string(&m).unwrap();
    fs::write(
        &m,
        text.replace("caps = [\"stdout\"]", "caps = [\"stdout\", \"heap\"]"),
    )
    .unwrap();
    let out = laras_in(&project, &["run", "--sysroot", sysroot().to_str().unwrap()]);
    assert!(!out.status.success());
    let diag = String::from_utf8_lossy(&out.stderr);
    assert!(diag.contains("LOCK"), "{}", diag);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn build_writes_target_executable() {
    let dir = scratch("buildproj");
    let project = new_project(&dir, "hello");
    ok(&laras_in(
        &project,
        &["build", "--sysroot", sysroot().to_str().unwrap()],
    ));
    let exe = project.join("target").join("hello");
    assert!(exe.is_file());
    let run = Command::new(&exe).output().unwrap();
    assert_eq!(run.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&run.stdout), "Hello, LARAS!\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn both_manifests_are_a_conflict() {
    let dir = scratch("conflict");
    let project = new_project(&dir, "hello");
    fs::write(project.join("laras.mod"), "profile=0.5\n").unwrap();
    let out = laras_in(&project, &["run", "--sysroot", sysroot().to_str().unwrap()]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("both laras.toml and laras.mod"));
    let _ = fs::remove_dir_all(&dir);
}
