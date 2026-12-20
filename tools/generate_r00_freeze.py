#!/usr/bin/env python3
"""Generate R00 freeze artifacts: inputs.json, authority.json, obligations.json.

Preserves prior HOLD verdict and marks independence_status=BLOCKED because no
external independent CI authority is configured in this local checkout.
"""
from __future__ import annotations

import hashlib
import json
import os
import platform
import subprocess
import sys
import time
from pathlib import Path

EXCLUDE_DIRS = {".git", "target", ".lake", ".terse", ".swarm"}
EXCLUDE_PREFIXES = ("evidence/r00_r12/",)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def run(cmd: list[str], cwd: Path | None = None, env: dict[str, str] | None = None) -> tuple[int, str]:
    p = subprocess.run(cmd, cwd=cwd, env=env, text=True, capture_output=True)
    out = (p.stdout + p.stderr).strip()
    return p.returncode, out


def canonical_manifest(repo_root: Path) -> tuple[str, int]:
    entries: list[tuple[str, str, int]] = []
    for root, dirs, files in os.walk(repo_root):
        dirs[:] = sorted(d for d in dirs if d not in EXCLUDE_DIRS)
        for name in sorted(files):
            fp = Path(root) / name
            rel = fp.relative_to(repo_root).as_posix()
            if any(rel.startswith(pref) for pref in EXCLUDE_PREFIXES):
                continue
            if fp.is_symlink() or not fp.is_file():
                continue
            entries.append((rel, sha256_file(fp), fp.stat().st_size))
    entries.sort(key=lambda t: t[0])
    payload = "".join(f"{d}  {sz}  {rel}\n" for rel, d, sz in entries).encode("utf-8")
    return hashlib.sha256(payload).hexdigest(), len(entries)


def infer_consumer(oid: str, primary: str) -> str:
    if oid.startswith("A4"):
        return "tools/verify_corpus_inventory.py"
    if oid.startswith("A7"):
        return "tools/adjudicate_a1_a7.py"
    if oid == "A1":
        return "formal/Compose/Connected.lean"
    if oid == "A2":
        return "formal/Compose/Correspondence.lean"
    if oid == "A3":
        return "tools/test_a3_requalification.py"
    if oid == "A5":
        return "compiler/crates/cli/src/driver.rs::check_opt_proof_status"
    if oid == "A6":
        return "compiler/crates/link/src/lib.rs"
    if oid.startswith("AUD-"):
        return "tools/adjudicate_a1_a7.py"
    phase_map = {
        "R00": "evidence/r00_r12/obligations.json",
        "R01": "tools/adjudicate_a1_a7.py",
        "R02": "compiler/crates/ext/src/lib.rs",
        "R03": "formal/Compose/Correspondence.lean",
        "R04": "compiler/crates/memory/src/lib.rs",
        "R05": "compiler/crates/semantic/src/lib.rs",
        "R06": "formal/Compose/Connected.lean",
        "R07": "compiler/crates/cli/src/driver.rs",
        "R08": "tools/replay_a1_a7.sh",
        "R09": "compiler/crates/abi/src/lib.rs",
        "R10": "compiler/Cargo.toml",
        "R11": "compiler/crates/cli/src/driver.rs",
        "R12": "tools/replay_all.sh",
    }
    return phase_map.get(primary, "compiler/crates/cli/src/driver.rs")


def infer_profile(oid: str, primary: str) -> list[str]:
    base = ["baseline"]
    if oid.startswith(("A4", "A5", "A7", "AUD-04", "AUD-05")) or primary in {"R01", "R07", "R08", "R12"}:
        base.append("decision")
    if primary in {"R04", "R09", "R10", "R11", "R12"} or oid.startswith(("6.", "9.")):
        base.append("stateful")
    if oid in {"A1", "A2", "A3", "A4", "A4.1", "A4.2", "A5", "A6", "A7", "A7.1", "A7.2", "AUD-03", "AUD-04", "AUD-07", "AUD-08"} or primary in {"R01", "R07", "R08", "R12"}:
        base.append("critical")
    return base


