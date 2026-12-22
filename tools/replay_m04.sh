#!/usr/bin/env bash
# M04 / PO-05 clean replay:
# 1. Builds Lean formal/ (Source + Semantic + Sir + Mir + mir_check) and runs hygiene scan
# 2. Builds Rust workspace, runs unit tests (incl. 65,536-pair u8 MIR + negative feature/flag/view tests), asserts zero external deps
# 3. Validates lowered MIR on supported vertical-slice fixtures (Lean + Rust + determinism across 2 runs)
# 4. Runs 5-way differential evaluation across all 13 supported integer/branch/loop cases:
#    Expected == Lean Source == Rust Source == Lean MIR == Rust MIR
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
FIX="$ROOT/tests/m02/helium_fixtures"
OUT="$ROOT/tests/m04/replay-out"
export ELAN_HOME="${ELAN_HOME:-$HOME/.cache/m00/elan-home}"
export PATH="$ELAN_HOME/bin:$HOME/.cargo/bin:$PATH"

rm -rf "$OUT"
mkdir -p "$OUT/run1" "$OUT/run2"

echo "== [1/4] Lean PO-05 proofs, mir_check build and hygiene scan"
(cd "$ROOT/formal" && lake build && lake build mir_check)
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal/Mir/" "$ROOT/formal/Mir.lean" "$ROOT/formal/MirCheck.lean"; then
  echo "FAIL forbidden placeholder or axiom found in formal/Mir/"
  exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/4] Rust MIR tests (incl. 65,536-pair u8 + negative feature/flag/view), release build and dependency check"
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
LEAN_MIR="$ROOT/formal/.lake/build/bin/mir_check"
RUST_BIN="$ROOT/compiler/target/release/laras"

echo "== [3/4] Validate lowered MIR on supported vertical-slice fixtures (determinism)"
supported_files=(
  "positive/01_checked_and_wrapping.laras"
  "positive/06_control_flow_and_loops.laras"
  "positive/07_labels_and_valid_jump.laras"
)
for rel in "${supported_files[@]}"; do
  base=$(basename "$rel")
  f="$FIX/$rel"
  lean_val=$("$LEAN_MIR" validate "$f")
  if [ "$lean_val" != "OK" ]; then
    echo "FAIL Lean MIR validate rejected $base: $lean_val"
    exit 1
  fi
  "$RUST_BIN" emit-mir "$f" > "$OUT/run1/$base.mir"
  "$RUST_BIN" emit-mir "$f" > "$OUT/run2/$base.mir"
  if ! cmp -s "$OUT/run1/$base.mir" "$OUT/run2/$base.mir"; then
    echo "FAIL non-deterministic MIR output on $base"
    exit 1
  fi
  echo "PASS validate $base"
done

echo "== [4/4] 5-way differential evaluation on 13 supported cases"
pos_count=0
while IFS= read -r line; do
  if [[ "$line" =~ ^\|[[:space:]]*(positive/(01_checked_and_wrapping|06_control_flow_and_loops|07_labels_and_valid_jump)\.laras)[[:space:]]*\|[[:space:]]*([a-zA-Z0-9_]+)[[:space:]]*\|[[:space:]]*([^|]+?)[[:space:]]*\|[[:space:]]*((VAL|TRAP)[^|]*?)[[:space:]]*\| ]]; then
    rel="${BASH_REMATCH[1]}"
    fn="${BASH_REMATCH[3]}"
    args=$(echo "${BASH_REMATCH[4]}" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//')
    expected=$(echo "${BASH_REMATCH[5]}" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//')
    f="$FIX/$rel"
    ls_out=$("$LEAN_SRC" eval "$f" "$fn" "$args")
    rs_out=$("$RUST_BIN" eval "$f" "$fn" "$args")
    lm_out=$("$LEAN_MIR" eval "$f" "$fn" "$args")
    rm_out=$("$RUST_BIN" eval-mir "$f" "$fn" "$args")
    if [ "$ls_out" != "$expected" ] || [ "$rs_out" != "$expected" ] || [ "$lm_out" != "$expected" ] || [ "$rm_out" != "$expected" ]; then
      echo "FAIL 5-way mismatch: $rel $fn($args)"
      echo "  expected: $expected"
      echo "  lean_src: $ls_out"
      echo "  rust_src: $rs_out"
      echo "  lean_mir: $lm_out"
      echo "  rust_mir: $rm_out"
      exit 1
    fi
    pos_count=$((pos_count + 1))
  fi
done < "$FIX/manifest.md"
if [ "$pos_count" -ne 13 ]; then
  echo "FAIL expected 13 supported eval cases, got $pos_count"
  exit 1
fi

echo "M04 replay OK (validated=3 five_way_eval=$pos_count)"
