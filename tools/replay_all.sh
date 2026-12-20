#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"

SCRIPTS=(
  "experiments/m00/replay.sh"
  "tools/replay_m01.sh"
  "tools/replay_m02.sh"
  "tools/replay_m03.sh"
  "tools/replay_m04.sh"
  "tools/replay_m05.sh"
  "tools/replay_m06.sh"
  "tools/replay_m07.sh"
  "tools/replay_m08.sh"
  "tools/replay_m09.sh"
  "tools/replay_m10.sh"
  "tools/replay_m11.sh"
  "tools/replay_m12.sh"
  "tools/replay_m13.sh"
  "tools/replay_m14.sh"
  "tools/replay_m15.sh"
  "tools/replay_m16.sh"
  "tools/replay_m17.sh"
  "tools/replay_m18.sh"
  "tools/replay_m19.sh"
  "tools/replay_m20.sh"
  "tools/replay_m21.sh"
)

echo "=== PRE-GATE A4 CORPUS & HOLDOUT INVENTORY ==="
set +e
python3 "$ROOT/tools/verify_corpus_inventory.py" --root "$ROOT"
a4_rc=$?
set -e
echo "A4_PREGATE_CHILD_RC=$a4_rc"
if [[ "$a4_rc" -ne 0 ]]; then
  echo "AGGREGATE_ABORTED_AT=A4_PREGATE CHILD_RC=$a4_rc" >&2
  exit "$a4_rc"
fi

FAILED=0
for s in "${SCRIPTS[@]}"; do
  echo "=== REPLAY $s ==="
  set +e
  "$ROOT/$s"
  s_rc=$?
  set -e
  if [[ "$s_rc" -eq 0 ]]; then
    echo "STATUS $s: PASS (rc=0)"
  else
    echo "STATUS $s: FAIL (rc=$s_rc)"
    FAILED=$((FAILED + 1))
  fi
done

if [[ "$FAILED" -ne 0 ]]; then
  echo "AGGREGATE REPLAY FAILED ($FAILED script(s) failed)"
  exit 1
fi
echo "AGGREGATE REPLAY OK (${#SCRIPTS[@]}/${#SCRIPTS[@]} scripts PASS)"
