#!/usr/bin/env python3
"""Generate R00 freeze artifacts in evidence/r00_r12_v2/ (preserving evidence/r00_r12/).

Repairs F02:
- Expands all 143 anchors from R00-R12/contract/requirements.json plus all 7
  repair anchors F01-F07 from R00-R12_repair/contract/faults.json (150 minimum).
- Assigns every anchor concrete, non-placeholder semantic fields:
  invariant, consumer_path, consumer_symbol, typed_inputs, oracle_provenance,
  expected_positive, expected_negative, forbidden_effects, phase, commands,
  concrete_denominator, risk, dependencies, proof_method, reopening_trigger,
  owner, consumer_status, and status=UNPROVEN.
- Never points executable obligations at obligations.json, REPORT.md, or Cargo.toml.
- Writes an untouched initial ledger (obligations_initial.json) separately from
  any derived ledger produced after execution.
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

EXCLUDE_DIRS = {".git", "target", ".lake", ".terse", ".swarm", "__pycache__"}
EXCLUDE_PREFIXES = ("evidence/r00_r12/", "evidence/r00_r12_v2/", "evidence/r00_r12_v3/", "evidence/r00_r12_v4/")


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def run(cmd: list[str], cwd: Path | None = None, env: dict[str, str] | None = None) -> tuple[int, str]:
    p = subprocess.run(cmd, cwd=cwd, env=env, text=True, capture_output=True)
    return p.returncode, (p.stdout + p.stderr).strip()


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


def consumer_spec(oid: str, primary: str) -> tuple[str, str, str, str, str]:
    """Return (consumer_path, consumer_symbol, consumer_status, command, denominator)."""
    if oid == "G01":
        return (
            "tools/collect_evidence.py",
            "compute_candidate_manifest",
            "ACTIVE",
            "python3 -I -B tools/test_f01_collector_and_report.py",
            "64-hex canonical candidate manifest + separate git_head/toolchain/env",
        )
    if oid == "G02":
        return (
            "tools/collect_evidence.py",
            "load_expected_plan",
            "ACTIVE",
            "python3 -I -B tools/test_f01_collector_and_report.py",
            "22 mandatory historical scripts (replay_m00..replay_m21) + missing script FAIL",
        )
    if oid == "G03":
        return (
            "tools/generate_r00_r12_deliverables.py",
            "verify_and_load_run",
            "ACTIVE",
            "python3 -I -B tools/test_f01_collector_and_report.py",
            "expected_plan binding + argv/rc/raw_log conflict rejection",
        )
    if oid == "G04":
        return (
            "tools/adjudicate_a1_a7.py",
            "adjudicate",
            "ACTIVE",
            "python3 -I -B tools/test_f03_adjudicator.py",
            "domain separation + external trust root + 64-hex ELF digest + expected_outcomes",
        )
    if oid == "G05":
        return (
            "tools/check_r00_obligations.py",
            "_verify_consumer_symbol",
            "ACTIVE",
            "python3 -I -B tools/test_f02_obligations.py",
            "158 anchors with real consumer symbol resolution",
        )
    if oid == "G06":
        return (
            "compiler/crates/semantic/src/vcgen.rs",
            "VcReport",
            "ACTIVE",
            "python3 -I -B tools/test_r06_vcgen.py",
            "joint precondition satisfiability + path-sensitive branch/return VC checking",
        )
    if oid == "G07":
        return (
            "tools/check_vc_inventory.py",
            "check_inventory",
            "ACTIVE",
            "python3 -I -B tools/test_r06_vcgen.py",
            "independent source-derived VC multiset/formula/path comparison",
        )
    if oid == "G08":
        return (
            "formal/Link/Elf64Parser.lean",
            "validBaseline64Exec",
            "ACTIVE",
            "bash tools/replay_m17.sh",
            "all-PHDR Lean parser + Vcgen soundness bridge (full profile open)",
        )
    if oid == "F01":
        return (
            "tools/generate_r00_r12_deliverables.py",
            "build_deliverables",
            "ACTIVE",
            "python3 -I -B tools/test_f01_collector_and_report.py",
            "11 regression cases (intact, absent, failed_agg, failed_child, unrelated_log, stale, truncated, bad_digest, reordered_omitted, interrupted_write, restored)",
        )
    if oid == "F02":
        return (
            "tools/check_r00_obligations.py",
            "validate",
            "ACTIVE",
            "python3 -I -B tools/test_f02_obligations.py",
            "150 anchors checked; 300 single-field blanking controls + 7 structural mutations",
        )
    if oid == "F03":
        return (
            "tools/adjudicate_a1_a7.py",
            "adjudicate",
            "ACTIVE",
            "python3 -I -B tools/test_f03_adjudicator.py",
            "4 baseline 0608332 probes + A7.1/A7.2 + strict JSON/type/root mutations",
        )
    if oid == "F04":
        return (
            "tools/generate_r02_artifacts.py",
            "probe_capabilities",
            "ACTIVE",
            "python3 -I -B tools/test_r02_semantics_and_deferred.py",
            "8 CLI arities (0..7) + standalone ABI + 5 deferred/unknown denials",
        )
    if oid == "F05":
        return (
            "compiler/crates/cli/src/driver.rs",
            "ast_fn_cert_record/sir_fn_cert_record/mir_ops_cert",
            "ACTIVE",
            "python3 -I -B tools/test_r03_canonical_ir_a2.py",
            "a-b vs b-a signed swap, upstream SIR swap, cast width, placeholder rejection",
        )
    if oid == "F06":
        return (
            "compiler/crates/cli/src/driver.rs",
            "publish_generation_tx",
            "ACTIVE",
            "python3 -I -B tools/test_f06_transaction_and_r04.py",
            "alias/symlink/hardlink collisions, report failure after ELF stage, gen-dir commit, R04 memory/unsafe tests",
        )
    if oid == "F07":
        return (
            "compiler/crates/cli/src/driver.rs",
            "check_opt_proof_status",
            "ACTIVE",
            "python3 -I -B tools/test_r07_proof_authority.py",
            "valid opt, none, no-op, bypassed checker, wrong pass, post-check mutation, missing tool",
        )
    if oid.startswith("A4"):
        return (
            "tools/verify_corpus_inventory.py",
            "verify_corpus",
            "ACTIVE",
            "bash tools/test_a4_corpus_gate.sh",
            "20 corpus paths (13 pos / 7 neg), 52 case IDs (45 pos / 7 neg), 3 holdout files",
        )
    if oid.startswith("A7"):
        return (
            "tools/adjudicate_a1_a7.py",
            "adjudicate",
            "ACTIVE",
            "python3 -I -B tools/test_r01_judges.py",
            "26+ adjudicator controls across both roots",
        )
    if oid == "A1":
        return (
            "formal/Compose/Connected.lean",
            "baseline_circular_projection",
            "ACTIVE",
            "bash tools/replay_m18.sh",
            "17 Lean theorems checked against standard axioms; general M14-M21 profile open",
        )
    if oid == "A2":
        return (
            "formal/Compose/Correspondence.lean",
            "checkAstToSirEdge",
            "ACTIVE",
            "bash tools/replay_m15.sh",
            "16 Lean theorems + 10 negative controls on 5-field bound certs",
        )
    if oid == "A3":
        return (
            "tools/test_a3_requalification.py",
            "main",
            "ACTIVE",
            "python3 -I -B tools/test_a3_requalification.py",
            "7 extra native cases + 104 native + 393216 historical checked ops",
        )
    if oid == "A5":
        return (
            "compiler/crates/cli/src/driver.rs",
            "check_opt_proof_status",
            "ACTIVE",
            "bash tools/replay_m19.sh",
            "pinned proof_root.sha256 + live opt_check invocation + fail-closed rc=4",
        )
    if oid == "A6":
        return (
            "compiler/crates/link/src/lib.rs",
            "parse_phdrs",
            "ACTIVE",
            "bash tools/replay_m17.sh",
            "13 Lean theorems + 12 ELF tampers rejected; all-PHDR Lean byte parser",
        )
    if oid.startswith("AUD-"):
        return (
            "tools/adjudicate_a1_a7.py",
            "adjudicate",
            "ACTIVE",
            "python3 -I -B tools/test_f03_adjudicator.py",
            "SES AUD rule enforcement via collector + obligation validator + adjudicator",
        )

    phase_map = {
        "R00": (
            "compiler/crates/cli/src/driver.rs",
            "run_build",
            "ACTIVE",
            "python3 -I -B tools/test_f02_obligations.py",
            "158 anchors validated semantically against frozen contracts and real symbols",
        ),
        "R01": (
            "tools/adjudicate_a1_a7.py",
            "adjudicate",
            "ACTIVE",
            "python3 -I -B tools/test_f03_adjudicator.py",
            "collector + reporter + locked-policy adjudicator",
        ),
        "R02": (
            "compiler/crates/ext/src/lib.rs",
            "require_authorized",
            "ACTIVE",
            "python3 -I -B tools/test_r02_semantics_and_deferred.py",
            "13 capability rows + 18 bootstrap whitelist items + 4 deferred denials",
        ),
        "R03": (
            "formal/Compose/Correspondence.lean",
            "checkAstToSirEdge",
            "ACTIVE",
            "python3 -I -B tools/test_r03_canonical_ir_a2.py",
            "AST->SIR->MIR 5-field operand binding correspondence",
        ),
        "R04": (
            "compiler/crates/memory/src/lib.rs",
            "check_read",
            "ACTIVE",
            "python3 -I -B tools/test_f06_transaction_and_r04.py",
            "ownership, lifetime-escape, bounds, and transactional publication tests",
        ),
        "R05": (
            "compiler/crates/semantic/src/vcgen.rs",
            "VcKind",
            "PENDING_IMPLEMENTATION",
            "python3 -I -B tools/test_r05_contracts_erasure.py",
            "requires/ensures/invariant parsing, ghost erasure equivalence, negative controls",
        ),
        "R06": (
            "compiler/crates/semantic/src/vcgen.rs",
            "VcReport",
            "ACTIVE",
            "python3 -I -B tools/test_r06_vcgen.py",
            "VC generation inventory + Lean soundness + dropped/reversed VC mutations",
        ),
        "R07": (
            "compiler/crates/cli/src/driver.rs",
            "check_opt_proof_status",
            "ACTIVE",
            "python3 -I -B tools/test_r07_proof_authority.py",
            "pinned opt_check execution bound to pre/post MIR + fail-closed rc=4",
        ),
        "R08": (
            "formal/Link/Elf64Parser.lean",
            "validBaseline64Exec",
            "ACTIVE",
            "bash tools/replay_a1_a7.sh",
            "393216 historical, 104 native, 7 extra, 22 historical scripts, A1/A3/A6/A7",
        ),
        "R09": (
            "compiler/crates/abi/src/lib.rs",
            "TargetDescriptor",
            "PENDING_IMPLEMENTATION",
            "python3 -I -B tools/test_r09_backend_qual.py",
            "x86_64-linux-sysv-v1 descriptor + ABI/nested call execution + objdump cross-check",
        ),
        "R10": (
            "tools/test_r10_bootstrap_closure.py",
            "main",
            "PENDING_IMPLEMENTATION",
            "python3 -I -B tools/test_r10_bootstrap_closure.py",
            "compiler source closure vs 18-item bootstrap whitelist + transitive rejection",
        ),
        "R11": (
            "tools/test_r11_differential.py",
            "main",
            "PENDING_IMPLEMENTATION",
            "python3 -I -B tools/test_r11_differential.py",
            "differential Rust vs LARAS-native component comparison; full migration open",
        ),
        "R12": (
            "tools/test_r12_reproducibility.py",
            "main",
            "PENDING_IMPLEMENTATION",
            "python3 -I -B tools/test_r12_reproducibility.py",
            "deterministic repeated builds; C2=C3 and DDC await full R10/R11 closure",
        ),
    }
    return phase_map.get(
        primary,
        (
            "compiler/crates/cli/src/driver.rs",
            "run_build",
            "ACTIVE",
            "cargo test --offline --manifest-path compiler/Cargo.toml",
            "compiler unit and integration suite",
        ),
    )


def infer_profile(oid: str, primary: str) -> list[str]:
    base = ["baseline"]
    if oid.startswith(("A4", "A5", "A7", "AUD-04", "AUD-05", "F01", "F03", "F07")) or primary in {"R01", "R07", "R08", "R12"}:
        base.append("decision")
    if primary in {"R04", "R09", "R10", "R11", "R12"} or oid.startswith(("6.", "9.", "F06")):
        base.append("stateful")
    if oid in {"A1", "A2", "A3", "A4", "A4.1", "A4.2", "A5", "A6", "A7", "A7.1", "A7.2", "AUD-03", "AUD-04", "AUD-07", "AUD-08", "F01", "F02", "F03", "F04", "F05", "F06", "F07"} or primary in {"R01", "R07", "R08", "R12"}:
        base.append("critical")
    return base


def build_atomic_clause(oid: str, meta: dict, repo: Path) -> dict:
    primary = meta["primary"]
    req_text = meta["requirement"]
    src = meta["source"]
    cpath, csym, cstatus, cmd, denom = consumer_spec(oid, primary)
    if cstatus == "ACTIVE" and not (repo / cpath).exists():
        cstatus = "PENDING_IMPLEMENTATION"

    risk = "P0" if (oid.startswith(("F01", "F02", "F03", "F04", "F05", "F07", "A1", "A4", "A5", "A7", "AUD-"))) else "P1"
    if oid.startswith(("A", "F")):
        claim_class = "inherited_claim" if oid.startswith("A") else "design_target"
    else:
        claim_class = "design_target"

    deps = ["R00"] if oid != "R00" else []
    if primary in {"R05", "R06"}:
        deps = ["R00", "R02", "R03"]
    elif primary == "R07":
        deps = ["R00", "R03"]
    elif primary == "R08":
        deps = ["R00", "R01", "R03", "R07"]
    elif primary in {"R10", "R11"}:
        deps = ["R00", "R02", "R09"]
    elif primary == "R12":
        deps = ["R00", "R08", "R10", "R11"]

    clause_summary = req_text.split("|", 1)[-1].strip() if "|" in req_text else req_text.strip()
    if len(clause_summary) > 140:
        clause_summary = clause_summary[:137] + "..."

    return {
        "id": oid,
        "anchor": oid,
        "parent_id": oid.split(".")[0] if "." in oid else primary,
        "source": src,
        "primary_phase": primary,
        "phase": primary,
        "requirement": req_text,
        "invariant": f"[{oid}] At {cpath}::{csym}, enforce: {clause_summary}",
        "claim_class": claim_class,
        "production_consumer": f"{cpath}::{csym}",
        "consumer_path": cpath,
        "consumer_symbol": csym,
        "consumer_status": cstatus,
        "typed_inputs": f"Pinned source/fixture input accepted by {csym} under profile {infer_profile(oid, primary)}",
        "oracle_provenance": f"Independent check command `{cmd}` plus frozen contract {src} (external protected CI authority: BLOCKED)",
        "profile": infer_profile(oid, primary),
        "failure_modes": [
            f"Semantic violation of {oid} at {cpath}::{csym}",
            f"Missing or tampered evidence for {oid} in {primary}",
        ],
        "expected_positive": f"Running `{cmd}` exits 0 with validated raw evidence satisfying {oid} ({clause_summary})",
        "expected_negative": f"Single targeted fault violating {oid} at {cpath}::{csym} exits nonzero with intended diagnostic reason and zero forbidden commit",
        "forbidden_effects": f"No unqualified artifact emission, silent fallback, or fabricated PASS on {oid} failure",
        "commands": [cmd],
        "concrete_denominator": denom,
        "risk": risk,
        "independent_oracle": f"Protected external evaluation of `{cmd}` against {src} (locally BLOCKED)",
        "dependencies": deps,
        "proof_method": "lean_kernel_and_replay" if primary in {"R03", "R06", "R07", "R08"} else "adversarial_test_and_differential_check",
        "reopening_triggers": [
            "source_change",
            "oracle_change",
            "toolchain_change",
            "counterexample_found",
            "policy_change",
        ],
        "owner": "LARAS_executor_Helium_reviewed_by_Neon",
        "status": "UNPROVEN",
    }


def main() -> int:
    repo = Path(__file__).resolve().parents[1]
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument("--out-dir", type=Path, default=Path("evidence/r00_r12_v4"))
    args = ap.parse_args()
    out_dir = args.out_dir if args.out_dir.is_absolute() else (repo / args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "replay").mkdir(parents=True, exist_ok=True)

    req_path = repo / "R00-R12/contract/requirements.json"
    req_raw = req_path.read_bytes()
    req_sha = hashlib.sha256(req_raw).hexdigest()
    req_index = json.loads(req_raw.decode("utf-8"))

    faults_path = repo / "R00-R12_repair/contract/faults.json"
    faults_raw = faults_path.read_bytes()
    faults_sha = hashlib.sha256(faults_raw).hexdigest()
    faults_index = json.loads(faults_raw.decode("utf-8"))

    findings_path = repo / "R00-R12_e91381a/findings.json"
    findings_raw = findings_path.read_bytes()
    findings_sha = hashlib.sha256(findings_raw).hexdigest()
    findings_index = json.loads(findings_raw.decode("utf-8"))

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

    inputs = {
        "schema": "laras.inputs.2",
        "supersedes": "evidence/r00_r12/inputs.json",
        "timestamp_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "repository": "dzul-x64/programming-language",
        "base_head": head,
        "comparison_commits": {"reaudit_target": c70, "historical_baseline": c6a},
        "git_log_top5": log5.splitlines(),
        "dirty_and_untracked": status.splitlines(),
        "packet_zip_sha256": sha256_file(repo / "LARAS_e91381a_Neon_Planner_Helium_Executor.zip") if (repo / "LARAS_e91381a_Neon_Planner_Helium_Executor.zip").is_file() else "ABSENT",
        "authority_packet_zip_sha256": sha256_file(repo / "LARAS_e91381a_Authority.zip") if (repo / "LARAS_e91381a_Authority.zip").is_file() else "ABSENT",
        "requirements_index_sha256": req_sha,
        "faults_index_sha256": faults_sha,
        "findings_index_sha256": findings_sha,
        "canonical_manifest_sha256": manifest_sha,
        "canonical_manifest_file_count": manifest_count,
        "excluded_non_inputs": sorted(EXCLUDE_DIRS) + list(EXCLUDE_PREFIXES),
        "environment": {
            "uname": platform.uname()._asdict(),
            "cpu_count": os.cpu_count(),
            "abi": "x86_64-unknown-linux-gnu (SysV AMD64)",
            "elan_home": str(elan_home),
        },
        "tool_versions": tools,
    }
    (out_dir / "inputs.json").write_text(json.dumps(inputs, indent=2) + "\n", encoding="utf-8")

    frozen_files = {
        "requirements.json": req_sha,
        "faults.json": faults_sha,
        "tests/a4/inventory_roots.sha256": sha256_file(repo / "tests/a4/inventory_roots.sha256"),
        "tests/a4/corpus_inventory.json": sha256_file(repo / "tests/a4/corpus_inventory.json"),
        "tests/a4/holdout_inventory.json": sha256_file(repo / "tests/a4/holdout_inventory.json"),
        "formal/proof_root.sha256": sha256_file(repo / "formal/proof_root.sha256"),
    }

    authority = {
        "schema": "laras.authority.4",
        "supersedes": "evidence/r00_r12_v3/authority.json",
        "policy_version": "r00-r12-001aa4e-v4",
        "scope": "R00-R12+F01-F07+G01-G08+E0-E4",
        "baseline_head": "001aa4e49bc9972a53b0a22d40f0b17c50bd2e77",
        "prior_verdict": "HOLD",
        "current_verdict": "HOLD",
        "release_authorised": False,
        "external_independent_ci_available": False,
        "independence_status": "BLOCKED",
        "requirements_index_sha256": req_sha,
        "faults_index_sha256": faults_sha,
        "findings_index_sha256": findings_sha,
        "protected_source": "EXTERNAL_PROTECTED_CI_NOT_PROVISIONED",
        "frozen_digests": frozen_files,
        "trusted_tools": tools,
        "deferred_features_denied": ["relaxedWeakMemory", "riscv64Target", "aarch64Target", "avx512"],
        "exceptions": [],
    }
    (out_dir / "authority.json").write_text(json.dumps(authority, indent=2) + "\n", encoding="utf-8")

    obligations = []
    for oid in sorted(req_index.keys()):
        obligations.append(build_atomic_clause(oid, req_index[oid], repo))

    for fid in sorted(faults_index.keys()):
        row = faults_index[fid]
        meta = {
            "primary": row[0],
            "source": "R00-R12_repair/contract/faults.json",
            "requirement": f"{fid} | {row[1]} | {row[2]} | Fault: {row[3]} | Expected: {row[4]} | AUD: {row[5]}",
        }
        obligations.append(build_atomic_clause(fid, meta, repo))

    for gid in sorted(findings_index.keys()):
        gmeta = findings_index[gid]
        aud_str = ",".join(gmeta.get("audit", []))
        meta = {
            "primary": gmeta["phase"],
            "source": "R00-R12_e91381a/findings.json",
            "requirement": (
                f"{gid} | {gmeta['risk']} | {gmeta['reject']} | "
                f"Invariant: {gmeta['invariant']} | Mutant: {gmeta['mutant']} | AUD: {aud_str}"
            ),
        }
        obligations.append(build_atomic_clause(gid, meta, repo))

    ob_doc = {
        "schema": "laras.obligations.v4",
        "ledger_role": "INITIAL_UNTOUCHED",
        "supersedes": "evidence/r00_r12_v3/obligations_initial.json",
        "scope": "R00-R12+F01-F07+G01-G08+E0-E4",
        "requirements_index_sha256": req_sha,
        "faults_index_sha256": faults_sha,
        "findings_index_sha256": findings_sha,
        "total_ids": len(obligations),
        "prior_verdict": "HOLD",
        "obligations": obligations,
    }
    (out_dir / "obligations_initial.json").write_text(json.dumps(ob_doc, indent=2) + "\n", encoding="utf-8")
    print(f"R00 v4 artifacts written to {out_dir}: inputs.json, authority.json, obligations_initial.json ({len(obligations)} anchors)")
    print(f"manifest_sha256={manifest_sha} ({manifest_count} files)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
