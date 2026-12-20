#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/home/da578/.cache/m00/elan-home/bin:$PATH"
export ELAN_HOME="/home/da578/.cache/m00/elan-home"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "== [1/3] Build Lean Compose.Connected + hygiene scan =="
(cd "$ROOT/formal" && lake build Compose >/dev/null)
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal/Compose"; then
  echo "FAIL Lean hygiene violation in formal/Compose"
  exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/3] Kernel axiom check on M18 connected preservation & controls =="
cat >"$TMP/axioms_m18.lean" <<'EOF'
import Compose.Connected
#print axioms Compose.Connected.connected_end_to_end_preservation
#print axioms Compose.Connected.ud2_ne_int3_trap_site
#print axioms Compose.Connected.connected_normal_witness
#print axioms Compose.Connected.connected_trap_witness
#print axioms Compose.Connected.cross_paired_source_elf_rejected
#print axioms Compose.Connected.wrong_target_rejected
#print axioms Compose.Connected.swapped_middle_stage_rejected
#print axioms Compose.Connected.int3_cannot_impersonate_ud2_trap
EOF
(cd "$ROOT/formal" && lake env lean "$TMP/axioms_m18.lean")

echo "== [3/3] Replay M08 delimited-slice witness check =="
"$ROOT/tools/replay_m08.sh" >/dev/null
echo "PASS m08_slice_reverified"

echo "M18 replay OK (connected_preservation=OK witnesses=2 neg_controls=4)"
