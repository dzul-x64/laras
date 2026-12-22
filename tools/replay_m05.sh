#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"
export PATH="$ELAN_HOME/bin:$PATH"

echo "== [1/4] Lean PO-06 proofs, regalloc_check build and hygiene scan"
lake --dir "$ROOT/formal" build Regalloc regalloc_check

if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' \
  "$ROOT/formal/Regalloc" "$ROOT/formal/Regalloc.lean" "$ROOT/formal/RegallocCheck.lean"; then
  echo "ERROR: forbidden Lean construct found"
  exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/4] Rust regalloc tests, release build and dependency check"
(cd "$ROOT/compiler" && cargo test --quiet && cargo build --release --quiet)
EXT_DEPS="$(cd "$ROOT/compiler" && cargo tree --prefix none --edges normal | grep -vE '^$|^laras-(frontend|semantic|sir|mir|regalloc|encode|link|abi|memory|unsafe-check|opt|ext|cli)\b' || true)"
if [[ -n "$EXT_DEPS" ]]; then
  echo "ERROR: unexpected external Cargo dependencies:"
  echo "$EXT_DEPS"
  exit 1
fi
echo "rust_external_deps=0"

echo "== [3/4] Lean vs Rust deterministic allocation comparison on vertical slice"
LEAN_BIN="$ROOT/formal/.lake/build/bin/regalloc_check"
RUST_BIN="$ROOT/compiler/target/release/laras"
FIXTURES=(
  "$ROOT/tests/m02/helium_fixtures/positive/01_checked_and_wrapping.laras"
  "$ROOT/tests/m02/helium_fixtures/positive/06_control_flow_and_loops.laras"
  "$ROOT/tests/m02/helium_fixtures/positive/07_labels_and_valid_jump.laras"
)

validated=0
for f in "${FIXTURES[@]}"; do
  base="$(basename "$f")"
  l1="$("$LEAN_BIN" alloc "$f")"
  l2="$("$LEAN_BIN" alloc "$f")"
  r1="$("$RUST_BIN" alloc-mir "$f")"
  r2="$("$RUST_BIN" alloc-mir "$f")"
  if [[ "$l1" != "$l2" || "$r1" != "$r2" ]]; then
    echo "ERROR: non-deterministic allocation on $base"
    exit 1
  fi
  if [[ "$l1" != "$r1" ]]; then
    echo "ERROR: Lean/Rust allocation mismatch on $base"
    echo "--- Lean ---"
    echo "$l1"
    echo "--- Rust ---"
    echo "$r1"
    exit 1
  fi
  echo "PASS alloc $base"
  validated=$((validated + 1))
done

echo "== [4/4] High-pressure spill vs --no-spill rejection check"
f="$ROOT/tests/m02/helium_fixtures/positive/01_checked_and_wrapping.laras"
lspill="$("$LEAN_BIN" alloc "$f" --pool 2)"
rspill="$("$RUST_BIN" alloc-mir "$f" --pool 2)"
if [[ "$lspill" != "$rspill" ]]; then
  echo "ERROR: Lean/Rust --pool 2 mismatch"
  echo "--- Lean ---"
  echo "$lspill"
  echo "--- Rust ---"
  echo "$rspill"
  exit 1
fi
if ! echo "$rspill" | grep -q "spills=[1-9]"; then
  echo "ERROR: expected spills >= 1 under --pool 2"
  echo "$rspill"
  exit 1
fi
set +e
lnospill="$("$LEAN_BIN" alloc "$f" --pool 2 --no-spill)"
lrc=$?
rnospill="$("$RUST_BIN" alloc-mir "$f" --pool 2 --no-spill)"
rrc=$?
set -e
if [[ "$lrc" -eq 0 || "$rrc" -eq 0 ]]; then
  echo "ERROR: --no-spill should reject under --pool 2 (lrc=$lrc rrc=$rrc)"
  exit 1
fi
if ! echo "$lnospill" | grep -q "SPILL_FORBIDDEN" || ! echo "$rnospill" | grep -q "SPILL_FORBIDDEN"; then
  echo "ERROR: expected SPILL_FORBIDDEN diagnostic"
  echo "Lean: $lnospill"
  echo "Rust: $rnospill"
  exit 1
fi
echo "PASS spill_vs_no_spill (--pool 2)"
echo "M05 replay OK (validated=$validated spill_check=OK)"
