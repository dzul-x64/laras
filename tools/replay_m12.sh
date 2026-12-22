#!/usr/bin/env bash
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"
export PATH="$ELAN_HOME/bin:$PATH"

echo "== [1/3] Lean PO-04 Opt proofs (const fold + copy prop) and hygiene scan"
lake --dir "$ROOT/formal" build Opt
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal/Opt" "$ROOT/formal/Opt.lean"; then
  echo "ERROR: forbidden Lean construct found"; exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/3] Rust laras-opt tests, CLI release build and zero-dependency check"
(cd "$ROOT/compiler" && cargo test -p laras-opt --quiet && cargo build --release --quiet)
EXT_DEPS="$(cd "$ROOT/compiler" && cargo tree --prefix none --edges normal | grep -vE '^$|^laras-(frontend|semantic|sir|mir|regalloc|encode|link|abi|memory|unsafe-check|opt|ext|cli)\b' || true)"
if [[ -n "$EXT_DEPS" ]]; then
  echo "ERROR: unexpected external deps: $EXT_DEPS"; exit 1
fi
echo "rust_external_deps=0"

echo "== [3/3] Unified CLI laras report and laras check-policies"
RUST_BIN="$ROOT/compiler/target/release/laras"
F_INT="$ROOT/tests/m02/helium_fixtures/positive/01_checked_and_wrapping.laras"
rep="$("$RUST_BIN" report "$F_INT")"
echo "$rep"
if ! echo "$rep" | grep -q "^REPORT_OK format_idempotent=true "; then
  echo "ERROR: unexpected report output: $rep"; exit 1
fi
pol="$("$RUST_BIN" check-policies)"
echo "$pol"
if [[ "$pol" != "POLICIES_OK abi=OK memory=OK unsafe=OK opt=OK ext=OK" ]]; then
  echo "ERROR: unexpected check-policies output: $pol"; exit 1
fi
echo "M12 replay OK (trap_preserving_opt=OK report_and_policies=OK)"
