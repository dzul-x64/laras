"""Verify E2 compiler (pure Laras) against frozen acceptance programs and negatives.

Never compiles or simulates Laras semantics in Python: only launches the real
E2 binary, the host C compiler, and the resulting native executable.
Strictly classifies exit codes, stderr diagnostics, and artifact absence
(AUD.F03), constant width boundaries (AUD.F04), and path handling with fd 3
closed (AUD.F05).
"""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
_AUTH = ROOT / "uncompressed" / "contract" / "baseline" / "authority"
if not _AUTH.is_dir():
    _AUTH = ROOT / "uncompressed" / "baseline" / "authority"
if not _AUTH.is_dir():
    _AUTH = ROOT / "uncompressed" / "authority"
KIT_PROGRAMS = _AUTH / "programs"
KIT_NEGATIVE = _AUTH / "negative"


def find_cc() -> str:
    for name in ("clang", "gcc"):
        found = shutil.which(name)
        if found:
            return found
    local = Path(os.environ.get("LOCALAPPDATA", ""))
    for p in local.glob(
        "Microsoft/WinGet/Packages/MartinStorsjo.LLVM-MinGW.UCRT_*/*/bin/clang.exe"
    ):
        return str(p)
    raise RuntimeError("C compiler (clang or gcc) not found")


def compile_and_run(e2: str, cc: str, src: Path, work: Path, stem: str,
                    stdin_data: bytes = b"", input_txt: bytes | None = None,
                    run_cwd: Path | None = None):
    c_path = work / f"{stem}.c"
    exe_path = work / f"{stem}.exe"
    r_emit = subprocess.run(
        [e2, "emit-c", str(src), str(c_path)],
        capture_output=True,
        close_fds=True,
        cwd=str(run_cwd) if run_cwd is not None else None,
        timeout=10,
    )
    if r_emit.returncode != 0:
        return ("emit_fail", r_emit.returncode, b"", r_emit.stderr)
    r_cc = subprocess.run(
        [cc, "-std=c11", "-O2", "-o", str(exe_path), str(c_path)],
        capture_output=True,
        timeout=30,
    )
    if r_cc.returncode != 0:
        return ("cc_fail", r_cc.returncode, b"", r_cc.stderr)
    cwd = work / f"run_{stem}"
    cwd.mkdir(exist_ok=True)
    if input_txt is not None:
        (cwd / "input.txt").write_bytes(input_txt)
    r_run = subprocess.run(
        [str(exe_path)],
        input=stdin_data,
        capture_output=True,
        cwd=str(cwd),
        timeout=10,
    )
    return ("ok", r_run.returncode, r_run.stdout, r_run.stderr)


