#!/usr/bin/env python3
"""Laras Web Meta-Framework recursive `routes/` scanner & `dev` file-watcher.

Stdlib-only maintainer tool (complements pure-Laras `packages/web/web_cli.laras`
until native `getdents64` / `fork` / `kill` / `nanosleep` intrinsics land).

Subcommands:
  scan-routes <routes_dir> <out_file>
  dev <entry.laras> <watch_dir> [--routes-dir <dir>] [--routes-out <file>] [--out <bin>] [--poll <sec>]
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Dict, List, Optional, Tuple

SEG_STATIC = 0
SEG_PARTIAL_DYNAMIC = 1
SEG_DYNAMIC = 2
SEG_REST = 3

WATCH_EXTENSIONS = {".laras", ".css", ".js", ".html", ".toml"}
IGNORE_DIRS = {".git", ".refs", "__pycache__", "node_modules", "target"}

DISPATCH_RUNTIME = """fn segment_matches(pattern: string, p_start: u64, p_end: u64, path: string, s_start: u64, s_end: u64) -> bool:
    p_len := p_end - p_start
    s_len := s_end - s_start
    if p_len >= 2 and str.at(pattern, p_start) == 91 and str.at(pattern, p_end - 1) == 93:
        return s_len > 0
    mut bracket: u64 := p_end
    mut scan: u64 := p_start
    while scan < p_end:
        if str.at(pattern, scan) == 91:
            bracket = scan
            break
        scan = scan + 1
    if bracket < p_end and str.at(pattern, p_end - 1) == 93:
        prefix_len := bracket - p_start
        if s_len <= prefix_len:
            return false
        mut pi: u64 := 0
        while pi < prefix_len:
            if str.at(pattern, p_start + pi) != str.at(path, s_start + pi):
                return false
            pi = pi + 1
        return true
    if p_len != s_len:
        return false
    mut index: u64 := 0
    while index < p_len:
        if str.at(pattern, p_start + index) != str.at(path, s_start + index):
            return false
        index = index + 1
    return true

pub fn route_matches(route_path: string, pattern: string) -> bool:
    path_len := str.len(route_path)
    pat_len := str.len(pattern)
    mut p_idx: u64 := 0
    mut s_idx: u64 := 0
    if p_idx < pat_len and str.at(pattern, p_idx) == 47:
        p_idx = p_idx + 1
    if s_idx < path_len and str.at(route_path, s_idx) == 47:
        s_idx = s_idx + 1
    if p_idx == pat_len and s_idx == path_len:
        return true
    while p_idx < pat_len and s_idx < path_len:
        mut p_end: u64 := p_idx
        while p_end < pat_len and str.at(pattern, p_end) != 47:
            p_end = p_end + 1
        if p_end - p_idx >= 5 and str.at(pattern, p_idx) == 91 and str.at(pattern, p_idx + 1) == 46 and str.at(pattern, p_idx + 2) == 46 and str.at(pattern, p_idx + 3) == 46 and str.at(pattern, p_end - 1) == 93:
            return true
        mut s_end: u64 := s_idx
        while s_end < path_len and str.at(route_path, s_end) != 47:
            s_end = s_end + 1
        if segment_matches(pattern, p_idx, p_end, route_path, s_idx, s_end) == false:
            return false
        p_idx = p_end
        s_idx = s_end
        if p_idx < pat_len and str.at(pattern, p_idx) == 47:
            p_idx = p_idx + 1
        if s_idx < path_len and str.at(route_path, s_idx) == 47:
            s_idx = s_idx + 1
    return p_idx == pat_len and s_idx == path_len

