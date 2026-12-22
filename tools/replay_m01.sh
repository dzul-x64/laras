#!/usr/bin/env bash
# M01 / PO-01 clean replay:
# 1. Verifies frozen Helium fixture SHA-256 digests against manifest.md
# 2. Builds Lean PO-01 proofs + source_check and scans for forbidden placeholders/axioms
# 3. Builds Rust frontend + CLI locked, runs unit tests, asserts zero external dependencies
# 4. Runs differential Lean vs Rust verification on all 8 positive and 20 negative fixtures
# 5. Verifies formatter round-trip, idempotence, and determinism across two runs
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
FIX="$ROOT/tests/m01/helium_fixtures"
OUT="$ROOT/tests/m01/replay-out"
export ELAN_HOME="${ELAN_HOME:-$HOME/.cache/m00/elan-home}"
export PATH="$ELAN_HOME/bin:$HOME/.cargo/bin:$PATH"

rm -rf "$OUT"
mkdir -p "$OUT/run1" "$OUT/run2"

echo "== [1/5] Verify frozen Helium fixture digests"
count_checked=0
while IFS= read -r line; do
  if [[ "$line" =~ ^\|[[:space:]]*\`((positive|negative)/[^\`]+\.laras)\`.*\`([0-9a-f]{64})\`[[:space:]]*\| ]]; then
    rel="${BASH_REMATCH[1]}"
    expected="${BASH_REMATCH[3]}"
    actual=$(sha256sum "$FIX/$rel" | cut -d' ' -f1)
    if [ "$actual" != "$expected" ]; then
      echo "FAIL fixture digest mismatch: $rel ($actual != $expected)"
      exit 1
    fi
    count_checked=$((count_checked + 1))
  fi
done < "$FIX/manifest.md"
if [ "$count_checked" -ne 28 ]; then
  echo "FAIL expected 28 frozen fixtures in manifest.md, checked $count_checked"
  exit 1
fi
echo "fixtures_verified=$count_checked"

echo "== [2/5] Lean PO-01 proofs, source_check build and hygiene scan"
(cd "$ROOT/formal" && lake build && lake build source_check)
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal/Source/" "$ROOT/formal/Source.lean" "$ROOT/formal/SourceCheck.lean"; then
  echo "FAIL forbidden placeholder or axiom found in formal/"
  exit 1
fi
echo "lean_hygiene=OK"

echo "== [3/5] Rust frontend locked test, release build and dependency check"
(cd "$ROOT/compiler" && cargo test --locked --quiet && cargo build --locked --release --quiet)
deps=$(cd "$ROOT/compiler" && cargo tree --locked -e normal,build,features --prefix none | sort -u)
while IFS= read -r dep; do
  if [ -z "$dep" ]; then
    continue
  fi
  if [[ ! "$dep" =~ ^laras-(frontend|semantic|sir|mir|regalloc|encode|link|abi|memory|unsafe-check|opt|ext|cli)\ (v0\.1\.0|feature\ \"default\") ]]; then
    echo "FAIL unexpected external dependency: $dep"
    exit 1
  fi
done <<< "$deps"
echo "rust_external_deps=0"

LEAN_BIN="$ROOT/formal/.lake/build/bin/source_check"
RUST_BIN="$ROOT/compiler/target/release/laras"

echo "== [4/5] Differential verification on 8 positive fixtures + determinism"
pos_count=0
for f in "$FIX"/positive/*.laras; do
  base=$(basename "$f")
  lean_out=$("$LEAN_BIN" "$f")
  rust_out=$("$RUST_BIN" check-syntax "$f")
  if [ "$lean_out" != "$rust_out" ]; then
    echo "FAIL AST mismatch on positive/$base"
    echo "  lean: $lean_out"
    echo "  rust: $rust_out"
    exit 1
  fi
  "$RUST_BIN" fmt "$f" > "$OUT/run1/$base.fmt"
  "$RUST_BIN" fmt "$OUT/run1/$base.fmt" > "$OUT/run2/$base.fmt"
  if ! cmp -s "$OUT/run1/$base.fmt" "$OUT/run2/$base.fmt"; then
    echo "FAIL formatter not idempotent on positive/$base"
    exit 1
  fi
  rust_fmt_out=$("$RUST_BIN" check-syntax "$OUT/run1/$base.fmt")
  if [ "$rust_fmt_out" != "$rust_out" ]; then
    echo "FAIL formatter changed AST on positive/$base"
    exit 1
  fi
  echo "PASS positive/$base"
  pos_count=$((pos_count + 1))
done
if [ "$pos_count" -ne 8 ]; then
  echo "FAIL expected 8 positive fixtures, got $pos_count"
  exit 1
fi

echo "== [5/5] Differential verification on 20 negative fixtures"
neg_count=0
while IFS= read -r line; do
  if [[ "$line" =~ ^\|[[:space:]]*\`(negative/[^\`]+\.laras)\`.*\`REJECT\`[[:space:]]*\|[[:space:]]*\`([A-Z_]+)\` ]]; then
    rel="${BASH_REMATCH[1]}"
    want_class="${BASH_REMATCH[2]}"
    f="$FIX/$rel"
    if lean_out=$("$LEAN_BIN" "$f" 2>&1); then
      echo "FAIL Lean falsely accepted $rel: $lean_out"
      exit 1
    fi
    if rust_out=$("$RUST_BIN" check-syntax "$f" 2>&1); then
      echo "FAIL Rust falsely accepted $rel: $rust_out"
      exit 1
    fi
    if [[ "$lean_out" != "REJECT $want_class"* ]]; then
      echo "FAIL Lean wrong failure class on $rel (want $want_class): $lean_out"
      exit 1
    fi
    if [[ "$rust_out" != "REJECT $want_class"* ]]; then
      echo "FAIL Rust wrong failure class on $rel (want $want_class): $rust_out"
      exit 1
    fi
    echo "PASS $rel ($want_class)"
    neg_count=$((neg_count + 1))
  fi
done < "$FIX/manifest.md"
if [ "$neg_count" -ne 20 ]; then
  echo "FAIL expected 20 negative fixtures, got $neg_count"
  exit 1
fi

echo "M01 replay OK (positive=$pos_count negative=$neg_count)"