def check_negative(e2: str, src: Path, c_path: Path, want_rc: int, want_diag: str):
    if c_path.exists():
        c_path.unlink()
    try:
        r = subprocess.run(
            [e2, "emit-c", str(src), str(c_path)],
            capture_output=True,
            close_fds=True,
            timeout=10,
        )
    except subprocess.TimeoutExpired:
        return (False, "timeout", -1, False, "")
    err_txt = r.stderr.decode("utf-8", "replace").strip()
    if r.returncode < 0:
        return (False, "crash", r.returncode, c_path.exists(), err_txt)
    if r.returncode == 3 and want_rc != 3:
        return (False, "io_error", r.returncode, c_path.exists(), err_txt)
    ok = (
        r.returncode == want_rc
        and not c_path.exists()
        and err_txt == want_diag
    )
    phase = "ok" if ok else "mismatch"
    return (ok, phase, r.returncode, c_path.exists(), err_txt)


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: verify_e2.py <path-to-e2-binary>")
        return 2
    e2 = sys.argv[1]
    cc = find_cc()
    fails = 0
    passed = 0

    g0_pos = [
        ("p00", 42, None),
        ("p01", 42, None),
        ("p02", 56, None),
        ("p03", 42, None),
        ("p04", 42, None),
        ("p05", 42, None),
        ("p06", 42, None),
        ("p07", 6, None),
        ("p08", 42, None),
        ("p09", 42, None),
        ("p10", 42, None),
        ("imports/main", 42, None),
        ("p11", 42, None),
        ("p16", 42, None),
        ("p17", 0, b"Halo\n"),
        ("p18", 42, None),
        ("p19", 42, None),
        ("p20", 42, None),
    ]
    g1_pos = [
        ("p12", 0, b"10000\nsome(0)\nsome(9999)\n49995000\n"),
        ("p13", 0, b"some(Laras)\n1\n"),
        ("p14", 0, b"3\nsome(2)\nnone\n"),
        ("p15", 42, None),
    ]
    pos_list = g0_pos + g1_pos

    # Exact expected (rc, diagnostic) for every frozen negative (AUD.F03)
    neg_specs = [
        ("n01", 1, "E2_ERR 14 2:12"),
        ("n02", 1, "E2_ERR 30 2:15"),
        ("n03", 1, "E2_ERR 41 3:5"),
        ("n04", 1, "E2_ERR 40 2:5"),
        ("n05", 1, "E2_ERR 24 2:12"),
        ("n06", 1, "E2_ERR 50 5:5"),
        ("n07", 1, "E2_ERR 24 2:18"),
        ("n08", 1, "E2_ERR 46 7:5"),
        ("n09", 1, "E2_ERR 62 4:5"),
        ("n10", 1, "E2_ERR 63 7:12"),
        ("n11", 1, "E2_ERR 51 4:40"),
        ("n12", 1, "E2_ERR 14 2:20"),
        ("n13", 1, "E2_ERR 45 3:12"),
        ("n14", 1, "E2_ERR 61 2:5"),
    ]

    with tempfile.TemporaryDirectory(prefix="laras_e2_verify_") as td:
        work = Path(td)
        for name, want_rc, want_out in pos_list:
            src = KIT_PROGRAMS / f"{name}.laras"
            in_txt = b"Halo" if name == "p17" else None
            st, rc, out, err = compile_and_run(
                e2, cc, src, work, name.replace("/", "_"), input_txt=in_txt
            )
            out_norm = out.replace(b"\r\n", b"\n")
            ok = (
                st == "ok"
                and rc == want_rc
                and (want_out is None or out_norm == want_out)
            )
            if ok:
                passed += 1
            else:
                fails += 1
            extra = "" if want_out is None else f" out={out_norm!r}"
            print(f"POS {name}: {'PASS' if ok else 'FAIL'} (stage={st} rc={rc} want={want_rc}{extra})")
            if not ok and err:
                print(f"  stderr: {err.decode('utf-8', 'replace').strip()}")

        # Flipped p03 / p18 must trap deterministically (SIGFPE = 136 or -8 on POSIX)
        for fname, code in [
            ("flip_p03", "pub fn main() -> u64:\n    if 1 == 1 and 1 / 0 == 0:\n        return 1\n    return 42\n"),
            ("flip_p18", "pub fn main() -> u64:\n    if 0 == 1 or 1 / 0 == 0:\n        return 42\n    return 1\n"),
        ]:
            sp = work / f"{fname}.laras"
            sp.write_text(code, encoding="utf-8")
            st, rc, out, err = compile_and_run(e2, cc, sp, work, fname)
            ok = (st == "ok" and rc in (136, -8))
            if ok:
                passed += 1
            else:
                fails += 1
            print(f"TRAP {fname}: {'PASS' if ok else 'FAIL'} (stage={st} rc={rc} want=136/-8)")

        # Frozen negatives: exact rc, exact diagnostic code & span, no artifact
        for name, want_rc, want_diag in neg_specs:
            src = KIT_NEGATIVE / f"{name}.laras"
            c_path = work / f"{name}.c"
            ok, phase, rc, art, err_txt = check_negative(e2, src, c_path, want_rc, want_diag)
            if ok:
                passed += 1
            else:
                fails += 1
            print(f"NEG {name}: {'PASS' if ok else 'FAIL'} (phase={phase} rc={rc} want={want_rc} art={art} err={err_txt!r} want_err={want_diag!r})")

        # AUD.F03: missing input must report IO error (rc=3, E2_ERR 95 0:0), never semantic rejection
        missing_src = work / "does_not_exist_control.laras"
        ok, phase, rc, art, err_txt = check_negative(e2, missing_src, work / "missing.c", 3, "E2_ERR 95 0:0")
        if ok:
            passed += 1
        else:
            fails += 1
        print(f"IO_CTRL missing_input: {'PASS' if ok else 'FAIL'} (phase={phase} rc={rc} want=3 art={art} err={err_txt!r})")

        # AUD.F04: typed constant width boundaries for u8
        for cname, code, want_rc in [
            ("u8_0", "pub fn main() -> u64:\n    x: u8 := 0\n    return x as u64\n", 0),
            ("u8_255", "pub fn main() -> u64:\n    x: u8 := 255\n    return x as u64\n", 255),
            ("u8_254_add_1", "pub fn main() -> u64:\n    x: u8 := 254 + 1\n    return x as u64\n", 255),
        ]:
            sp = work / f"{cname}.laras"
            sp.write_text(code, encoding="utf-8")
            st, rc, out, err = compile_and_run(e2, cc, sp, work, cname)
            ok = (st == "ok" and rc == want_rc)
            if ok:
                passed += 1
            else:
                fails += 1
            print(f"F04_POS {cname}: {'PASS' if ok else 'FAIL'} (stage={st} rc={rc} want={want_rc})")

        for cname, code, want_diag in [
            ("u8_255_add_1", "pub fn main() -> u64:\n    x: u8 := 255 + 1\n    return x as u64\n", "E2_ERR 40 2:5"),
            ("u8_128_mul_2", "pub fn main() -> u64:\n    x: u8 := 128 * 2\n    return x as u64\n", "E2_ERR 40 2:5"),
            ("u8_assign_256", "pub fn main() -> u64:\n    mut x: u8 := 0\n    x = 256\n    return x as u64\n", "E2_ERR 40 3:5"),
            ("u8_underflow", "pub fn main() -> u64:\n    x: u8 := 0 - 1\n    return x as u64\n", "E2_ERR 40 2:5"),
        ]:
            sp = work / f"{cname}.laras"
            sp.write_text(code, encoding="utf-8")
            ok, phase, rc, art, err_txt = check_negative(e2, sp, work / f"{cname}.c", 1, want_diag)
            if ok:
                passed += 1
            else:
                fails += 1
            print(f"F04_NEG {cname}: {'PASS' if ok else 'FAIL'} (phase={phase} rc={rc} art={art} err={err_txt!r})")

        # AUD.F05: nested directory with spaces & unrelated cwd (no fd 3)
        nested = work / "sub dir one" / "nested"
        nested.mkdir(parents=True)
        (nested / "prices.laras").write_text("pub fn unit_price() -> u64:\n    return 21\n", encoding="utf-8")
        main_nested = nested / "main.laras"
        main_nested.write_text("import prices\npub fn main() -> u64:\n    return unit_price() * 2\n", encoding="utf-8")
        other_cwd = work / "other cwd"
        other_cwd.mkdir()
        st, rc, out, err = compile_and_run(e2, cc, main_nested, work, "f05_nested", run_cwd=other_cwd)
        ok = (st == "ok" and rc == 42)
        if ok:
            passed += 1
        else:
            fails += 1
        print(f"F05_POS nested_spaced_cwd: {'PASS' if ok else 'FAIL'} (stage={st} rc={rc} want=42)")

    print(f"E2_VERIFY: {'PASS' if fails == 0 else 'FAIL'} (passed={passed} failed={fails})")
    return 0 if fails == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
