#!/usr/bin/env bash
# M02 / PO-02 clean replay:
# 1. Verifies frozen Helium M02 fixture SHA-256 digests against manifest.md
# 2. Builds Lean PO-02 proofs + sem_check and runs hygiene scan
# 3. Builds Rust semantic crate + CLI, runs unit tests (incl. 65,536-pair u8), asserts zero external deps
# 4. Runs differential Lean vs Rust evaluation on all 47 positive test cases
# 5. Runs differential Lean vs Rust static checking on all 12 negative fixtures
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
FIX="$ROOT/tests/m02/helium_fixtures"
export ELAN_HOME="${ELAN_HOME:-$HOME/.cache/m00/elan-home}"
export PATH="$ELAN_HOME/bin:$HOME/.cargo/bin:$PATH"

echo "== [1/5] Verify frozen Helium M02 fixture digests"
count_checked=0
while IFS= read -r line; do
  if [[ "$line" =~ ^\|[[:space:]]*((positive|negative)/[^[:space:]|]+\.laras)[[:space:]]*\|.*([0-9a-f]{64})[[:space:]]*\| ]]; then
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
if [ "$count_checked" -ne 20 ]; then
  echo "FAIL expected 20 frozen fixtures in manifest.md, checked $count_checked"
  exit 1
fi
echo "fixtures_verified=$count_checked"

echo "== [2/5] Lean PO-02 proofs, sem_check build and hygiene scan"
(cd "$ROOT/formal" && lake build && lake build sem_check)
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal/Semantic/" "$ROOT/formal/Semantic.lean" "$ROOT/formal/SemCheck.lean"; then
  echo "FAIL forbidden placeholder or axiom found in formal/Semantic/"
  exit 1
fi
echo "lean_hygiene=OK"

echo "== [3/5] Rust semantic tests (incl. 65,536-pair u8), release build and dependency check"
(cd "$ROOT/compiler" && cargo test --quiet && cargo build --release --quiet)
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

LEAN_BIN="$ROOT/formal/.lake/build/bin/sem_check"
RUST_BIN="$ROOT/compiler/target/release/laras"

echo "== [4/5] Differential evaluation on 47 positive cases"
pos_count=0
while IFS= read -r line; do
  if [[ "$line" =~ ^\|[[:space:]]*(positive/[^[:space:]|]+\.laras)[[:space:]]*\|[[:space:]]*([a-zA-Z0-9_]+)[[:space:]]*\|[[:space:]]*([^|]+?)[[:space:]]*\|[[:space:]]*((VAL|TRAP)[^|]*?)[[:space:]]*\| ]]; then
    rel="${BASH_REMATCH[1]}"
    fn="${BASH_REMATCH[2]}"
    args=$(echo "${BASH_REMATCH[3]}" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//')
    expected=$(echo "${BASH_REMATCH[4]}" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//')
    f="$FIX/$rel"
    lean_out=$("$LEAN_BIN" eval "$f" "$fn" "$args")
    rust_out=$("$RUST_BIN" eval "$f" "$fn" "$args")
    if [ "$lean_out" != "$expected" ] || [ "$rust_out" != "$expected" ]; then
      echo "FAIL eval mismatch: $rel $fn($args)"
      echo "  expected: $expected"
      echo "  lean:     $lean_out"
      echo "  rust:     $rust_out"
      exit 1
    fi
    pos_count=$((pos_count + 1))
  fi
done < "$FIX/manifest.md"
if [ "$pos_count" -ne 47 ]; then
  echo "FAIL expected 47 positive eval cases, got $pos_count"
  exit 1
fi
echo "positive_eval_passed=$pos_count"

echo "== [5/5] Differential static checking on 12 negative fixtures"
neg_count=0
while IFS= read -r line; do
  if [[ "$line" =~ ^\|[[:space:]]*(negative/[^[:space:]|]+\.laras)[[:space:]]*\|.*\|[[:space:]]*REJECT[[:space:]]*\|[[:space:]]*(SEM_[A-Z_]+)[[:space:]]*\| ]]; then
    rel="${BASH_REMATCH[1]}"
    want_class="${BASH_REMATCH[2]}"
    f="$FIX/$rel"
    if lean_out=$("$LEAN_BIN" check "$f" 2>&1); then
      echo "FAIL Lean falsely accepted $rel: $lean_out"
      exit 1
    fi
    if rust_out=$("$RUST_BIN" check "$f" 2>&1); then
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
if [ "$neg_count" -ne 12 ]; then
  echo "FAIL expected 12 negative fixtures, got $neg_count"
  exit 1
fi

echo "M02 replay OK (positive_eval=$pos_count negative=$neg_count)"
