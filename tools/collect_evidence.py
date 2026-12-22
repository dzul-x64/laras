#!/usr/bin/env python3
"""Independent process collector for LARAS R00-R12 evidence (repairs F01, G01, G02, G03).

- Computes a deterministic 64-hex lowercase SHA-256 candidate input manifest
  over all declared source/proof/tool trees (separately from git_head 40-hex).
- Loads mandatory execution inventory from tools/expected_plan.json (never
  discovers historical scripts by existence). Missing scripts remain in the
  denominator as FAIL (MISSING_SCRIPT).
- Runs pinned commands directly as subprocesses, recording individual child
  process lifecycle metadata, monotonic durations, actual UTC start/end
  timestamps, OS returncode/signal/timeout, stdout+stderr raw logs, and
  SHA-256 digests. Writes run_manifest.json atomically.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import time
from datetime import datetime, timezone
from pathlib import Path

HEX64_RE = re.compile(r"^[0-9a-f]{64}$")
INCLUDED_ROOT_DIRS = (
    "compiler",
    "formal",
    "tools",
    "experiments/m00",
    "tests",
    "R00-R12",
    "R00-R12_repair",
    "R00-R12_e91381a",
)
EXCLUDED_DIR_NAMES = {
    ".git",
    ".lake",
    "__pycache__",
    "evidence",
    "target",
    "replay-out",
    ".terse",
    ".swarm",
}
EXCLUDED_SUFFIXES = (".zip", ".pyc")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def utc_now() -> str:
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%fZ")


def atomic_write_text(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.parent / f".{path.name}.tmp.{os.getpid()}.{time.monotonic_ns()}"
    try:
        with tmp.open("w", encoding="utf-8") as f:
            f.write(text)
            f.flush()
            os.fsync(f.fileno())
        os.replace(tmp, path)
    finally:
        if tmp.exists():
            tmp.unlink(missing_ok=True)


def compute_candidate_manifest(repo: Path) -> dict:
    """Compute a canonical, framed SHA-256 over all build/proof/tool inputs."""
    repo_resolved = repo.resolve()
    entries: list[dict] = []
    seen_norm: set[str] = set()

    def add_file(p: Path) -> None:
        if p.is_symlink():
            target = p.resolve()
            if not str(target).startswith(str(repo_resolved) + os.sep):
                raise ValueError(f"ESCAPING_SYMLINK: {p}")
            if not target.is_file():
                return
        elif not p.is_file():
            return
        if any(p.name.endswith(sfx) for sfx in EXCLUDED_SUFFIXES):
            return
        rel = p.relative_to(repo_resolved).as_posix()
        norm = os.path.normpath(rel)
        if norm in seen_norm:
            raise ValueError(f"DUPLICATE_NORMALIZED_PATH: {norm}")
        seen_norm.add(norm)
        st = p.lstat()
        mode_exec = bool(st.st_mode & (stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH))
        entries.append(
            {
                "path": rel,
                "size": st.st_size,
                "mode_exec": mode_exec,
                "sha256": sha256_file(p),
            }
        )

    for item in sorted(repo_resolved.iterdir()):
        if item.is_file() and item.suffix in (".md", ".toml", ".json", ".yaml"):
            add_file(item)

    for drel in INCLUDED_ROOT_DIRS:
        base = repo_resolved / drel
        if not base.exists():
            continue
        for root, dirs, files in os.walk(base, followlinks=False):
            dirs[:] = sorted(d for d in dirs if d not in EXCLUDED_DIR_NAMES)
            root_p = Path(root)
            for fname in sorted(files):
                add_file(root_p / fname)

    entries.sort(key=lambda e: e["path"])
    h = hashlib.sha256()
    h.update(b"laras.candidate_manifest.1\0")
    for e in entries:
        frame = f"{len(e['path'])}:{e['path']}|{e['size']}|{int(e['mode_exec'])}|{e['sha256']}\n".encode("utf-8")
        h.update(frame)

    return {
        "schema": "laras.candidate_manifest.2",
        "file_count": len(entries),
        "candidate_sha256": h.hexdigest(),
        "files_digest_only": False,
        "files": entries,
    }


def compute_toolchain_digest(env: dict[str, str]) -> tuple[str, dict[str, str]]:
    versions: dict[str, str] = {}
    for tool, args in (
        ("rustc", ["--version"]),
        ("cargo", ["--version"]),
        ("lean", ["--version"]),
        ("lake", ["--version"]),
        ("python3", ["--version"]),
    ):
        exe = shutil.which(tool, path=env.get("PATH"))
        if not exe:
            versions[tool] = "MISSING"
            continue
        try:
            p = subprocess.run([exe, *args], text=True, capture_output=True, timeout=10, env=env)
            versions[tool] = (p.stdout + p.stderr).strip().splitlines()[0] if (p.stdout or p.stderr) else f"RC_{p.returncode}"
        except Exception as exc:
            versions[tool] = f"ERR:{exc}"
    canon = json.dumps(versions, sort_keys=True, separators=(",", ":")).encode("utf-8")
    return sha256_bytes(canon), versions


def compute_root_env_digest(env: dict[str, str], cwd: Path) -> str:
    subset = {
        "cwd": str(cwd),
        "ELAN_HOME": env.get("ELAN_HOME", ""),
        "PATH": env.get("PATH", ""),
        "USER": env.get("USER", ""),
        "LANG": env.get("LANG", ""),
    }
    return sha256_bytes(json.dumps(subset, sort_keys=True, separators=(",", ":")).encode("utf-8"))


def get_git_info(repo: Path) -> tuple[str, bool]:
    p_head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=repo, text=True, capture_output=True)
    git_head = p_head.stdout.strip() if p_head.returncode == 0 else "UNKNOWN"
    p_stat = subprocess.run(["git", "status", "--porcelain"], cwd=repo, text=True, capture_output=True)
    git_dirty = bool(p_stat.stdout.strip()) if p_stat.returncode == 0 else True
    return git_head, git_dirty


def load_expected_plan(plan_path: Path) -> tuple[dict, str]:
    raw = plan_path.read_bytes()
    plan = json.loads(raw.decode("utf-8"))
    if plan.get("schema") != "laras.expected_plan.1":
        raise ValueError(f"INVALID_EXPECTED_PLAN_SCHEMA: {plan.get('schema')}")
    units = plan.get("units")
    if not isinstance(units, list) or not units:
        raise ValueError("EMPTY_EXPECTED_PLAN")
    seen_ids: set[str] = set()
    for u in units:
        uid = u.get("unit_id")
        if not uid or uid in seen_ids:
            raise ValueError(f"DUPLICATE_OR_MISSING_PLAN_UNIT: {uid}")
        seen_ids.add(uid)
    return plan, sha256_bytes(raw)


def _check_missing_script(argv: list[str], cwd: Path) -> str | None:
    if len(argv) >= 2 and argv[0] == "bash" and argv[1].endswith(".sh"):
        if not (cwd / argv[1]).is_file():
            return argv[1]
    if len(argv) >= 4 and "tools/" in argv[3] and argv[3].endswith(".py"):
        if not (cwd / argv[3]).is_file():
            return argv[3]
    return None


def run_unit(
    spec: dict,
    run_dir: Path,
    run_id: str,
    candidate_sha: str,
    git_head: str,
    toolchain_sha: str,
    expected_plan_sha: str,
    cwd: Path,
    env: dict[str, str],
) -> dict:
    uid = spec["unit_id"]
    argv = list(spec["argv"])
    expected_rc = spec.get("expected_rc", 0)
    timeout_s = spec.get("timeout_s", 300)
    allow_empty_log = bool(spec.get("allow_empty_log", False))

    log_path = run_dir / "logs" / f"{uid}.log"
    event_path = run_dir / "events" / f"{uid}.json"

    start_utc = utc_now()
    t0 = time.monotonic()
    timed_out = False
    signal_num: int | None = None
    rc: int | None = None
    output_bytes = b""
    missing_script = _check_missing_script(argv, cwd)

    if missing_script is not None:
        rc = -1
        output_bytes = f"[COLLECTOR_MISSING_SCRIPT] {missing_script}\n".encode("utf-8")
    else:
        try:
            proc = subprocess.run(
                argv,
                cwd=cwd,
                env=env,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                timeout=timeout_s,
                check=False,
            )
            rc = proc.returncode
            if rc is not None and rc < 0:
                signal_num = -rc
            output_bytes = proc.stdout or b""
        except subprocess.TimeoutExpired as exc:
            timed_out = True
            rc = -999
            out = exc.stdout or b""
            output_bytes = (out if isinstance(out, bytes) else out.encode("utf-8")) + b"\n[COLLECTOR_TIMEOUT]\n"
        except FileNotFoundError as exc:
            rc = 127
            output_bytes = f"[COLLECTOR_EXEC_ERROR] {exc}\n".encode("utf-8")
        except Exception as exc:
            rc = 126
            output_bytes = f"[COLLECTOR_ERROR] {exc}\n".encode("utf-8")

    duration_ms = round((time.monotonic() - t0) * 1000.0, 3)
    end_utc = utc_now()

    log_path.parent.mkdir(parents=True, exist_ok=True)
    log_path.write_bytes(output_bytes)
    raw_sha = sha256_bytes(output_bytes)

    if missing_script is not None:
        status = "FAIL"
        reason = "MISSING_SCRIPT"
    elif timed_out:
        status = "FAIL"
        reason = "TIMEOUT"
    elif signal_num is not None:
        status = "FAIL"
        reason = f"SIGNAL_{signal_num}"
    elif rc == expected_rc:
        if not allow_empty_log and len(output_bytes) == 0:
            status = "FAIL"
            reason = "EMPTY_LOG"
        else:
            status = "PASS" if expected_rc == 0 else "REJECTED_AS_EXPECTED"
            reason = "OK" if expected_rc == 0 else f"EXPECTED_RC_{expected_rc}"
    else:
        status = "FAIL"
        reason = f"UNEXPECTED_RC_{rc}"

    exe_resolved = shutil.which(argv[0], path=env.get("PATH")) if argv else None
    event = {
        "schema": "laras.event.3",
        "unit_id": uid,
        "group": spec.get("group", "suite"),
        "anchor": spec.get("anchor", uid),
        "phase": spec.get("phase", "R08"),
        "argv": argv,
        "exe_path": exe_resolved or (argv[0] if argv else ""),
        "cwd": str(cwd),
        "run_id": run_id,
        "candidate_sha256": candidate_sha,
        "git_head": git_head,
        "toolchain_sha256": toolchain_sha,
        "expected_plan_sha256": expected_plan_sha,
        "start_utc": start_utc,
        "end_utc": end_utc,
        "duration_monotonic_ms": duration_ms,
        "expected_rc": expected_rc,
        "returncode": rc,
        "signal": signal_num,
        "timed_out": timed_out,
        "completed": True,
        "allow_empty_log": allow_empty_log,
        "raw_log": f"logs/{uid}.log",
        "raw_bytes": len(output_bytes),
        "raw_sha256": raw_sha,
        "status": status,
        "reason": reason,
    }
    atomic_write_text(event_path, json.dumps(event, indent=2) + "\n")
    return event


def default_units(repo: Path) -> list[dict]:
    plan_path = repo / "tools/expected_plan.json"
    plan, _ = load_expected_plan(plan_path)
    return list(plan["units"])


def main() -> int:
    parser = argparse.ArgumentParser(description="Collect raw LARAS evidence events.")
    parser.add_argument("--run-dir", "--out-dir", dest="run_dir", type=Path, required=True)
    parser.add_argument("--plan", type=Path, default=None, help="Path to expected_plan.json")
    parser.add_argument("--manifest", type=Path, default=None, help="Custom JSON list of unit specs (non-production)")
    parser.add_argument("--run-id", type=str, default=None)
    parser.add_argument("--candidate-sha256", type=str, default=None)
    parser.add_argument("--cwd", type=Path, default=None)
    args = parser.parse_args()

    repo = Path(__file__).resolve().parents[1]
    cwd = args.cwd.resolve() if args.cwd else repo
    run_dir = args.run_dir.resolve()
    (run_dir / "logs").mkdir(parents=True, exist_ok=True)
    (run_dir / "events").mkdir(parents=True, exist_ok=True)

    run_id = args.run_id or f"run-{datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')}-{os.getpid()}"
    git_head, git_dirty = get_git_info(repo)

    if args.candidate_sha256:
        if not HEX64_RE.match(args.candidate_sha256):
            print(f"ERROR: --candidate-sha256 must be 64-char lowercase hex, got {args.candidate_sha256!r}", file=sys.stderr)
            return 2
        candidate_sha = args.candidate_sha256
        manifest_meta = {"schema": "laras.candidate_manifest.1", "file_count": -1, "candidate_sha256": candidate_sha, "override": True}
    else:
        manifest_meta = compute_candidate_manifest(repo)
        candidate_sha = manifest_meta["candidate_sha256"]

    env = dict(os.environ)
    elan_home = Path.home() / ".cache/m00/elan-home"
    if elan_home.is_dir():
        env["ELAN_HOME"] = str(elan_home)
        env["PATH"] = f"{elan_home / 'bin'}:{env.get('PATH', '')}"

    toolchain_sha, toolchain_versions = compute_toolchain_digest(env)
    root_env_sha = compute_root_env_digest(env, cwd)

    if args.manifest is not None:
        raw_m = args.manifest.read_bytes()
        units = json.loads(raw_m.decode("utf-8"))
        expected_plan_sha = sha256_bytes(raw_m)
    else:
        plan_path = args.plan.resolve() if args.plan else (repo / "tools/expected_plan.json")
        plan, expected_plan_sha = load_expected_plan(plan_path)
        units = list(plan["units"])

    started_utc = utc_now()
    t_all = time.monotonic()
    events: list[dict] = []
    expected_ids: list[str] = []

    for spec in units:
        uid = spec["unit_id"]
        expected_ids.append(uid)
        ev = run_unit(
            spec,
            run_dir,
            run_id,
            candidate_sha,
            git_head,
            toolchain_sha,
            expected_plan_sha,
            cwd,
            env,
        )
        events.append(ev)
        print(f"[{ev['status']}] {uid} ({ev['group']}) rc={ev['returncode']} {ev['duration_monotonic_ms']}ms ({ev['reason']})", flush=True)

    ended_utc = utc_now()
    hist_events = [e for e in events if e.get("group") == "historical"]
    suite_events = [e for e in events if e.get("group") != "historical"]
    cand_manifest_rel = "candidate_manifest.json"
    atomic_write_text(run_dir / cand_manifest_rel, json.dumps(manifest_meta, indent=2) + "\n")
    manifest = {
        "schema": "laras.run_manifest.3",
        "run_id": run_id,
        "candidate_sha256": candidate_sha,
        "candidate_file_count": manifest_meta.get("file_count", -1),
        "candidate_manifest_file": cand_manifest_rel,
        "git_head": git_head,
        "git_dirty": git_dirty,
        "toolchain_sha256": toolchain_sha,
        "toolchain_versions": toolchain_versions,
        "root_env_sha256": root_env_sha,
        "expected_plan_sha256": expected_plan_sha,
        "options": {"plan": str(args.plan) if args.plan else "tools/expected_plan.json"},
        "started_utc": started_utc,
        "ended_utc": ended_utc,
        "total_duration_monotonic_ms": round((time.monotonic() - t_all) * 1000.0, 3),
        "expected_unit_ids": expected_ids,
        "event_files": [f"events/{uid}.json" for uid in expected_ids],
        "counts": {
            "total": len(events),
            "pass": sum(1 for e in events if e["status"] == "PASS"),
            "rejected_as_expected": sum(1 for e in events if e["status"] == "REJECTED_AS_EXPECTED"),
            "fail": sum(1 for e in events if e["status"] == "FAIL"),
            "historical_total": len(hist_events),
            "historical_pass": sum(1 for e in hist_events if e["status"] == "PASS"),
            "suite_total": len(suite_events),
            "suite_pass": sum(1 for e in suite_events if e["status"] == "PASS"),
        },
    }
    atomic_write_text(run_dir / "run_manifest.json", json.dumps(manifest, indent=2) + "\n")
    return 0 if manifest["counts"]["fail"] == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