pub fn extract_param_bytes(route_path: string, pattern: string, param_index: u64, mut out_buffer: slice<mut u8>, out_offset: u64) -> u64:
    path_len := str.len(route_path)
    pat_len := str.len(pattern)
    mut p_idx: u64 := 0
    mut s_idx: u64 := 0
    mut current_param: u64 := 0
    if p_idx < pat_len and str.at(pattern, p_idx) == 47:
        p_idx = p_idx + 1
    if s_idx < path_len and str.at(route_path, s_idx) == 47:
        s_idx = s_idx + 1
    while p_idx < pat_len and s_idx < path_len:
        mut p_end: u64 := p_idx
        while p_end < pat_len and str.at(pattern, p_end) != 47:
            p_end = p_end + 1
        if p_end - p_idx >= 5 and str.at(pattern, p_idx) == 91 and str.at(pattern, p_idx + 1) == 46 and str.at(pattern, p_idx + 2) == 46 and str.at(pattern, p_idx + 3) == 46 and str.at(pattern, p_end - 1) == 93:
            if current_param == param_index:
                mut write_idx: u64 := 0
                while s_idx + write_idx < path_len:
                    out_buffer[out_offset + write_idx] = str.at(route_path, s_idx + write_idx) as u8
                    write_idx = write_idx + 1
                return write_idx
            return 0
        mut s_end: u64 := s_idx
        while s_end < path_len and str.at(route_path, s_end) != 47:
            s_end = s_end + 1
        mut bracket: u64 := p_end
        mut scan: u64 := p_idx
        while scan < p_end:
            if str.at(pattern, scan) == 91:
                bracket = scan
                break
            scan = scan + 1
        if bracket < p_end and str.at(pattern, p_end - 1) == 93:
            if current_param == param_index:
                val_start := s_idx + (bracket - p_idx)
                mut write_idx: u64 := 0
                while val_start + write_idx < s_end:
                    out_buffer[out_offset + write_idx] = str.at(route_path, val_start + write_idx) as u8
                    write_idx = write_idx + 1
                return write_idx
            current_param = current_param + 1
        p_idx = p_end
        s_idx = s_end
        if p_idx < pat_len and str.at(pattern, p_idx) == 47:
            p_idx = p_idx + 1
        if s_idx < path_len and str.at(route_path, s_idx) == 47:
            s_idx = s_idx + 1
    return 0