def main() -> int:
    repo = Path(__file__).resolve().parents[1]
    out_dir = repo / "evidence/r00_r12"
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "replay").mkdir(parents=True, exist_ok=True)

    req_path = repo / "R00-R12/contract/requirements.json"
    req_raw = req_path.read_bytes()
    req_sha = hashlib.sha256(req_raw).hexdigest()
    req_index = json.loads(req_raw.decode("utf-8"))

    env_lean = dict(os.environ)
    elan_home = Path.home() / ".cache/m00/elan-home"
    if elan_home.is_dir():
        env_lean["ELAN_HOME"] = str(elan_home)
        env_lean["PATH"] = f"{elan_home / 'bin'}:{env_lean.get('PATH', '')}"

    _, head = run(["git", "rev-parse", "HEAD"], cwd=repo)
    _, status = run(["git", "status", "--porcelain"], cwd=repo)
    _, log5 = run(["git", "log", "--oneline", "-n", "5"], cwd=repo)
    _, c70 = run(["git", "rev-parse", "70de17e"], cwd=repo)
    _, c6a = run(["git", "rev-parse", "6a10eaa"], cwd=repo)
    _, ulimit_out = run(["bash", "-c", "ulimit -a"], cwd=repo)

    tools = {
        "rustc": run(["rustc", "--version"], env=env_lean)[1],
        "cargo": run(["cargo", "--version"], env=env_lean)[1],
        "lean": run(["lean", "--version"], env=env_lean)[1],
        "lake": run(["lake", "--version"], env=env_lean)[1],
        "ld": run(["ld", "--version"])[1].splitlines()[0],
        "objdump": run(["objdump", "--version"])[1].splitlines()[0],
        "nasm": run(["nasm", "-v"])[1],
        "python3": run(["python3", "--version"])[1],
        "git": run(["git", "--version"])[1],
    }

    manifest_sha, manifest_count = canonical_manifest(repo)
    rc_help, out_help = run(
        [str(repo / "compiler/target/debug/hova"), "--help"],
        cwd=repo,
    )

    inputs = {
        "schema": "hova.inputs.1",
        "timestamp_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "repository": "dzul-x64/programming-language",
        "base_head": head,
        "comparison_commits": {"reaudit_target": c70, "historical_baseline": c6a},
        "git_log_top5": log5.splitlines(),
        "dirty_and_untracked": status.splitlines(),
        "packet_zip_sha256": sha256_file(repo / "HOVA_R00-R12_Neon_Planner_Helium_Executor.zip"),
        "requirements_index_sha256": req_sha,
        "canonical_manifest_sha256": manifest_sha,
        "canonical_manifest_file_count": manifest_count,
        "excluded_non_inputs": sorted(EXCLUDE_DIRS) + list(EXCLUDE_PREFIXES),
        "environment": {
            "uname": platform.uname()._asdict(),
            "cpu_count": os.cpu_count(),
            "abi": "x86_64-unknown-linux-gnu (SysV AMD64)",
            "ulimit": ulimit_out.splitlines(),
            "elan_home": str(elan_home),
        },
        "tool_versions": tools,
        "existing_cli_help": {"rc": rc_help, "output_lines": out_help.splitlines()},
    }
    (out_dir / "inputs.json").write_text(json.dumps(inputs, indent=2) + "\n", encoding="utf-8")

    frozen_files = {
        "requirements.json": sha256_file(repo / "R00-R12/contract/requirements.json"),
        "SHA256SUMS": sha256_file(repo / "R00-R12/SHA256SUMS"),
        "tests/a4/inventory_roots.sha256": sha256_file(repo / "tests/a4/inventory_roots.sha256"),
        "tests/a4/corpus_inventory.json": sha256_file(repo / "tests/a4/corpus_inventory.json"),
        "tests/a4/holdout_inventory.json": sha256_file(repo / "tests/a4/holdout_inventory.json"),
        "formal/proof_root.sha256": sha256_file(repo / "formal/proof_root.sha256"),
    }

    authority = {
        "schema": "hova.authority.1",
        "policy_version": "r00-r12-initial-freeze-v1",
        "scope": "R00-R12",
        "prior_verdict": "HOLD",
        "current_verdict": "HOLD",
        "external_independent_ci_available": False,
        "independence_status": "BLOCKED",
        "requirements_index_sha256": req_sha,
        "protected_source": "/tmp/hova_r00_authority",
        "frozen_digests": frozen_files,
        "trusted_tools": tools,
        "deferred_features_denied": ["relaxedWeakMemory", "riscv64Target", "aarch64Target", "avx512"],
        "budgets": {
            "bootstrap": "epoch-pinned Rust baseline64 + LSS-09 zero external deps in compiler/",
            "tooling": "Lean 4.37.1, Lake 5.0.0, GNU binutils 2.44, NASM 2.16.03, Python 3.14.10",
            "runtime": "x86-64 SysV AMD64 Linux, deterministic ELF output",
            "distribution": "HOLD — external release outside this assignment",
        },
        "exceptions": [],
    }
    (out_dir / "authority.json").write_text(json.dumps(authority, indent=2) + "\n", encoding="utf-8")

    obligations = []
    for oid in sorted(req_index.keys()):
        meta = req_index[oid]
        primary = meta["primary"]
        if oid.startswith("A"):
            claim_class = "inherited_claim"
        elif oid.startswith("R") or oid.startswith("AUD-"):
            claim_class = "design_target"
        else:
            claim_class = "design_target"
        obligations.append(
            {
                "id": oid,
                "parent_id": oid.split(".")[0] if "." in oid else primary,
                "source": meta["source"],
                "primary_phase": primary,
                "requirement": meta["requirement"],
                "claim_class": claim_class,
                "production_consumer": infer_consumer(oid, primary),
                "profile": infer_profile(oid, primary),
                "failure_modes": [f"Violation or missing evidence for {oid}"],
                "expected_positive": f"Verified positive control satisfying {oid}",
                "expected_negative": f"Material counterexample rejected with intended reason for {oid}",
                "independent_oracle": "External frozen authority / independent differential check (BLOCKED locally)",
                "dependencies": ["R00"] if oid != "R00" else [],
                "reopening_triggers": [
                    "source_change",
                    "oracle_change",
                    "toolchain_change",
                    "counterexample_found",
                ],
                "status": "UNPROVEN",
            }
        )

    ob_doc = {
        "schema": "hova.obligations.1",
        "scope": "R00-R12",
        "requirements_index_sha256": req_sha,
        "total_ids": len(obligations),
        "prior_verdict": "HOLD",
        "obligations": obligations,
    }
    (out_dir / "obligations.json").write_text(json.dumps(ob_doc, indent=2) + "\n", encoding="utf-8")
    print(f"R00 artifacts written: inputs.json, authority.json, obligations.json ({len(obligations)} IDs)")
    print(f"manifest_sha256={manifest_sha} ({manifest_count} files)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
