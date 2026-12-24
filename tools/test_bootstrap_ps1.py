"""Windows seed launcher test (v0.16 step 1, PORT.md sections 1-3).

bootstrap/C/bootstrap.ps1 prepares the C seed on Windows: it compiles
snapshot.c with clang into a scratch workdir, applying the identical-write
guard (an unchanged seed must not be rewritten), and reports the remaining
bootstrap chain honestly (the current snapshot embeds the Linux syscall
path, so the seed cannot yet run on Windows; that is v0.15 work).

Run: py tools/test_bootstrap_ps1.py   (exit 0 = pass)
"""
import hashlib
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
PS1 = ROOT / "bootstrap/C/bootstrap.ps1"
POWERSHELL = r"C:\WINDOWS\System32\WindowsPowerShell\v1.0\powershell.exe"


def run_launcher(work=None):
    args = [POWERSHELL, "-NoProfile", "-ExecutionPolicy", "Bypass",
            "-File", str(PS1)]
    if work is not None:
        args += ["-WorkDir", str(work)]
    return subprocess.run(args, capture_output=True, text=True, timeout=600)


def main():
    failures = []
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
        if "SEED_KNOWN_LIMIT" not in out2:
            failures.append("run2 must flag SEED_KNOWN_LIMIT (shipped snapshot predates uintptr_t fix)")
        if "BLOCKED" not in out2:
            failures.append("run2 output must state the chain is BLOCKED pending v0.15 host separation")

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
    print("PASS bootstrap.ps1: seed prepared, identical rerun writes 0 seed bytes, chain BLOCKED reported")
    return 0


if __name__ == "__main__":
    sys.exit(main())
