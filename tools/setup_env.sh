#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"

echo "== LARAS Environment Check =="
echo "ROOT=$ROOT"
echo "ELAN_HOME=${ELAN_HOME:-<unset>}"
echo "rustc: $(rustc --version)"
echo "cargo: $(cargo --version)"
echo "lean: $(lean --version)"
echo "lake: $(lake --version)"
echo "ld: $(ld --version | head -n1)"
echo "objdump: $(objdump --version | head -n1)"
echo "python3: $(python3 --version)"
if command -v nasm >/dev/null 2>&1; then
  echo "nasm: $(nasm --version | head -n1)"
else
  echo "nasm: <absent - optional historical witness only>"
fi
echo "SETUP_ENV OK"
