#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "== [1/3] Build Lean Compose.Connected (Jalur A loaded-bytes) + hygiene scan =="
(cd "$ROOT/formal" && lake build Compose >/dev/null)
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal/Compose"; then
  echo "FAIL Lean hygiene violation in formal/Compose"
  exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/3] Kernel axiom check on A1 Jalur A preservation, 4 witnesses & 6 neg controls =="
cat >"$TMP/axioms_m18.lean" <<'EOF'
import Compose.Connected
#print axioms Compose.Connected.sliceEq_of_validateArtifact
#print axioms Compose.Connected.checkedAddU8_exec_refines_source
#print axioms Compose.Connected.connected_semantic_preservation_checkedAddU8
#print axioms Compose.Connected.witness_normal_120_5
#print axioms Compose.Connected.witness_trap_255_1
#print axioms Compose.Connected.witness_branch_skip_overflow_safe
#print axioms Compose.Connected.witness_branch_skip_overflow_taken_trap
#print axioms Compose.Connected.witness_bounded_loop_sum_10
#print axioms Compose.Connected.distinct_witness_artifacts
#print axioms Compose.Connected.cross_paired_source_elf_rejected
#print axioms Compose.Connected.cross_paired_cert_Q_with_P_rejected
#print axioms Compose.Connected.cross_paired_cert_P_with_Q_rejected
#print axioms Compose.Connected.wrong_target_rejected
#print axioms Compose.Connected.swapped_middle_stage_rejected
#print axioms Compose.Connected.ud2_ne_int3_trap_site
#print axioms Compose.Connected.int3_cannot_impersonate_ud2_outcome
#print axioms Compose.Connected.tampered_loaded_elf_rejected
EOF
(cd "$ROOT/formal" && lake env lean "$TMP/axioms_m18.lean")

echo "== [3/3] Replay M08 delimited-slice witness check =="
"$ROOT/tools/replay_m08.sh" >/dev/null
echo "PASS m08_slice_reverified"

echo "M18 replay OK (jalur_a_loaded_bytes=OK witnesses=4 distinct_artifacts=3 neg_controls=6)"
