#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

PASS=0
fail() {
  echo "FAIL [evaluator_challenge] $1" >&2
  exit 1
}
pass() {
  echo "PASS [evaluator_challenge] $1"
  PASS=$((PASS + 1))
}

# Strict evaluator checker used by qualification: ONLY accepts exact A4 HASH_MISMATCH
# with matching rc=16, RUN_ID, REL_PATH, EXPECTED_SHA256, OBSERVED_SHA256, and no downstream.
eval_reject_verdict() {
  local rc="$1"
  local out="$2"
  local want_run="$3"
  local want_path="$4"
  local want_exp="$5"
  local want_obs="$6"
  local marker="$7"
  if [[ "$rc" -ne 16 ]]; then return 1; fi
  if [[ -e "$marker" ]]; then return 1; fi
  [[ "$out" == *"CORPUS_VERIFY_STATUS=FAIL CODE=16 REASON=HASH_MISMATCH RUN_ID=$want_run"* ]] || return 1
  [[ "$out" == *"REL_PATH=$want_path"* ]] || return 1
  [[ "$out" == *"EXPECTED_SHA256=$want_exp"* ]] || return 1
  [[ "$out" == *"OBSERVED_SHA256=$want_obs"* ]] || return 1
  [[ "$out" == *"A4_PREGATE_CHILD_RC=16"* ]] || return 1
  return 0
}

make_tree() {
  local d="$1"
  rm -rf "$d"
  mkdir -p "$d/tests" "$d/tools" "$d/experiments/m00"
  cp -a "$ROOT/tests/a4" "$ROOT/tests/m14_m21" "$ROOT/tests/m21" "$d/tests/"
  cp -a "$ROOT/tools/env.sh" "$ROOT/tools/verify_corpus_inventory.py" "$ROOT/tools/replay_all.sh" "$d/tools/"
  for s in replay_m01.sh replay_m02.sh replay_m03.sh replay_m04.sh replay_m05.sh \
           replay_m06.sh replay_m07.sh replay_m08.sh replay_m09.sh replay_m10.sh \
           replay_m11.sh replay_m12.sh replay_m13.sh replay_m14.sh replay_m15.sh \
           replay_m16.sh replay_m17.sh replay_m18.sh replay_m19.sh replay_m20.sh \
           replay_m21.sh; do
    printf '#!/usr/bin/env bash\necho RAN >> "${LARAS_DOWNSTREAM_MARKER:?}"\nexit 0\n' >"$d/tools/$s"
    chmod +x "$d/tools/$s"
  done
  printf '#!/usr/bin/env bash\necho RAN >> "${LARAS_DOWNSTREAM_MARKER:?}"\nexit 0\n' >"$d/experiments/m00/replay.sh"
  chmod +x "$d/experiments/m00/replay.sh"
}

FIX_REL="tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.laras"
EXP_SHA="$(sha256sum "$ROOT/$FIX_REL" | awk '{print $1}')"
M="$TMP/marker"

# 1. Missing cargo cannot satisfy a corpus rejection
make_tree "$TMP/t1"
echo " " >>"$TMP/t1/$FIX_REL"
OBS_SHA="$(sha256sum "$TMP/t1/$FIX_REL" | awk '{print $1}')"
rm -f "$M"
set +e; out="$(PATH="/usr/bin:/bin" LARAS_RUN_ID="c1" LARAS_DOWNSTREAM_MARKER="$M" bash "$TMP/t1/tools/replay_all.sh" 2>&1)"; rc=$?; set -e
if eval_reject_verdict "$rc" "$out" "c1" "$FIX_REL" "$EXP_SHA" "$OBS_SHA" "$M"; then fail "1_missing_cargo accepted"; fi
[[ "$rc" -eq 127 ]] || fail "1_missing_cargo unexpected rc=$rc"
pass "1_missing_cargo_blocked (rc=$rc)"

# 2. Missing verifier cannot satisfy a corpus rejection
make_tree "$TMP/t2"
rm "$TMP/t2/tools/verify_corpus_inventory.py"
rm -f "$M"
set +e; out="$(LARAS_RUN_ID="c2" LARAS_DOWNSTREAM_MARKER="$M" bash "$TMP/t2/tools/replay_all.sh" 2>&1)"; rc=$?; set -e
if eval_reject_verdict "$rc" "$out" "c2" "$FIX_REL" "$EXP_SHA" "$OBS_SHA" "$M"; then fail "2_missing_verifier accepted"; fi
pass "2_missing_verifier_blocked (rc=$rc)"

# 3. Missing subordinate script must fail aggregate (cannot pass)
make_tree "$TMP/t3"
rm "$TMP/t3/tools/replay_m15.sh"
rm -f "$M"
set +e; out="$(LARAS_RUN_ID="c3" LARAS_DOWNSTREAM_MARKER="$M" bash "$TMP/t3/tools/replay_all.sh" 2>&1)"; rc=$?; set -e
[[ "$rc" -ne 0 ]] || fail "3_missing_subordinate passed!"
pass "3_missing_subordinate_blocked (rc=$rc)"

