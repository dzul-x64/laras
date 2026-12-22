#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"
LARAS="$ROOT/compiler/target/release/laras"
CORPUS="$ROOT/tests/m14_m21/helium_corpus/positive"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "== [1/4] Build release laras & verify zero external deps =="
(cd "$ROOT/compiler" && cargo build --release --locked --offline >/dev/null)
EXT_DEPS="$(cd "$ROOT/compiler" && cargo tree --prefix none --edges normal | grep -vE '^$|^laras-(frontend|semantic|sir|mir|regalloc|encode|link|abi|memory|unsafe-check|opt|ext|cli)\b' || true)"
if [[ -n "$EXT_DEPS" ]]; then
  echo "FAIL external deps: $EXT_DEPS"
  exit 1
fi
echo "rust_external_deps=0"

run_case() {
  local label="$1" src="$2" fn="$3" args="$4" expect_rc="$5" expect_out="$6"
  local bin="$TMP/bin_${label}"
  if [[ -n "$args" ]]; then
    "$LARAS" build "$src" -o "$bin" --fn "$fn" --args "$args" >/dev/null
  else
    "$LARAS" build "$src" -o "$bin" --fn "$fn" >/dev/null
  fi
  set +e
  local out
  out="$(timeout 2s "$bin" 2>/dev/null)"
  local rc=$?
  set -e
  if [[ "$rc" -ne "$expect_rc" ]]; then
    echo "FAIL $label: expected rc=$expect_rc got rc=$rc (out='$out')"
    exit 1
  fi
  if [[ -n "$expect_out" && "$out" != "$expect_out" ]]; then
    echo "FAIL $label: expected out='$expect_out' got out='$out'"
    exit 1
  fi
  echo "PASS $label (rc=$rc out='$out')"
}

echo "== [2/4] Real source-to-ELF64 execution (arithmetic, full-width, trap vs exit 132, branch, loop) =="
run_case "u8_0_0" "$CORPUS/01_arith_u8_checked.laras" "checked_add_u8" "0,0" 0 "0"
run_case "u8_127_1" "$CORPUS/01_arith_u8_checked.laras" "checked_add_u8" "127,1" 0 "128"
run_case "u8_255_0" "$CORPUS/01_arith_u8_checked.laras" "checked_add_u8" "255,0" 0 "255"
run_case "u8_255_1_trap" "$CORPUS/01_arith_u8_checked.laras" "checked_add_u8" "255,1" 132 ""
run_case "i64_1000_234" "$CORPUS/03_arith_full_width.laras" "add_i64" "1000,234" 0 "1234"
run_case "exit_132_normal" "$CORPUS/03_arith_full_width.laras" "exit_132_val" "" 0 "132"
run_case "branch_true" "$CORPUS/05_branches_and_flag_clobber.laras" "branch_arms" "1,42" 0 "52"
run_case "branch_false" "$CORPUS/05_branches_and_flag_clobber.laras" "branch_arms" "0,42" 0 "32"
run_case "loop_sum_1_10" "$CORPUS/06_loop_sum_and_empty.laras" "sum_range" "1,10" 0 "55"
run_case "loop_empty" "$CORPUS/06_loop_sum_and_empty.laras" "sum_range" "10,5" 0 "0"
run_case "loop_break_cont" "$CORPUS/06_loop_sum_and_empty.laras" "loop_break_continue" "10" 0 "25"

echo "== [3/4] Source mutation changes compiled executable output (no fixed template) =="
cat >"$TMP/mut_a.laras" <<'EOF'
pub fn f(a: u64, b: u64) -> u64:
    return a + b
EOF
cat >"$TMP/mut_b.laras" <<'EOF'
pub fn f(a: u64, b: u64) -> u64:
    return a * b
EOF
run_case "mut_add" "$TMP/mut_a.laras" "f" "6,7" 0 "13"
run_case "mut_mul" "$TMP/mut_b.laras" "f" "6,7" 0 "42"
if cmp -s "$TMP/bin_mut_add" "$TMP/bin_mut_mul"; then
  echo "FAIL source mutation produced identical ELF binaries"
  exit 1
fi
echo "PASS source_mutation_distinct_binaries"

echo "== [4/4] Early deferred-target denial produces zero output artifact =="
set +e
"$LARAS" build "$CORPUS/01_arith_u8_checked.laras" -o "$TMP/should_not_exist" --target riscv64Target >/dev/null 2>&1
rc_rv=$?
"$LARAS" build "$CORPUS/01_arith_u8_checked.laras" -o "$TMP/should_not_exist2" --target aarch64Target >/dev/null 2>&1
rc_aa=$?
"$LARAS" build "$CORPUS/01_arith_u8_checked.laras" -o "$TMP/should_not_exist3" --feature avx512 >/dev/null 2>&1
rc_av=$?
set -e
if [[ "$rc_rv" -eq 0 || "$rc_aa" -eq 0 || "$rc_av" -eq 0 || -e "$TMP/should_not_exist" || -e "$TMP/should_not_exist2" || -e "$TMP/should_not_exist3" ]]; then
  echo "FAIL deferred target/feature denial failed"
  exit 1
fi
echo "PASS early_deferred_denials_no_artifact"

echo "M14 replay OK (real_source_to_elf=OK cases=13 deferred_denials=OK)"
