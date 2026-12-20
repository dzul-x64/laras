#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"

EVID_STAGE="$(mktemp -d)"
trap 'rm -rf "$EVID_STAGE"' EXIT
LOG="$EVID_STAGE/replay_a1_a7.log"

{
  echo "=== HOVA A1-A7 CORRECTIVE REPLAY ==="
  echo "ROOT=$ROOT"
  echo "DATE=$(date -u +%Y-%m-%dT%H:%M:%SZ)"

  echo "--- [A4] Strict corpus & holdout inventory gate ---"
  python3 "$ROOT/tools/verify_corpus_inventory.py" --root "$ROOT"
  bash "$ROOT/tools/test_a4_corpus_gate.sh"

  echo "--- [A3] Width & signedness native matrix (104 runs) + Lean Mir.WidthSigned ---"
  (cd "$ROOT/formal" && lake build Mir >/dev/null)
  (cd "$ROOT/compiler" && cargo build --release --locked --offline >/dev/null)
  python3 "$ROOT/tools/test_a3_width_signedness.py"

  echo "--- [A2] Independent stage correspondence (CERT_VERSION 2) ---"
  bash "$ROOT/tools/replay_m15.sh"

  echo "--- [A5] Proof identity & MIR-level opt_check ---"
  bash "$ROOT/tools/replay_m19.sh"

  echo "--- [A6] Whole executable mapping (12 synthetic controls + Lean Link.Proofs) ---"
  bash "$ROOT/tools/replay_m17.sh"

  echo "--- [A1] Non-circular semantic preservation ---"
  bash "$ROOT/tools/replay_m18.sh"

  echo "--- [AGGREGATE] Full M00-M21 replay (22 scripts) ---"
  bash "$ROOT/tools/replay_all.sh"

  echo "=== A1-A7 CORRECTIVE REPLAY OK ==="
} 2>&1 | tee "$LOG"

# Atomically publish log only on full success (no partial green artifact)
if [[ -n "${HOVA_EVIDENCE_OUT:-}" ]]; then
  mkdir -p "$(dirname "$HOVA_EVIDENCE_OUT")"
  cp "$LOG" "${HOVA_EVIDENCE_OUT}.tmp"
  mv "${HOVA_EVIDENCE_OUT}.tmp" "$HOVA_EVIDENCE_OUT"
fi
