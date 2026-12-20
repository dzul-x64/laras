#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/home/da578/.cache/m00/elan-home/bin:$PATH"
export ELAN_HOME="/home/da578/.cache/m00/elan-home"
HOVA="$ROOT/compiler/target/release/hova"
CORR_CHECK="$ROOT/formal/.lake/build/bin/corr_check"
CORPUS="$ROOT/tests/m14_m21/helium_corpus/positive"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "== [1/4] Build Lean Compose.Correspondence & corr_check + hygiene scan =="
(cd "$ROOT/formal" && lake build Compose corr_check >/dev/null)
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal/Compose"; then
  echo "FAIL Lean hygiene violation in formal/Compose"
  exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/4] Check axioms for Compose.Corr theorems =="
cat >"$TMP/axioms_m15.lean" <<'EOF'
import Compose.Correspondence
#print axioms Compose.Corr.checkAstToSirEdge_implies_eq
#print axioms Compose.Corr.checkSirToMirEdge_implies_eq
#print axioms Compose.Corr.checkMirToAllocEdge_frame_aligned
#print axioms Compose.Corr.correspondence_valid_witness
#print axioms Compose.Corr.swapped_ir_rejected
#print axioms Compose.Corr.altered_branch_cond_rejected
#print axioms Compose.Corr.altered_typed_operand_rejected
#print axioms Compose.Corr.missing_abi_param_rejected
EOF
(cd "$ROOT/formal" && lake env lean "$TMP/axioms_m15.lean")

echo "== [3/4] Build release hova & verify live exported certificates via Lean corr_check =="
(cd "$ROOT/compiler" && cargo build --release --locked --offline >/dev/null)
for f in \
  "$CORPUS/01_arith_u8_checked.hova" \
  "$CORPUS/03_arith_full_width.hova" \
  "$CORPUS/05_branches_and_flag_clobber.hova" \
  "$CORPUS/06_loop_sum_and_empty.hova"; do
  name="$(basename "$f")"
  cert="$TMP/${name}.cert"
  "$HOVA" export-correspondence "$f" "$cert" >/dev/null
  "$CORR_CHECK" "$cert"
done

echo "== [4/4] Negative controls (swapped IR, altered branch cond, altered typed width, wrong ABI reg) =="
BASE="$TMP/01_arith_u8_checked.hova.cert"
# 1. Swapped IR (add -> mul in MIR line)
sed 's/^MIR|\(.*\):add:\(.*\)$/MIR|\1:mul:\2/' "$BASE" >"$TMP/neg_swap.cert"
if "$CORR_CHECK" "$TMP/neg_swap.cert" >/dev/null 2>&1; then
  echo "FAIL swapped IR accepted"; exit 1
fi
echo "PASS neg_swapped_ir_rejected"

# 2. Altered branch/flag condition (carry -> overflow in MIR line)
sed 's/^\(MIR|.*\):carry;/\1:overflow;/' "$BASE" >"$TMP/neg_cond.cert"
if cmp -s "$BASE" "$TMP/neg_cond.cert"; then
  echo "FAIL neg_cond mutation did not modify cert"; exit 1
fi
if "$CORR_CHECK" "$TMP/neg_cond.cert" >/dev/null 2>&1; then
  echo "FAIL altered condition accepted"; exit 1
fi
echo "PASS neg_altered_cond_rejected"

# 3. Altered typed operand width (8 -> 64 in SIR line)
sed 's/^SIR|\(.*\)|8,8|/SIR|\1|64,8|/' "$BASE" >"$TMP/neg_width.cert"
if "$CORR_CHECK" "$TMP/neg_width.cert" >/dev/null 2>&1; then
  echo "FAIL altered typed width accepted"; exit 1
fi
echo "PASS neg_altered_width_rejected"

# 4. Wrong ABI parameter register (rdi,rsi -> rax,rsi in ALLOC line)
sed 's/|rdi,rsi|/|rax,rsi|/' "$BASE" >"$TMP/neg_abi.cert"
if "$CORR_CHECK" "$TMP/neg_abi.cert" >/dev/null 2>&1; then
  echo "FAIL wrong ABI reg accepted"; exit 1
fi
echo "PASS neg_wrong_abi_reg_rejected"

echo "M15 replay OK (host_correspondence=OK live_certs=4 neg_controls=4)"
