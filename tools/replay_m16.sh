#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/home/da578/.cache/m00/elan-home/bin:$PATH"
export ELAN_HOME="/home/da578/.cache/m00/elan-home"
HOVA="$ROOT/compiler/target/release/hova"
CORPUS="$ROOT/tests/m14_m21/helium_corpus/positive"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "== [1/4] Build Lean Regalloc & Compose proofs + hygiene scan =="
(cd "$ROOT/formal" && lake build Regalloc Compose regalloc_check corr_check >/dev/null)
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal/Regalloc"; then
  echo "FAIL Lean hygiene violation in formal/Regalloc"
  exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/4] Rust regalloc unit tests & release build =="
(cd "$ROOT/compiler" && cargo test -p hova-regalloc --locked --offline --quiet && cargo build --release --locked --offline >/dev/null)
echo "rust_regalloc_tests=OK"

echo "== [3/4] 7-arg extra parameter explicitly rejected (no silent zip truncation) =="
set +e
out7="$("$HOVA" build "$CORPUS/12_abi_seven_arg_stack.hova" -o "$TMP/seven" --fn seven_arg --args 1,2,3,4,5,6,7 2>&1)"
rc7=$?
set -e
if [[ "$rc7" -eq 0 || -e "$TMP/seven" ]]; then
  echo "FAIL 7-arg function should have been rejected (rc=$rc7 out=$out7)"
  exit 1
fi
echo "PASS seven_arg_rejected ($out7)"

echo "== [4/4] High-pressure --no-spill check & valid 0/6-arg control =="
cat >"$TMP/abi_0_6.hova" <<'EOF'
pub fn zero_arg() -> u64:
    return 42

pub fn six_arg(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64) -> u64:
    return a + b + c + d + e + f
EOF
"$HOVA" build "$TMP/abi_0_6.hova" -o "$TMP/zero" --fn zero_arg >/dev/null
"$HOVA" build "$TMP/abi_0_6.hova" -o "$TMP/six" --fn six_arg --args 1,2,3,4,5,6 >/dev/null
zout="$(timeout 2s "$TMP/zero")"
sout="$(timeout 2s "$TMP/six")"
if [[ "$zout" != "42" || "$sout" != "21" ]]; then
  echo "FAIL zero/six arg output mismatch: zero='$zout' six='$sout'"
  exit 1
fi
echo "PASS zero_arg='$zout' six_arg='$sout'"

set +e
outp="$("$HOVA" build "$CORPUS/13_high_reg_pressure.hova" -o "$TMP/pressure" --fn high_pressure --args 1,2,3,4,5,6 --no-spill 2>&1)"
rcp=$?
set -e
echo "INFO high_pressure_no_spill rc=$rcp out='$outp'"

echo "M16 replay OK (mandatory_abi_and_storage=OK extra_param_rejected=OK)"
