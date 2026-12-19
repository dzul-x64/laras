#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export ELAN_HOME="${ELAN_HOME:-/home/da578/.cache/m00/elan-home}"
export PATH="$ELAN_HOME/bin:$PATH"

echo "== [1/2] Lean PO-12 Memory proofs and hygiene scan"
lake --dir "$ROOT/formal" build Memory
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal/Memory" "$ROOT/formal/Memory.lean"; then
  echo "ERROR: forbidden Lean construct found"; exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/2] Rust hova-memory tests and zero-dependency check"
(cd "$ROOT/compiler" && cargo test -p hova-memory --quiet)
EXT_DEPS="$(cd "$ROOT/compiler" && cargo tree -p hova-memory --prefix none --edges normal | grep -vE '^$|^hova-memory\b' || true)"
if [[ -n "$EXT_DEPS" ]]; then
  echo "ERROR: unexpected external deps: $EXT_DEPS"; exit 1
fi
echo "rust_external_deps=0"
echo "M10 replay OK (memory_provenance_bounds_alias=OK)"
