"""Verify E2 compiler (pure Laras) against frozen acceptance programs and negatives.

Never compiles or simulates Laras semantics in Python: only launches the real
E2 binary, the host C compiler, and the resulting native executable.
"""
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
KIT_PROGRAMS = ROOT / "ucompressed" / "authority" / "programs"
KIT_NEGATIVE = ROOT / "ucompressed" / "authority" / "negative"


def find_clang() -> str:
    found = shutil.which("clang")
    if found:
        return found
    local = Path(os.environ.get("LOCALAPPDATA", ""))
    for p in local.glob(
        "Microsoft/WinGet/Packages/MartinStorsjo.LLVM-MinGW.UCRT_*/*/bin/clang.exe"
    ):
        return str(p)
    raise RuntimeError("clang not found")


def compile_and_run(e2: str, clang: str, src: Path, work: Path, stem: str,
                    stdin_data: bytes = b"", input_txt: bytes | None = None):
    c_path = work / f"{stem}.c"
    exe_path = work / f"{stem}.exe"
    r_emit = subprocess.run([e2, "emit-c", str(src), str(c_path)], capture_output=True)
    if r_emit.returncode != 0:
        return ("emit_fail", r_emit.returncode, b"", r_emit.stderr)
    r_cc = subprocess.run([clang, "-std=c11", "-O2", "-o", str(exe_path), str(c_path)],
                          capture_output=True)
    if r_cc.returncode != 0:
        return ("cc_fail", r_cc.returncode, b"", r_cc.stderr)
    cwd = work / f"run_{stem}"
    cwd.mkdir(exist_ok=True)
    if input_txt is not None:
        (cwd / "input.txt").write_bytes(input_txt)
    r_run = subprocess.run([str(exe_path)], input=stdin_data, capture_output=True,
                           cwd=str(cwd), timeout=10)
    return ("ok", r_run.returncode, r_run.stdout, r_run.stderr)


def main() -> int:
    if len(sys.argv) < 2:
        print("usage: verify_e2.py <path-to-e2.exe> [--full]")
        return 2
    e2 = sys.argv[1]
    full = "--full" in sys.argv[2:]
    clang = find_clang()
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
        ("p18", 42, None),
        ("p19", 42, None),
        ("p20", 42, None),
    ]
    g0_neg = ["n01", "n02", "n03", "n04", "n05", "n07", "n08", "n12", "n13"]

    g1_pos = [
        ("imports/main", 42, None),
        ("p11", 42, None),
        ("p12", 0, b"10000\nsome(0)\nsome(9999)\n49995000\n"),
        ("p13", 0, b"some(Laras)\n1\n"),
        ("p14", 0, b"3\nsome(2)\nnone\n"),
        ("p15", 42, None),
        ("p16", 42, None),
        ("p17", 0, b"Halo\n"),
    ]
    g1_neg = ["n06", "n09", "n10", "n11", "n14"]

    pos_list = g0_pos + (g1_pos if full else [])
    neg_list = g0_neg + (g1_neg if full else [])

    with tempfile.TemporaryDirectory(prefix="laras_e2_verify_") as td:
        work = Path(td)
        for name, want_rc, want_out in pos_list:
            src = KIT_PROGRAMS / f"{name}.laras"
            in_txt = b"Halo" if name == "p17" else None
            st, rc, out, err = compile_and_run(e2, clang, src, work,
                                               name.replace("/", "_"),
                                               input_txt=in_txt)
            out_norm = out.replace(b"\r\n", b"\n")
            ok = (st == "ok" and rc == want_rc and
                  (want_out is None or out_norm == want_out))
            tag = "PASS" if ok else "FAIL"
            if ok:
                passed += 1
            else:
                fails += 1
            extra = "" if want_out is None else f" out={out_norm!r}"
            print(f"POS {name}: {tag} (stage={st} rc={rc} want={want_rc}{extra})")
            if not ok and err:
                print(f"  stderr: {err.decode('utf-8', 'replace').strip()}")

        # Flipped p03 / p18 must trap deterministically (rc == 136)
        for fname, code in [
            ("flip_p03", "pub fn main() -> u64:\n    if 1 == 1 and 1 / 0 == 0:\n        return 1\n    return 42\n"),
            ("flip_p18", "pub fn main() -> u64:\n    if 0 == 1 or 1 / 0 == 0:\n        return 42\n    return 1\n"),
        ]:
            sp = work / f"{fname}.laras"
            sp.write_text(code, encoding="utf-8")
            st, rc, out, err = compile_and_run(e2, clang, sp, work, fname)
            ok = (st == "ok" and rc == 136)
            if ok:
                passed += 1
            else:
                fails += 1
            print(f"TRAP {fname}: {'PASS' if ok else 'FAIL'} (stage={st} rc={rc} want=136)")

        # Negative cases: non-zero exit AND no emitted artifact
        for name in neg_list:
            src = KIT_NEGATIVE / f"{name}.laras"
            c_path = work / f"{name}.c"
            r = subprocess.run([e2, "emit-c", str(src), str(c_path)], capture_output=True)
            ok = (r.returncode != 0 and not c_path.exists())
            if ok:
                passed += 1
            else:
                fails += 1
            err_txt = r.stderr.decode("utf-8", "replace").strip()
            print(f"NEG {name}: {'PASS' if ok else 'FAIL'} (rc={r.returncode} artifact={c_path.exists()} err={err_txt})")

    print(f"E2_VERIFY: {'PASS' if fails == 0 else 'FAIL'} (passed={passed} failed={fails})")
    return 0 if fails == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
