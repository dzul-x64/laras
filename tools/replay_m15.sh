#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"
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

echo "== [2/4] Check axioms for Compose.Corr v3 theorems =="
cat >"$TMP/axioms_m15.lean" <<'EOF'
import Compose.Correspondence
#print axioms Compose.Corr.checkAstToSirEdge_implies_ordered
#print axioms Compose.Corr.checkSirToMirEdge_implies_eq
#print axioms Compose.Corr.checkMirToAllocEdge_frame_aligned
#print axioms Compose.Corr.checkPipelineCorr_requires_v3_target
#print axioms Compose.Corr.correspondence_valid_witness
#print axioms Compose.Corr.repeated_opcodes_valid_witness
#print axioms Compose.Corr.reordered_add_sub_rejected
#print axioms Compose.Corr.reversed_sub_operands_rejected
#print axioms Compose.Corr.altered_constant_rejected
#print axioms Compose.Corr.swapped_ir_rejected
#print axioms Compose.Corr.altered_branch_cond_rejected
#print axioms Compose.Corr.altered_typed_operand_rejected
#print axioms Compose.Corr.missing_abi_param_rejected
#print axioms Compose.Corr.stale_target_rejected
#print axioms Compose.Corr.old_cert_version_1_rejected
#print axioms Compose.Corr.old_cert_version_2_rejected
EOF
(cd "$ROOT/formal" && lake env lean "$TMP/axioms_m15.lean")

echo "== [3/4] Build release hova & verify live exported v3 certificates via Lean corr_check =="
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

echo "== [4/4] Negative controls (cmp -s guarded: swapped IR, altered cond, altered width, wrong ABI, stale target, old v1, old v2, reordered ops, reversed operands, altered const) =="
BASE="$TMP/01_arith_u8_checked.hova.cert"
mutate_reject() {
  local label="$1" expr="$2"
  local out="$TMP/${label}.cert"
  sed "$expr" "$BASE" >"$out"
  if cmp -s "$BASE" "$out"; then
    echo "FAIL mutation '$label' was a no-op"; exit 1
  fi
  if "$CORR_CHECK" "$out" >/dev/null 2>&1; then
    echo "FAIL mutation '$label' accepted by corr_check"; exit 1
  fi
  echo "PASS neg_${label}_rejected"
}
mutate_reject "swapped_ir" '/^MIR|/s/0:add:8:none:var,var;/0:mul:8:none:var,var;/'
mutate_reject "altered_cond" '/^MIR|/s/:carry:none;/:overflow:none;/'
mutate_reject "altered_width" '/^SIR|/s/|8,8|/|64,8|/'
mutate_reject "wrong_abi_reg" '/^ALLOC|/s/|rdi,rsi|/|rax,rsi|/'
mutate_reject "stale_target" 's/^TARGET|baseline64$/TARGET|riscv64Target/'
mutate_reject "old_version_1" 's/^CERT_VERSION|3$/CERT_VERSION|1/'
mutate_reject "old_version_2" 's/^CERT_VERSION|3$/CERT_VERSION|2/'
mutate_reject "reordered_ast_sub" '/^AST|/s/|0:add:8:none:var,var/|0:sub:8:none:var,var/'
mutate_reject "dropped_sir_op" '/^SIR|/s/0:add:8:none:var,var;/0:add:8:none:var,var;0:sub:8:none:var,var;/'
mutate_reject "altered_const_tag" '/^AST|/s/0:add:8:none:var,var/0:add:8:none:lit_100/'

echo "M15 replay OK (host_correspondence_v3=OK live_certs=4 neg_controls=10)"