"""


def classify_segment(segment: str) -> int:
    if segment.startswith("[...") and segment.endswith("]") and len(segment) >= 5:
        return SEG_REST
    if segment.startswith("[") and segment.endswith("]") and len(segment) >= 3:
        return SEG_DYNAMIC
    if "[" in segment and "]" in segment:
        return SEG_PARTIAL_DYNAMIC
    return SEG_STATIC


def route_sort_key(pattern: str) -> Tuple:
    """Astro 5-rule deterministic precedence sort key (smaller sorts first)."""
    parts = [p for p in pattern.strip("/").split("/") if p]
    if not parts:
        return (0, (), 0, pattern)
    kinds = tuple(classify_segment(p) for p in parts)
    has_rest = 1 if kinds[-1] == SEG_REST else 0
    return (has_rest, kinds, -len(parts), pattern)


def file_to_pattern(rel_path: Path) -> str:
    stem_parts = list(rel_path.with_suffix("").parts)
    if stem_parts and stem_parts[-1] == "index":
        stem_parts = stem_parts[:-1]
    if not stem_parts:
        return "/"
    return "/" + "/".join(stem_parts)


def pattern_to_openapi_path(pattern: str) -> str:
    """Convert `[id]` -> `{id}` and `[...rest]` -> `{rest}` for OpenAPI 3.1."""
    out = re.sub(r"\[\.\.\.([^\]]+)\]", r"{\1}", pattern)
    return re.sub(r"\[([^\]]+)\]", r"{\1}", out)


def write_openapi_spec(routes: List[Tuple[str, Path, List[int]]], openapi_out: Path) -> None:
    paths: Dict[str, dict] = {}
    for handler_id, (pattern, rel_file, _kinds) in enumerate(routes, start=1):
        oa_path = pattern_to_openapi_path(pattern)
        params = re.findall(r"\[(?:\.\.\.)?([^\]]+)\]", pattern)
        param_entries = [
            {
                "name": name,
                "in": "path",
                "required": True,
                "schema": {"type": "string"},
            }
            for name in params
        ]
        operation_id = re.sub(r"[^a-zA-Z0-9_]", "_", rel_file.with_suffix("").as_posix())
        op_obj: dict = {
            "operationId": f"route_{handler_id}_{operation_id}",
            "responses": {
                "200": {"description": "OK"},
                "400": {"description": "Bad Request (invalid path encoding or input)"},
                "403": {"description": "Forbidden (CSRF or RBAC policy)"},
            },
        }
        if param_entries:
            op_obj["parameters"] = param_entries
        paths[oa_path] = {"get": op_obj}

    spec = {
        "openapi": "3.1.0",
        "info": {
            "title": "Laras Web Meta-Framework API",
            "version": "0.1.0",
        },
        "paths": paths,
    }
    openapi_out.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_path = tempfile.mkstemp(prefix=".openapi_", suffix=".json", dir=str(openapi_out.parent))
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            json.dump(spec, handle, indent=2)
            handle.write("\n")
        os.replace(tmp_path, openapi_out)
    except Exception:
        if os.path.exists(tmp_path):
            os.unlink(tmp_path)
        raise


def scan_routes(routes_dir: Path, out_file: Path, openapi_out: Optional[Path] = None) -> int:
    if not routes_dir.is_dir():
        print(f"DEV_RUNNER_ERROR: routes directory not found: {routes_dir}", file=sys.stderr)
        return 1

    routes: List[Tuple[str, Path, List[int]]] = []
    layouts: Dict[str, str] = {}
    errors: Dict[str, str] = {}

    for root, dirs, files in os.walk(routes_dir):
        dirs[:] = sorted(d for d in dirs if d not in IGNORE_DIRS and not d.startswith("."))
        root_path = Path(root)
        rel_dir = root_path.relative_to(routes_dir)
        scope = "/" if str(rel_dir) == "." else "/" + "/".join(rel_dir.parts)
        for name in sorted(files):
            if not name.endswith(".laras"):
                continue
            rel_file = rel_dir / name
            if name == "+layout.laras":
                layouts[scope] = f"routes/{rel_file.as_posix()}"
            elif name == "+error.laras":
                errors[scope] = f"routes/{rel_file.as_posix()}"
            else:
                pattern = file_to_pattern(rel_file)
                parts = [p for p in pattern.strip("/").split("/") if p]
                kinds = [classify_segment(p) for p in parts]
                routes.append((pattern, rel_file, kinds))

    routes.sort(key=lambda item: route_sort_key(item[0]))

    lines: List[str] = [
        "#! Auto-generated by `packages/web/dev_runner.py scan-routes`.",
        "#! Ordered deterministically by 5-rule route precedence.",
        "",
    ]
    all_scopes = sorted(set(layouts.keys()) | set(errors.keys()))
    for scope in all_scopes:
        layout = layouts.get(scope, "")
        error = errors.get(scope, "")
        lines.append(f'# scope="{scope}" layout="{layout}" error="{error}"')

    for handler_id, (pattern, rel_file, kinds) in enumerate(routes, start=1):
        top_kind = max(kinds) if kinds else SEG_STATIC
        handler_name = re.sub(r"[^a-zA-Z0-9_]", "_", rel_file.with_suffix("").as_posix()) + "_handler"
        params = re.findall(r"\[(?:\.\.\.)?([^\]]+)\]", pattern)
        param_meta = ",".join(params)
        lines.append(f'# id={handler_id} kind={top_kind} route="{pattern}" params="{param_meta}" -> {handler_name}')

    lines.append("")
    lines.append(DISPATCH_RUNTIME.rstrip())
    lines.append("")
    lines.append("pub fn dispatch_route_id(method: u64, route_path: string) -> u64:")
    if not routes:
        lines.append("    return 0")
    else:
        for index, (pattern, _rel_file, _kinds) in enumerate(routes, start=1):
            keyword = "if" if index == 1 else "elif"
            lines.append(f'    {keyword} route_matches(route_path, "{pattern}"):')
            lines.append(f"        return {index}")
        lines.append("    return 0")
    lines.append("")

    out_file.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp_path = tempfile.mkstemp(prefix=".routes_", suffix=".laras", dir=str(out_file.parent))
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            handle.write("\n".join(lines))
        os.replace(tmp_path, out_file)
    except Exception:
        if os.path.exists(tmp_path):
            os.unlink(tmp_path)
        raise

    print(f"SCAN_ROUTES_OK: count={len(routes)} layouts={len(layouts)} errors={len(errors)} out={out_file}")
    if openapi_out is not None:
        write_openapi_spec(routes, openapi_out)
        print(f"OPENAPI_GEN_OK: paths={len(routes)} out={openapi_out}")
    return 0


def snapshot_tree(watch_dir: Path) -> str:
    hasher = hashlib.sha256()
    for root, dirs, files in os.walk(watch_dir):
        dirs[:] = sorted(d for d in dirs if d not in IGNORE_DIRS and not d.startswith("."))
        for name in sorted(files):
            path = Path(root) / name
            if path.suffix not in WATCH_EXTENSIONS:
                continue
            try:
                stat = path.stat()
                hasher.update(str(path.relative_to(watch_dir)).encode("utf-8"))
                hasher.update(f":{stat.st_mtime_ns}:{stat.st_size}\n".encode("utf-8"))
            except OSError:
                continue
    return hasher.hexdigest()


def stop_process_group(proc: Optional[subprocess.Popen], timeout: float = 3.0) -> None:
    if proc is None or proc.poll() is not None:
        return
    try:
        os.killpg(os.getpgid(proc.pid), signal.SIGTERM)
    except ProcessLookupError:
        return
    try:
        proc.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        try:
            os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
        except ProcessLookupError:
            pass
        proc.wait(timeout=timeout)


def run_dev(
    entry: Path,
    watch_dir: Path,
    routes_dir: Optional[Path],
    routes_out: Optional[Path],
    out_bin: Path,
    poll_seconds: float,
) -> int:
    if not entry.is_file():
        print(f"DEV_RUNNER_ERROR: entry file not found: {entry}", file=sys.stderr)
        return 1
    if not watch_dir.is_dir():
        print(f"DEV_RUNNER_ERROR: watch directory not found: {watch_dir}", file=sys.stderr)
        return 1

    running: Optional[subprocess.Popen] = None
    shutting_down = False

    def handle_signal(_signum: int, _frame: object) -> None:
        nonlocal shutting_down
        shutting_down = True

    signal.signal(signal.SIGINT, handle_signal)
    signal.signal(signal.SIGTERM, handle_signal)

    def rebuild_and_restart() -> bool:
        nonlocal running
        if routes_dir is not None and routes_out is not None:
            rc = scan_routes(routes_dir, routes_out)
            if rc != 0:
                print("DEV_RUNNER: route scan failed; keeping previous server", flush=True)
                return False
        tmp_bin = out_bin.with_suffix(".dev_tmp")
        if tmp_bin.exists():
            tmp_bin.unlink()
        build = subprocess.run(["laras", "build", str(entry), str(tmp_bin)], capture_output=True, text=True)
        if build.returncode != 0:
            print(f"DEV_RUNNER: build failed (exit {build.returncode}); keeping previous server", flush=True)
            if build.stderr.strip():
                print(build.stderr.strip(), flush=True)
            elif build.stdout.strip():
                print(build.stdout.strip(), flush=True)
            if tmp_bin.exists():
                tmp_bin.unlink()
            return False
        os.replace(tmp_bin, out_bin)
        stop_process_group(running)
        running = subprocess.Popen(
            [str(out_bin)],
            start_new_session=True,
        )
        print(f"DEV_RUNNER: restarted pid={running.pid} bin={out_bin}", flush=True)
        return True

    try:
        last_digest = snapshot_tree(watch_dir)
        rebuild_and_restart()
        while not shutting_down:
            time.sleep(poll_seconds)
            if shutting_down:
                break
            current_digest = snapshot_tree(watch_dir)
            if current_digest != last_digest:
                last_digest = current_digest
                print("DEV_RUNNER: change detected, rebuilding...", flush=True)
                rebuild_and_restart()
    finally:
        old_pid = running.pid if running is not None else None
        stop_process_group(running)
        if old_pid is not None:
            print(f"DEV_RUNNER: stopped pid={old_pid} (clean shutdown)", flush=True)
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description="Laras Web recursive route scanner & dev watcher")
    sub = parser.add_subparsers(dest="command", required=True)

    p_scan = sub.add_parser("scan-routes", help="Recursively scan routes/ and emit generated_routes.laras")
    p_scan.add_argument("routes_dir", type=Path)
    p_scan.add_argument("out_file", type=Path)
    p_scan.add_argument("--openapi", type=Path, default=None, help="Optional OpenAPI 3.1.0 JSON output path")

    p_dev = sub.add_parser("dev", help="Watch files, auto-rebuild, and gracefully restart server")
    p_dev.add_argument("entry", type=Path)
    p_dev.add_argument("watch_dir", type=Path)
    p_dev.add_argument("--routes-dir", type=Path, default=None)
    p_dev.add_argument("--routes-out", type=Path, default=None)
    p_dev.add_argument("--openapi", type=Path, default=None)
    p_dev.add_argument("--out", type=Path, default=Path("/tmp/laras_dev_server"))
    p_dev.add_argument("--poll", type=float, default=0.25)

    args = parser.parse_args()
    if args.command == "scan-routes":
        return scan_routes(args.routes_dir, args.out_file, args.openapi)
    return run_dev(args.entry, args.watch_dir, args.routes_dir, args.routes_out, args.out, args.poll)


if __name__ == "__main__":
    raise SystemExit(main())