# 4. Unrelated rc=16 without causal fields
rm -f "$M"
if eval_reject_verdict 16 "something else failed" "c4" "$FIX_REL" "$EXP_SHA" "$OBS_SHA" "$M"; then fail "4_unrelated_rc16 accepted"; fi
pass "4_unrelated_rc16_rejected"

# 5. Unrelated stderr containing HASH_MISMATCH with wrong rc
rm -f "$M"
if eval_reject_verdict 1 "HASH_MISMATCH" "c5" "$FIX_REL" "$EXP_SHA" "$OBS_SHA" "$M"; then fail "5_unrelated_hash_mismatch accepted"; fi
pass "5_unrelated_stderr_hash_mismatch_rejected"

# 6. Correct code=16 but wrong path
make_tree "$TMP/t6"
echo " " >>"$TMP/t6/$FIX_REL"
rm -f "$M"
set +e; out="$(LARAS_RUN_ID="c6" LARAS_DOWNSTREAM_MARKER="$M" bash "$TMP/t6/tools/replay_all.sh" 2>&1)"; rc=$?; set -e
if eval_reject_verdict "$rc" "$out" "c6" "tests/m14_m21/helium_corpus/positive/02_wrong.laras" "$EXP_SHA" "$OBS_SHA" "$M"; then fail "6_wrong_path accepted"; fi
pass "6_wrong_path_rejected"

# 7. Earlier failure (corrupt env) cannot satisfy corpus rejection
rm -f "$M"
if eval_reject_verdict 2 "ENV_BROKEN" "c7" "$FIX_REL" "$EXP_SHA" "$OBS_SHA" "$M"; then fail "7_earlier_failure accepted"; fi
pass "7_earlier_failure_rejected"

# 8. Timeout (rc=124) cannot satisfy corpus rejection
rm -f "$M"
if eval_reject_verdict 124 "timeout" "c8" "$FIX_REL" "$EXP_SHA" "$OBS_SHA" "$M"; then fail "8_timeout accepted"; fi
pass "8_timeout_rejected"

# 9. Signal (rc=137) cannot satisfy corpus rejection
rm -f "$M"
if eval_reject_verdict 137 "Killed" "c9" "$FIX_REL" "$EXP_SHA" "$OBS_SHA" "$M"; then fail "9_signal accepted"; fi
pass "9_signal_rejected"

# 10. Stale success (wrong RUN_ID) rejected
make_tree "$TMP/t10"
echo " " >>"$TMP/t10/$FIX_REL"
rm -f "$M"
set +e; out="$(LARAS_RUN_ID="stale-run" LARAS_DOWNSTREAM_MARKER="$M" bash "$TMP/t10/tools/replay_all.sh" 2>&1)"; rc=$?; set -e
if eval_reject_verdict "$rc" "$out" "fresh-run" "$FIX_REL" "$EXP_SHA" "$OBS_SHA" "$M"; then fail "10_stale_run_id accepted"; fi
pass "10_stale_success_rejected"

# 11. Output truncation (missing OBSERVED_SHA256) rejected
rm -f "$M"
trunc_out="CORPUS_VERIFY_STATUS=FAIL CODE=16 REASON=HASH_MISMATCH RUN_ID=c11 REL_PATH=$FIX_REL"
if eval_reject_verdict 16 "$trunc_out" "c11" "$FIX_REL" "$EXP_SHA" "$OBS_SHA" "$M"; then fail "11_truncated accepted"; fi
pass "11_output_truncation_rejected"

# 12. Suppressed child failure (downstream ran despite failure) rejected
touch "$M"
if eval_reject_verdict 16 "CORPUS_VERIFY_STATUS=FAIL CODE=16 REASON=HASH_MISMATCH RUN_ID=c12 REL_PATH=$FIX_REL EXPECTED_SHA256=$EXP_SHA OBSERVED_SHA256=$OBS_SHA A4_PREGATE_CHILD_RC=16" "c12" "$FIX_REL" "$EXP_SHA" "$OBS_SHA" "$M"; then fail "12_suppressed_failure accepted"; fi
rm -f "$M"
pass "12_suppressed_child_failure_rejected"

# 13. Bypassed inventory call fails qualification even if a later script fails
make_tree "$TMP/t13"
echo " " >>"$TMP/t13/$FIX_REL"
sed -i 's|python3 "$ROOT/tools/verify_corpus_inventory.py" --root "$ROOT"|true|' "$TMP/t13/tools/replay_all.sh"
printf '#!/usr/bin/env bash\nexit 1\n' >"$TMP/t13/tools/replay_m01.sh"
chmod +x "$TMP/t13/tools/replay_m01.sh"
rm -f "$M"
set +e; out="$(LARAS_RUN_ID="c13" LARAS_DOWNSTREAM_MARKER="$M" bash "$TMP/t13/tools/replay_all.sh" 2>&1)"; rc=$?; set -e
if eval_reject_verdict "$rc" "$out" "c13" "$FIX_REL" "$EXP_SHA" "$OBS_SHA" "$M"; then fail "13_bypassed_call accepted"; fi
pass "13_bypassed_inventory_call_detected (rc=$rc)"

echo "A4_EVALUATOR_CHALLENGES_OK ($PASS/13 PASS)"
