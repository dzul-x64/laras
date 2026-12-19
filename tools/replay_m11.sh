#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export ELAN_HOME="${ELAN_HOME:-/home/da578/.cache/m00/elan-home}"
export PATH="$ELAN_HOME/bin:$PATH"

echo "== [1/2] Lean PO-12 Unsafe proofs and hygiene scan"
lake --dir "$ROOT/formal" build Unsafe
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal/Unsafe" "$ROOT/formal/Unsafe.lean"; then
  echo "ERROR: forbidden Lean construct found"; exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/2] Rust hova-unsafe-check tests and zero-dependency check"
(cd "$ROOT/compiler" && cargo test -p hova-unsafe-check --quiet)
EXT_DEPS="$(cd "$ROOT/compiler" && cargo tree -p hova-unsafe-check --prefix none --edges normal | grep -vE '^$|^hova-unsafe-check\b' || true)"
if [[ -n "$EXT_DEPS" ]]; then
  echo "ERROR: unexpected external deps: $EXT_DEPS"; exit 1
fi
echo "rust_external_deps=0"
echo "M11 replay OK (unsafe_privilege_static_only=OK)"
