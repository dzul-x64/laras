#!/usr/bin/env bash
# M03 / PO-03 clean replay:
# 1. Builds Lean formal/ (Source + Semantic + Sir + sir_check) and runs hygiene scan
# 2. Builds Rust workspace, runs unit tests (incl. 65,536-pair u8 SIR vs Source & negative CFG tests), asserts zero external deps
# 3. Validates lowered SIR on all 8 positive M02 fixtures (Lean + Rust + determinism across 2 runs)
# 4. Runs 4-way differential evaluation across all 47 positive cases:
#    Lean Source == Rust Source == Lean SIR == Rust SIR == expected
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
FIX="$ROOT/tests/m02/helium_fixtures"
OUT="$ROOT/tests/m03/replay-out"
export ELAN_HOME="${ELAN_HOME:-$HOME/.cache/m00/elan-home}"
export PATH="$ELAN_HOME/bin:$HOME/.cargo/bin:$PATH"

rm -rf "$OUT"
mkdir -p "$OUT/run1" "$OUT/run2"

echo "== [1/4] Lean PO-03 proofs, sir_check build and hygiene scan"
(cd "$ROOT/formal" && lake build && lake build sir_check)
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal/Sir/" "$ROOT/formal/Sir.lean" "$ROOT/formal/SirCheck.lean"; then
  echo "FAIL forbidden placeholder or axiom found in formal/Sir/"
  exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/4] Rust SIR tests (incl. 65,536-pair u8 + negative CFG), release build and dependency check"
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

LEAN_SRC="$ROOT/formal/.lake/build/bin/sem_check"
LEAN_SIR="$ROOT/formal/.lake/build/bin/sir_check"
RUST_BIN="$ROOT/compiler/target/release/laras"

echo "== [3/4] Validate lowered SIR on 8 positive fixtures (Lean + Rust + determinism)"
val_count=0
for f in "$FIX"/positive/*.laras; do
  base=$(basename "$f")
  lean_val=$("$LEAN_SIR" validate "$f")
  if [ "$lean_val" != "OK" ]; then
    echo "FAIL Lean SIR validate rejected $base: $lean_val"
    exit 1
  fi
  "$RUST_BIN" emit-sir "$f" > "$OUT/run1/$base.sir"
  "$RUST_BIN" emit-sir "$f" > "$OUT/run2/$base.sir"
  if ! cmp -s "$OUT/run1/$base.sir" "$OUT/run2/$base.sir"; then
    echo "FAIL non-deterministic SIR output on $base"
    exit 1
  fi
  echo "PASS validate $base"
  val_count=$((val_count + 1))
done
if [ "$val_count" -ne 8 ]; then
  echo "FAIL expected 8 positive fixtures validated, got $val_count"
  exit 1
fi

echo "== [4/4] 4-way differential evaluation on 47 positive cases"
pos_count=0
while IFS= read -r line; do
  if [[ "$line" =~ ^\|[[:space:]]*(positive/[^[:space:]|]+\.laras)[[:space:]]*\|[[:space:]]*([a-zA-Z0-9_]+)[[:space:]]*\|[[:space:]]*([^|]+?)[[:space:]]*\|[[:space:]]*((VAL|TRAP)[^|]*?)[[:space:]]*\| ]]; then
    rel="${BASH_REMATCH[1]}"
    fn="${BASH_REMATCH[2]}"
    args=$(echo "${BASH_REMATCH[3]}" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//')
    expected=$(echo "${BASH_REMATCH[4]}" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//')
    f="$FIX/$rel"
    ls_out=$("$LEAN_SRC" eval "$f" "$fn" "$args")
    rs_out=$("$RUST_BIN" eval "$f" "$fn" "$args")
    li_out=$("$LEAN_SIR" eval "$f" "$fn" "$args")
    ri_out=$("$RUST_BIN" eval-sir "$f" "$fn" "$args")
    if [ "$ls_out" != "$expected" ] || [ "$rs_out" != "$expected" ] || [ "$li_out" != "$expected" ] || [ "$ri_out" != "$expected" ]; then
      echo "FAIL 4-way mismatch: $rel $fn($args)"
      echo "  expected: $expected"
      echo "  lean_src: $ls_out"
      echo "  rust_src: $rs_out"
      echo "  lean_sir: $li_out"
      echo "  rust_sir: $ri_out"
      exit 1
    fi
    pos_count=$((pos_count + 1))
  fi
done < "$FIX/manifest.md"
if [ "$pos_count" -ne 47 ]; then
  echo "FAIL expected 47 positive eval cases, got $pos_count"
  exit 1
fi

echo "M03 replay OK (validated=$val_count four_way_eval=$pos_count)"
