#!/usr/bin/env bash
# M00 replay: proof checks, emitter, byte validation, independent comparisons,
# mutation tests and evidence verification in a clean output directory.
#
# Setup is separate (see README.md and env/manifest.md): Lean, Rust and the
# optional comparative tools must already be installed and pinned.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")" && pwd)
OUT="$ROOT/replay-out"
export ELAN_HOME="${ELAN_HOME:-$HOME/.cache/m00/elan-home}"
export PATH="$ELAN_HOME/bin:$HOME/.cargo/bin:$PATH"

rm -rf "$OUT"
mkdir -p "$OUT"

echo "== [1/6] Lean proof checks"
(cd "$ROOT/formal/lean" && lake build && lake build m00_check)

echo "== [2/6] Host emitter, exhaustive comparison and negative controls"
(cd "$ROOT/host" && cargo test --locked --quiet && cargo run --locked --release --quiet -- "$OUT/artifact.cases" | tee "$OUT/host-report.txt")

echo "== [3/6] Checked validation of the actual artifact (complete batch)"
"$ROOT/formal/lean/.lake/build/bin/m00_check" --batch < "$OUT/artifact.cases" | tee "$OUT/lean-checker.txt"
if ! grep -Fxq "accepted=131072 rejected=0 coverage=complete" "$OUT/lean-checker.txt"; then
  echo "FAIL checker output did not confirm complete 131,072-case batch"
  exit 1
fi

echo "== [4/6] Deterministic artifact identity"
digest=$(sha256sum "$OUT/artifact.cases" | cut -d' ' -f1)
expected=$(cat "$ROOT/evidence/artifact.sha256")
if [ "$digest" != "$expected" ]; then
  echo "FAIL artifact digest mismatch: $digest != $expected"
  exit 1
fi
echo "artifact_sha256=$digest"

echo "== [5/6] Comparative witnesses (optional tools)"
if command -v coqc >/dev/null; then
  (cd "$ROOT/formal/rocq" && coqc Witness.v && echo "rocq witness checked")
else
  echo "coqc not installed: comparative Rocq witness UNPROVEN"
fi
VERUS_HOME="${VERUS_HOME:-$HOME/.cache/m00/verus/verus-x86-linux}"
if [ -x "$VERUS_HOME/verus" ]; then
  (cd "$ROOT/formal/verus" && RUSTUP_TOOLCHAIN=1.100.1 "$VERUS_HOME/verus" witness.rs)
else
  echo "verus not installed: comparative Verus witness UNPROVEN"
fi
ACL2_HOME="${ACL2_HOME:-$HOME/.cache/m00/acl2}"
if [ -x "$ACL2_HOME/saved_acl2" ]; then
  (cd "$ACL2_HOME" && ./saved_acl2 < "$ROOT/formal/acl2/Witness.lisp" > "$OUT/acl2-witness.log" 2>&1)
  if grep -q "M00-ACL2-WITNESS-OK" "$OUT/acl2-witness.log" && ! grep -q "ACL2 Error" "$OUT/acl2-witness.log"; then
    echo "acl2 witness checked"
  else
    echo "FAIL acl2 witness"
    exit 1
  fi
else
  echo "acl2 not installed: comparative ACL2 witness UNPROVEN"
fi

echo "== [6/6] Evidence verification"
required_entries=(
  "logs/acl2-witness.log"
  "logs/cargo-test.log"
  "logs/cargo-tree.log"
  "logs/host-exhaustive.log"
  "logs/lean-axioms.log"
  "logs/lean-build.log"
  "logs/lean-checker.log"
  "logs/nasm-compare.log"
  "logs/objdump.log"
  "logs/rocq-witness.log"
  "logs/verus-witness.log"
  "logs/x86isa-attempt.log"
  "logs/x86isa-certified-tail.log"
  "logs/x86isa-witness.log"
  "ledger.md"
  "artifact.sha256"
  "../report/AUDIT_M00.md"
  "../report/DECISION_M00.md"
)
for entry in "${required_entries[@]}"; do
  if ! awk -v target="$entry" '$1 ~ /^[0-9a-f]{64}$/ && substr($0, 67) == target { found=1 } END { exit !found }' "$ROOT/evidence/digests.sha256"; then
    echo "FAIL missing required entry in digests.sha256: $entry"
    exit 1
  fi
done
(cd "$ROOT/evidence" && sha256sum -c digests.sha256)

echo "M00 replay OK"
