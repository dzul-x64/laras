"""Windows seed launcher test (v0.16 step 1, PORT.md sections 1-3).

bootstrap/C/bootstrap.ps1 prepares the C seed on Windows: it compiles
snapshot.c with clang into a scratch workdir, applying the identical-write
guard (an unchanged seed must not be rewritten), and reports the remaining
bootstrap chain honestly (the current snapshot embeds the Linux syscall
path, so the seed cannot yet run on Windows; that is v0.15 work).

Run: py tools/test_bootstrap_ps1.py   (exit 0 = pass)
"""
import hashlib
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
PS1 = ROOT / "bootstrap/C/bootstrap.ps1"


def resolve_powershell():
    """Executable resolution without developer-machine paths (F05):
    LARAS_POWERSHELL override (validated), then PATH (powershell/pwsh),
    then the OS-standard Windows PowerShell location under SystemRoot
    (validated). None -> caller fails with a diagnosis."""
    candidates = []
    override = os.environ.get("LARAS_POWERSHELL")
    if override:
        # An explicit override that does not validate is a hard error,
        # not a silent fall-through to some other PowerShell.
        return override if pathlib.Path(override).is_file() else None
    for name in ("powershell", "pwsh"):
        on_path = shutil.which(name)
        if on_path:
            candidates.append(on_path)
    system_root = os.environ.get("SystemRoot", r"C:\WINDOWS")
    candidates.append(str(pathlib.Path(system_root) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"))
    for cand in candidates:
        if cand and pathlib.Path(cand).is_file():
            return cand
    return None


POWERSHELL = resolve_powershell()


def run_launcher(work=None):
    args = [POWERSHELL, "-NoProfile", "-ExecutionPolicy", "Bypass",
            "-File", str(PS1)]
    if work is not None:
        args += ["-WorkDir", str(work)]
    return subprocess.run(args, capture_output=True, text=True, timeout=600)


def main():
    failures = []
    if POWERSHELL is None:
        print("FAIL bootstrap.ps1:")
        print("  - PowerShell executable not found (set LARAS_POWERSHELL); "
              "this test is Windows-host-only and cannot run here")
        return 1
    if not PS1.is_file():
        print("FAIL bootstrap.ps1: bootstrap/C/bootstrap.ps1 missing")
        return 1

    with tempfile.TemporaryDirectory(prefix="laras-bootstrap-test-") as td:
        work = pathlib.Path(td)
        seed = work / "seed.exe"

        r1 = run_launcher(work)
        out1 = (r1.stdout or "") + (r1.stderr or "")
        if r1.returncode != 0:
            failures.append(f"run1 exit={r1.returncode}, expected 0\n{out1[-1500:]}")
        if not seed.is_file():
            failures.append("run1 produced no seed.exe in workdir")
            print("FAIL bootstrap.ps1:")
            for f in failures:
                print(f"  - {f}")
            return 1

        hash1 = hashlib.sha256(seed.read_bytes()).hexdigest()
        mtime1 = seed.stat().st_mtime_ns

        r2 = run_launcher(work)
        out2 = (r2.stdout or "") + (r2.stderr or "")
        if r2.returncode != 0:
            failures.append(f"run2 exit={r2.returncode}, expected 0\n{out2[-1500:]}")
        if not re.search(r"SEED_UNCHANGED|unchanged|identical", out2, re.I):
            failures.append("run2 must report the seed as unchanged (identical-write guard)")
        if hashlib.sha256(seed.read_bytes()).hexdigest() != hash1:
            failures.append("seed bytes changed between identical runs")
        if seed.stat().st_mtime_ns != mtime1:
            failures.append("seed was rewritten on identical rerun (mtime changed)")
        if "SEED:" not in out2 or "PASS" not in out2:
            failures.append("run2 output must contain 'SEED: PASS'")
        if "seed_bytes_written=0" not in out2:
            failures.append("run2 must report seed_bytes_written=0 (destination accounting)")
        if "scratch_bytes_written=" not in out2:
            failures.append("run2 must report scratch_bytes_written= (temporary compile output accounting)")
        if "PAIR: PASS" not in out2:
            failures.append("run2 must verify the shipped snapshot/meta pair (PAIR: PASS)")
        if "CHAIN:" not in out2:
            failures.append("run2 output must report chain status")

        # F04: fingerprint hit must skip the compiler entirely (0 scratch
        # bytes, no temp leftovers, seed untouched).
        mtime2 = seed.stat().st_mtime_ns
        r3 = run_launcher(work)
        out3 = (r3.stdout or "") + (r3.stderr or "")
        if r3.returncode != 0:
            failures.append(f"run3 (fingerprint hit) exit={r3.returncode}\n{out3[-1200:]}")
        if "fingerprint_hit=1" not in out3:
            failures.append("run3 must report fingerprint_hit=1 (compiler skipped)")
        if "scratch_bytes_written=0" not in out3:
            failures.append("run3 must report scratch_bytes_written=0 (no compile happened)")
        if seed.stat().st_mtime_ns != mtime2:
            failures.append("fingerprint hit rewrote the seed (mtime changed)")
        known = {
            "seed.exe", "seed-fingerprint.txt",
            "g1.elf", "g2.elf", "hello.elf",
            "g1.c", "g1.c.meta.json", "G1.exe",
            "g2.c", "g2.c.meta.json", "G2.exe",
            "hello.c", "hello.c.meta.json", "hello.exe",
            "regen", "app",
        }
        leftovers = [p.name for p in work.iterdir() if p.name not in known]
        if leftovers:
            failures.append(f"fingerprint hit left scratch files behind: {leftovers}")

        # Corrupt record -> miss -> rebuild path still succeeds and the
        # deterministic seed bytes are unchanged.
        (work / "seed-fingerprint.txt").write_text("garbage\n", encoding="utf-8")
        r4 = run_launcher(work)
        out4 = (r4.stdout or "") + (r4.stderr or "")
        if r4.returncode != 0:
            failures.append(f"run4 (corrupt record) exit={r4.returncode}\n{out4[-1200:]}")
        if not seed.is_file():
            failures.append("seed missing after corrupt-record rebuild")
        elif hashlib.sha256(seed.read_bytes()).hexdigest() != hash1:
            failures.append("seed bytes changed after corrupt-record rebuild")

        # Missing seed with a valid record -> miss -> seed rebuilt.
        seed.unlink()
        r5 = run_launcher(work)
        out5 = (r5.stdout or "") + (r5.stderr or "")
        if r5.returncode != 0 or not seed.is_file():
            failures.append(f"run5 (missing seed) did not rebuild: exit={r5.returncode}\n{out5[-1200:]}")

    # R03 pair check: a tampered meta in a staged copy must be refused
    # before any seed compile (no seed.exe produced).
    with tempfile.TemporaryDirectory(prefix="laras-pair-test-") as td:
        stage = pathlib.Path(td)
        (stage / "bootstrap/C").mkdir(parents=True)
        (stage / "compiler/sysroot/linux").mkdir(parents=True)
        (stage / "bootstrap/E1/src/app").mkdir(parents=True)
        shutil.copy(PS1, stage / "bootstrap/C/bootstrap.ps1")
        shutil.copy(ROOT / "bootstrap/C/snapshot.c", stage / "bootstrap/C/snapshot.c")
        shutil.copy(ROOT / "bootstrap/C/pair_verify.c", stage / "bootstrap/C/pair_verify.c")
        shutil.copy(ROOT / "bootstrap/C/pair_pin.txt", stage / "bootstrap/C/pair_pin.txt")
        shutil.copy(ROOT / "bootstrap/C/snapshot.c.meta.json", stage / "bootstrap/C/snapshot.c.meta.json")
        meta_text = (ROOT / "bootstrap/C/snapshot.c.meta.json").read_text(encoding="utf-8")
        tampered = meta_text.replace('"source_revision":"', '"source_revision":"tampered-', 1)
        if tampered == meta_text:
            tampered = meta_text.replace('"source_revision": "', '"source_revision": "tampered-', 1)
        (stage / "bootstrap/C/snapshot.c.meta.json").write_text(tampered, encoding="utf-8")
        shutil.copy(ROOT / "compiler/sysroot/linux/linux.laras",
                    stage / "compiler/sysroot/linux/linux.laras")
        shutil.copy(ROOT / "bootstrap/E1/src/app/main.laras",
                    stage / "bootstrap/E1/src/app/main.laras")
        pair_work = stage / "work"
        r = subprocess.run([POWERSHELL, "-NoProfile", "-ExecutionPolicy", "Bypass",
                            "-File", str(stage / "bootstrap/C/bootstrap.ps1"),
                            "-WorkDir", str(pair_work)],
                           capture_output=True, text=True, timeout=300)
        out = (r.stdout or "") + (r.stderr or "")
        if r.returncode == 0:
            failures.append("tampered meta pair must be refused (exit != 0)")
        if "PAIR: FAIL" not in out:
            failures.append(f"tampered pair output must say PAIR: FAIL\n{out[-800:]}")
        if (pair_work / "seed.exe").exists():
            failures.append("tampered pair must not produce a seed")

    # Default workdir must be stable across runs so the guard can trigger
    # without an explicit -WorkDir (review I2).
    default_dir = pathlib.Path(tempfile.gettempdir()) / "laras-bootstrap"
    try:
        if default_dir.exists():
            shutil.rmtree(default_dir)
        r1 = run_launcher()
        out1 = (r1.stdout or "") + (r1.stderr or "")
        seed = default_dir / "seed.exe"
        if r1.returncode != 0 or not seed.is_file():
            failures.append(f"default-workdir run1 failed to produce {seed}\n{out1[-1200:]}")
        else:
            mtime1 = seed.stat().st_mtime_ns
            r2 = run_launcher()
            out2 = (r2.stdout or "") + (r2.stderr or "")
            if r2.returncode != 0:
                failures.append(f"default-workdir run2 exit={r2.returncode}\n{out2[-1200:]}")
            if not re.search(r"SEED_UNCHANGED|unchanged|identical", out2, re.I):
                failures.append("default-workdir run2 must report the seed unchanged (stable default dir)")
            if seed.stat().st_mtime_ns != mtime1:
                failures.append("default-workdir run2 rewrote the seed (mtime changed)")
            if "seed_bytes_written=0" not in out2:
                failures.append("default-workdir run2 must report seed_bytes_written=0")
    finally:
        if default_dir.exists():
            shutil.rmtree(default_dir)

    repo_exes = list((ROOT / "bootstrap").rglob("*.exe"))
    if repo_exes:
        failures.append(f"launcher wrote into the repo tree: {repo_exes}")

    if failures:
        print("FAIL bootstrap.ps1:")
        for f in failures:
            print(f"  - {f}")
        return 1
    print("PASS bootstrap.ps1: seed prepared, identical rerun writes 0 seed bytes, chain status reported")
    return 0


if __name__ == "__main__":
    sys.exit(main())
