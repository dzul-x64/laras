#!/usr/bin/env python3
"""Generate R02 capability matrix and bootstrap whitelist from live probes (repairs F04).

Separates:
- standalone_abi_op (laras-abi SysV AMD64 model: arities 0..7)
- native_cli_entry (laras build CLI: arities 0..6 SUPPORTED_NATIVE, arity 7 REJECTED_BY_CONTRACT)
- inter_fn_call (LARAS internal function calls)
Never promotes a rejection (UnsupportedExtraParam) to native support.
"""
from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LARAS = ROOT / "compiler/target/debug/laras"
OUT_DIR = ROOT / "evidence/r00_r12_v2"


def probe_cli_arity(d: Path, n: int) -> dict:
    params = ", ".join(f"p{i}: u64" for i in range(n))
    body = " + ".join(f"p{i}" for i in range(n)) if n > 0 else "42"
    src = f"pub fn f({params}) -> u64:\n    return {body}\n"
    src_path = d / f"arity_{n}.laras"
    out_path = d / f"arity_{n}.elf"
    src_path.write_text(src, encoding="utf-8")
    args = ",".join(str(i + 1) for i in range(n))
    cmd = [str(LARAS), "build", str(src_path), "-o", str(out_path), "--target", "baseline64"]
    if n > 0:
        cmd.extend(["--args", args])
    proc = subprocess.run(cmd, capture_output=True, text=True, cwd=str(ROOT))
    combined = (proc.stdout + proc.stderr).strip()
    if proc.returncode == 0 and out_path.is_file():
        run_proc = subprocess.run([str(out_path)], capture_output=True, text=True)
        expected_val = sum(i + 1 for i in range(n)) if n > 0 else 42
        observed_stdout = run_proc.stdout.strip()
        ok = run_proc.returncode == 0 and observed_stdout == str(expected_val)
        return {
            "feature": f"baseline64_cli_entry_arity_{n}",
            "consumer": "native_cli_entry",
            "target": "x86_64-linux-sysv-v1",
            "abi": "SysV_AMD64",
            "arity": n,
            "config": "baseline64",
            "build_rc": proc.returncode,
            "run_rc": run_proc.returncode,
            "expected_stdout": str(expected_val),
            "observed_stdout": observed_stdout,
            "artifact_emitted": True,
            "result": "SUPPORTED_NATIVE" if ok else "FAIL",
            "proof_scope": "live_build_and_exec",
        }
    return {
        "feature": f"baseline64_cli_entry_arity_{n}",
        "consumer": "native_cli_entry",
        "target": "x86_64-linux-sysv-v1",
        "abi": "SysV_AMD64",
        "arity": n,
        "config": "baseline64",
        "build_rc": proc.returncode,
        "run_rc": None,
        "expected_exit": None,
        "artifact_emitted": out_path.exists(),
        "result": "REJECTED_BY_CONTRACT" if ("UnsupportedExtraParam" in combined and not out_path.exists()) else "FAIL",
        "reason": combined.splitlines()[0] if combined else f"RC_{proc.returncode}",
        "proof_scope": "negative_contract_probe",
    }


def probe_deferred(d: Path, ident: str) -> dict:
    src_path = d / f"def_{ident}.laras"
    out_path = d / f"def_{ident}.elf"
    src_path.write_text("pub fn f() -> u64:\n    return 1\n", encoding="utf-8")
    proc = subprocess.run(
        [str(LARAS), "build", str(src_path), "-o", str(out_path), "--feature", ident],
        capture_output=True, text=True, cwd=str(ROOT),
    )
    return {
        "feature": ident,
        "consumer": "native_cli_entry",
        "target": "x86_64-linux-sysv-v1",
        "abi": "SysV_AMD64",
        "arity": 0,
        "config": f"feature={ident}",
        "build_rc": proc.returncode,
        "artifact_emitted": out_path.exists(),
        "result": "DENIED_DEFERRED" if (proc.returncode == 3 and not out_path.exists()) else "FAIL",
        "proof_scope": "deferred_denial_probe",
    }


