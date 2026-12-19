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
(cd "$ROOT/host" && cargo run --release --quiet -- "$OUT/artifact.cases" | tee "$OUT/host-report.txt")

echo "== [3/6] Checked validation of the actual artifact"
"$ROOT/formal/lean/.lake/build/bin/m00_check" < "$OUT/artifact.cases" | tee "$OUT/lean-checker.txt"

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
(cd "$ROOT/evidence" && sha256sum -c digests.sha256)

echo "M00 replay OK"
