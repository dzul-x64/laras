#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"
export PATH="$ELAN_HOME/bin:$PATH"

echo "== [1/2] Lean PO-12 Ext matrix proofs and hygiene scan"
lake --dir "$ROOT/formal" build Ext
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal/Ext" "$ROOT/formal/Ext.lean"; then
  echo "ERROR: forbidden Lean construct found"; exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/2] Rust laras-ext tests and zero-dependency check"
(cd "$ROOT/compiler" && cargo test -p laras-ext --quiet)
EXT_DEPS="$(cd "$ROOT/compiler" && cargo tree -p laras-ext --prefix none --edges normal | grep -vE '^$|^laras-ext\b' || true)"
if [[ -n "$EXT_DEPS" ]]; then
  echo "ERROR: unexpected external deps: $EXT_DEPS"; exit 1
fi
echo "rust_external_deps=0"
echo "M13 replay OK (ext_matrix_and_deferrals=OK)"
