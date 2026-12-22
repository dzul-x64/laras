#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"

RUN_DIR="${LARAS_RUN_DIR:-$(mktemp -d)}"
mkdir -p "$RUN_DIR"
LOG="$RUN_DIR/replay_a1_a7.log"

{
  echo "=== LARAS A1-A7 CORRECTIVE REPLAY (REAUDIT 70de17e) ==="
  echo "ROOT=$ROOT"
  echo "RUN_DIR=$RUN_DIR"
  echo "RUN_ID=${LARAS_RUN_ID:-local-$(date -u +%Y%m%dT%H%M%SZ)}"
  echo "DATE=$(date -u +%Y-%m-%dT%H:%M:%SZ)"

  echo "--- [A4] Strict corpus & holdout inventory gate + 11 self-tests + 13 evaluator challenges ---"
  python3 "$ROOT/tools/verify_corpus_inventory.py" --root "$ROOT"
  bash "$ROOT/tools/test_a4_corpus_gate.sh"
  bash "$ROOT/tools/test_a4_evaluator_challenges.sh"

  echo "--- [A3] Width & signedness native matrix (104 runs) + requal extra (7 runs) + Lean Mir.WidthSigned ---"
  (cd "$ROOT/formal" && lake build Mir >/dev/null)
  (cd "$ROOT/compiler" && cargo build --release --locked --offline >/dev/null)
  python3 "$ROOT/tools/test_a3_width_signedness.py"
  python3 "$ROOT/tools/test_a3_requalification.py"

  echo "--- [A2] Independent stage correspondence (CERT_VERSION 3) ---"
  bash "$ROOT/tools/replay_m15.sh"

  echo "--- [A5] Pinned proof root & MIR-level opt_check ---"
  bash "$ROOT/tools/replay_m19.sh"

  echo "--- [A6] Whole executable mapping (page congruence + synthetic controls + Lean Link.Proofs) ---"
  bash "$ROOT/tools/replay_m17.sh"

  echo "--- [A1] Non-circular loaded-bytes preservation (bound cert, subset only) ---"
  bash "$ROOT/tools/replay_m18.sh"

  echo "--- [AGGREGATE] Full M00-M21 replay (22 scripts) ---"
  bash "$ROOT/tools/replay_all.sh"

  echo "=== A1-A7 CORRECTIVE REPLAY OK ==="
} 2>&1 | tee "$LOG"

# Atomically publish log only on full success (no partial green artifact)
if [[ -n "${LARAS_EVIDENCE_OUT:-}" ]]; then
  mkdir -p "$(dirname "$LARAS_EVIDENCE_OUT")"
  cp "$LOG" "${LARAS_EVIDENCE_OUT}.tmp"
  mv "${LARAS_EVIDENCE_OUT}.tmp" "$LARAS_EVIDENCE_OUT"
fi
