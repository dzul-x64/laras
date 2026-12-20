#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/home/da578/.cache/m00/elan-home/bin:$PATH"
export ELAN_HOME="/home/da578/.cache/m00/elan-home"
HOVA="$ROOT/compiler/target/release/hova"
SRC="$ROOT/tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.hova"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "== [1/3] Lean Ext matrix proofs & hova check-policies =="
(cd "$ROOT/formal" && lake build Ext >/dev/null)
"$HOVA" check-policies >/dev/null
echo "PASS ext_proofs_and_policies"

echo "== [2/3] Valid baseline64 control on denial harness =="
"$HOVA" build "$SRC" -o "$TMP/ctrl_ok" --fn checked_add_u8 --args 120,5 --target baseline64 >/dev/null
out="$(timeout 2s "$TMP/ctrl_ok")"
if [[ "$out" != "125" ]]; then
  echo "FAIL baseline64 control expected 125 got '$out'"
  exit 1
fi
echo "PASS baseline64_control (125)"

echo "== [3/3] Table-driven deferred & unknown feature/target denial regression =="
deny_case() {
  local label="$1"
  shift
  local out_file="$TMP/deny_${label}"
  rm -f "$out_file"
  set +e
  "$HOVA" build "$SRC" -o "$out_file" --fn checked_add_u8 --args 120,5 "$@" >/dev/null 2>&1
  local rc=$?
  set -e
  if [[ "$rc" -eq 0 ]]; then
    echo "FAIL $label: expected nonzero exit, got 0"
    exit 1
  fi
  if [[ -e "$out_file" ]]; then
    echo "FAIL $label: output artifact was emitted despite denial"
    exit 1
  fi
  echo "PASS denied_${label} (rc=$rc no_artifact=true)"
}

deny_case "deferred_relaxed" --feature relaxedWeakMemory
deny_case "deferred_riscv64_feat" --feature riscv64Target
deny_case "deferred_aarch64_feat" --feature aarch64Target
deny_case "deferred_avx512" --feature avx512
deny_case "deferred_riscv64_target" --target riscv64Target
deny_case "deferred_aarch64_target" --target aarch64Target
deny_case "mixed_auth_and_avx512" --feature fpF64CanonicalNan --feature avx512
deny_case "mixed_auth_and_relaxed" --feature atomicAcqRel --feature relaxedWeakMemory
deny_case "unknown_feature" --feature speculativeVectorX
deny_case "unknown_target" --target sparc64

echo "M20 replay OK (idde_matrix=OK deferred_denials=10 baseline_ctrl=OK)"