def probe_capabilities() -> dict:
    rows: list[dict] = []

    # 1. Standalone ABI crate test (separate from native CLI entry!)
    r_abi = subprocess.run(
        ["cargo", "test", "--offline", "--manifest-path", str(ROOT / "compiler/Cargo.toml"), "-p", "laras-abi"],
        capture_output=True, text=True,
    )
    rows.append({
        "feature": "sysv_abi_register_and_stack_model_0_7_args",
        "consumer": "standalone_abi_op",
        "target": "x86_64-linux-sysv-v1",
        "abi": "SysV_AMD64",
        "arity": "0..=7",
        "config": "laras-abi_unit_tests",
        "build_rc": r_abi.returncode,
        "artifact_emitted": False,
        "result": "SUPPORTED_MODEL_ONLY" if r_abi.returncode == 0 else "FAIL",
        "proof_scope": "unit_test_model_not_cli_entry",
    })

    # 2. Live native CLI entry probes for arities 0..=7
    with tempfile.TemporaryDirectory() as td:
        d = Path(td)
        for n in range(0, 8):
            rows.append(probe_cli_arity(d, n))

        # 3. Four deferred features
        for ident in ["avx512", "aarch64Target", "riscv64Target", "relaxedWeakMemory"]:
            rows.append(probe_deferred(d, ident))

    return {
        "schema": "laras.capability_matrix.2",
        "supersedes": "evidence/r00_r12/r02_capability_matrix.json",
        "note": "Live-probed per consumer; standalone_abi_op is strictly separated from native_cli_entry. Arity 7 CLI rejection is REJECTED_BY_CONTRACT, never SUPPORTED_NATIVE.",
        "capabilities": rows,
    }


def build_whitelist() -> dict:
    items = [
        {"id": "3.1", "item": "Indentation-based block syntax", "status": "ALLOWED"},
        {"id": "3.2", "item": "Explicit integer widths u8/u16/u32/u64/i8/i16/i32/i64", "status": "ALLOWED"},
        {"id": "3.3", "item": "Boolean type bool", "status": "ALLOWED"},
        {"id": "3.4", "item": "Checked arithmetic (+, -, *, /, %)", "status": "ALLOWED"},
        {"id": "3.5", "item": "Explicit checked casts", "status": "ALLOWED"},
        {"id": "3.6", "item": "Local let bindings and explicit mutation", "status": "ALLOWED"},
        {"id": "3.7", "item": "Deterministic if/elif/else branches", "status": "ALLOWED"},
        {"id": "3.8", "item": "Bounded while loops", "status": "ALLOWED"},
        {"id": "3.9", "item": "Functions with 0..=6 SysV register args (CLI entry)", "status": "ALLOWED"},
        {"id": "3.10", "item": "Explicit return statements", "status": "ALLOWED"},
        {"id": "3.11", "item": "Fixed-size arrays and bounds-checked indexing", "status": "ALLOWED_SUBSET"},
        {"id": "3.12", "item": "Structured records/structs without hidden layout", "status": "PENDING_BOOTSTRAP"},
        {"id": "3.13", "item": "Enums / tagged unions without implicit coercion", "status": "PENDING_BOOTSTRAP"},
        {"id": "3.14", "item": "Explicit module imports (acyclic)", "status": "PENDING_BOOTSTRAP"},
        {"id": "3.15", "item": "Pure functional core + local ownership", "status": "ALLOWED_SUBSET"},
        {"id": "3.16", "item": "Native contracts requires/ensures/invariant/ghost", "status": "PENDING_R05"},
        {"id": "3.17", "item": "Zero external runtime dependencies (LSS-09)", "status": "ALLOWED"},
        {"id": "3.18", "item": "Single target baseline64 (SysV AMD64 Linux)", "status": "ALLOWED"},
    ]
    return {
        "schema": "laras.bootstrap_whitelist.2",
        "supersedes": "evidence/r00_r12/r02_bootstrap_whitelist.json",
        "denied_deferred": ["avx512", "aarch64Target", "riscv64Target", "relaxedWeakMemory"],
        "total_items": len(items),
        "items": items,
    }


def main() -> int:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    cap = probe_capabilities()
    wl = build_whitelist()
    (OUT_DIR / "r02_capability_matrix.json").write_text(json.dumps(cap, indent=2) + "\n", encoding="utf-8")
    (OUT_DIR / "r02_bootstrap_whitelist.json").write_text(json.dumps(wl, indent=2) + "\n", encoding="utf-8")
    fails = [r for r in cap["capabilities"] if r["result"] == "FAIL"]
    print(f"R02_CAPABILITIES_GENERATED: total={len(cap['capabilities'])} fails={len(fails)}")
    for r in cap["capabilities"]:
        print(f"  {r['consumer']:20s} {r['feature']:42s} -> {r['result']}")
    return 0 if not fails else 1


if __name__ == "__main__":
    sys.exit(main())
