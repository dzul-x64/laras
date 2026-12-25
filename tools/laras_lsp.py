#!/usr/bin/env python3
"""Minimal Stage 07 LSP stdio server adaptor for Laras.

Isolated under tools/ so the self-hosted compiler remains zero-Python.
Delegates diagnostics and canonical formatting to the real `laras` CLI:
  - initialize / initialized / shutdown / exit
  - textDocument/didOpen, didChange, didClose -> publishDiagnostics
  - textDocument/formatting -> canonical `laras fmt`

Never executes user code and never writes persistent caches per keystroke.
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import tempfile
import urllib.parse
from pathlib import Path
from typing import Any


def _find_laras_cli() -> str:
    return os.environ.get("LARAS_BIN", "laras")


def _uri_to_path(uri: str) -> str:
    parsed = urllib.parse.urlparse(uri)
    path = urllib.parse.unquote(parsed.path)
    if os.name == "nt" and len(path) >= 3 and path[0] == "/" and path[2] == ":":
        path = path[1:]
    return path


def _offset_to_pos(text: str, offset: int) -> dict[str, int]:
    offset = max(0, min(offset, len(text)))
    line = text.count("\n", 0, offset)
    last_nl = text.rfind("\n", 0, offset)
    col = offset if last_nl < 0 else offset - last_nl - 1
    return {"line": line, "character": col}


def _read_msg(stream: Any) -> dict[str, Any] | None:
    headers: dict[str, str] = {}
    while True:
        line = stream.readline()
        if not line:
            return None
        s = line.decode("ascii", errors="replace").strip()
        if not s:
            break
        if ":" in s:
            k, v = s.split(":", 1)
            headers[k.strip().lower()] = v.strip()
    length = int(headers.get("content-length", "0"))
    if length <= 0:
        return None
    body = stream.read(length)
    if not body:
        return None
    return json.loads(body.decode("utf-8"))


def _write_msg(stream: Any, payload: dict[str, Any]) -> None:
    raw = json.dumps(payload, separators=(",", ":")).encode("utf-8")
    stream.write(f"Content-Length: {len(raw)}\r\n\r\n".encode("ascii"))
    stream.write(raw)
    stream.flush()


def _run_check(laras_bin: str, text: str) -> list[dict[str, Any]]:
    fd, tmp_path = tempfile.mkstemp(prefix="laras_lsp_", suffix=".laras")
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as fh:
            fh.write(text)
        proc = subprocess.run(
            [laras_bin, "check", tmp_path],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=15,
        )
        if proc.returncode == 0:
            return []
        output = (proc.stderr + "\n" + proc.stdout).strip()
        diags: list[dict[str, Any]] = []
        m2 = re.search(r"(E2_ERR\s+\d+)\s+(\d+):(\d+)", output)
        m1 = re.search(r"(E1\s+\d+)\s+(\d+)", output)
        if m2:
            code = m2.group(1)
            ln = max(0, int(m2.group(2)) - 1)
            col = max(0, int(m2.group(3)) - 1)
            pos = {"line": ln, "character": col}
            diags.append(
                {
                    "range": {"start": pos, "end": {"line": ln, "character": col + 1}},
                    "severity": 1,
                    "source": "laras",
                    "code": code,
                    "message": output.splitlines()[0],
                }
            )
        elif m1:
            code = m1.group(1)
            off = int(m1.group(2))
            pos = _offset_to_pos(text, off)
            diags.append(
                {
                    "range": {"start": pos, "end": {"line": pos["line"], "character": pos["character"] + 1}},
                    "severity": 1,
                    "source": "laras",
                    "code": code,
                    "message": output.splitlines()[0],
                }
            )
        else:
            diags.append(
                {
                    "range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 1}},
                    "severity": 1,
                    "source": "laras",
                    "message": output or f"laras check failed (exit {proc.returncode})",
                }
            )
        return diags
    finally:
        try:
            os.unlink(tmp_path)
        except OSError:
            pass


def _run_fmt(laras_bin: str, text: str) -> str | None:
    fd, tmp_path = tempfile.mkstemp(prefix="laras_fmt_", suffix=".laras")
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as fh:
            fh.write(text)
        proc = subprocess.run(
            [laras_bin, "fmt", tmp_path],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=15,
        )
        if proc.returncode != 0:
            return None
        return Path(tmp_path).read_text(encoding="utf-8")
    finally:
        try:
            os.unlink(tmp_path)
        except OSError:
            pass


def main() -> int:
    laras_bin = _find_laras_cli()
    docs: dict[str, tuple[int, str]] = {}
    stdin = sys.stdin.buffer
    stdout = sys.stdout.buffer
    shutdown_seen = False

    while True:
        msg = _read_msg(stdin)
        if msg is None:
            return 0 if shutdown_seen else 1
        method = msg.get("method")
        msg_id = msg.get("id")
        params = msg.get("params") or {}

        if method == "initialize":
            _write_msg(
                stdout,
                {
                    "jsonrpc": "2.0",
                    "id": msg_id,
                    "result": {
                        "capabilities": {
                            "textDocumentSync": 1,
                            "documentFormattingProvider": True,
                        },
                        "serverInfo": {"name": "laras-lsp", "version": "0.1.0"},
                    },
                },
            )
        elif method == "textDocument/didOpen":
            td = params.get("textDocument") or {}
            uri = td.get("uri", "")
            ver = int(td.get("version", 0))
            text = td.get("text", "")
            docs[uri] = (ver, text)
            _write_msg(
                stdout,
                {
                    "jsonrpc": "2.0",
                    "method": "textDocument/publishDiagnostics",
                    "params": {"uri": uri, "version": ver, "diagnostics": _run_check(laras_bin, text)},
                },
            )
        elif method == "textDocument/didChange":
            td = params.get("textDocument") or {}
            uri = td.get("uri", "")
            ver = int(td.get("version", 0))
            changes = params.get("contentChanges") or []
            if changes:
                text = changes[-1].get("text", "")
                docs[uri] = (ver, text)
                _write_msg(
                    stdout,
                    {
                        "jsonrpc": "2.0",
                        "method": "textDocument/publishDiagnostics",
                        "params": {"uri": uri, "version": ver, "diagnostics": _run_check(laras_bin, text)},
                    },
                )
        elif method == "textDocument/didClose":
            td = params.get("textDocument") or {}
            uri = td.get("uri", "")
            docs.pop(uri, None)
            _write_msg(
                stdout,
                {
                    "jsonrpc": "2.0",
                    "method": "textDocument/publishDiagnostics",
                    "params": {"uri": uri, "diagnostics": []},
                },
            )
        elif method == "textDocument/formatting":
            td = params.get("textDocument") or {}
            uri = td.get("uri", "")
            entry = docs.get(uri)
            edits: list[dict[str, Any]] = []
            if entry is not None:
                _, text = entry
                formatted = _run_fmt(laras_bin, text)
                if formatted is not None and formatted != text:
                    end_pos = _offset_to_pos(text, len(text))
                    edits.append(
                        {
                            "range": {"start": {"line": 0, "character": 0}, "end": end_pos},
                            "newText": formatted,
                        }
                    )
            _write_msg(stdout, {"jsonrpc": "2.0", "id": msg_id, "result": edits})
        elif method == "shutdown":
            shutdown_seen = True
            _write_msg(stdout, {"jsonrpc": "2.0", "id": msg_id, "result": None})
        elif method == "exit":
            return 0 if shutdown_seen else 1


if __name__ == "__main__":
    raise SystemExit(main())
