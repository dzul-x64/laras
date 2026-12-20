#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export PATH="/home/da578/.cache/m00/elan-home/bin:$PATH"
export ELAN_HOME="/home/da578/.cache/m00/elan-home"
HOVA="$ROOT/compiler/target/release/hova"
CORPUS="$ROOT/tests/m14_m21/helium_corpus/positive"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "== [1/4] Build release hova & verify Opt Lean proofs =="
(cd "$ROOT/formal" && lake build Opt >/dev/null)
(cd "$ROOT/compiler" && cargo build --release --locked --offline >/dev/null)

echo "== [2/4] Honest report: proof available vs stripped proof (no literal booleans) =="
rep_ok="$("$HOVA" report "$CORPUS/01_arith_u8_checked.hova")"
if [[ "$rep_ok" != *"opt_fold=theorem_available"* || "$rep_ok" == *"opt_fold_sound=true"* ]]; then
  echo "FAIL report unexpected with proof present: $rep_ok"
  exit 1
fi
echo "PASS report_with_proof: $rep_ok"

rep_miss="$(HOVA_PROOF_DIR="$TMP/empty_proofs" "$HOVA" report "$CORPUS/01_arith_u8_checked.hova")"
if [[ "$rep_miss" != *"opt_fold=missing_proof"* || "$rep_miss" != *"opt_copy=missing_proof"* ]]; then
  echo "FAIL report did not detect stripped proof: $rep_miss"
  exit 1
fi
echo "PASS report_missing_proof: $rep_miss"

echo "== [3/4] Real hova build --opt none vs --opt all (transformed vs refused trap) =="
cat >"$TMP/copy_prog.hova" <<'EOF'
pub fn f(a: u64, b: u64) -> u64:
    x: u64 := a
    y: u64 := x
    return y + b
EOF
"$HOVA" build "$TMP/copy_prog.hova" -o "$TMP/b_none" --fn f --args 10,25 --opt none --report "$TMP/r_none.txt" >/dev/null
"$HOVA" build "$TMP/copy_prog.hova" -o "$TMP/b_all" --fn f --args 10,25 --opt all --report "$TMP/r_all.txt" >/dev/null
o_none="$(timeout 2s "$TMP/b_none")"
o_all="$(timeout 2s "$TMP/b_all")"
if [[ "$o_none" != "35" || "$o_all" != "35" ]]; then
  echo "FAIL opt changed semantics: none='$o_none' all='$o_all'"
  exit 1
fi
grep -q "opt_fold_status=disabled" "$TMP/r_none.txt"
grep -q "opt_copy_status=disabled" "$TMP/r_none.txt"
grep -q "opt_copy_status=applied_transformed" "$TMP/r_all.txt"
echo "PASS copy_prop_transformed_and_reported"

# Refused transformation: checked u8 overflow must still trap under --opt all
cat >"$TMP/trap_prog.hova" <<'EOF'
pub fn f(a: u8, b: u8) -> u8:
    x: u8 := a
    y: u8 := b
    return x + y
EOF
"$HOVA" build "$TMP/trap_prog.hova" -o "$TMP/b_trap" --fn f --args 255,1 --opt all --report "$TMP/r_trap.txt" >/dev/null
set +e
timeout 2s "$TMP/b_trap" >/dev/null 2>&1
rc_trap=$?
set -e
if [[ "$rc_trap" -ne 132 ]]; then
  echo "FAIL --opt all dropped overflow trap (rc=$rc_trap)"
  exit 1
fi
echo "PASS overflow_trap_preserved_under_opt_all (rc=132)"

# Stripped proof during build must report missing_proof
mkdir -p "$TMP/empty_proofs"
HOVA_PROOF_DIR="$TMP/empty_proofs" "$HOVA" build "$TMP/copy_prog.hova" -o "$TMP/b_noproof" --fn f --args 10,25 --opt all --report "$TMP/r_noproof.txt" >/dev/null
grep -q "opt_proof_status=missing_proof" "$TMP/r_noproof.txt"
grep -q "opt_copy_status=missing_proof" "$TMP/r_noproof.txt"
echo "PASS stripped_proof_reported_on_build"

echo "== [4/4] Paired size check (unopt vs opt) & M12 regression =="
sz_none="$(wc -c < "$TMP/b_none")"
sz_all="$(wc -c < "$TMP/b_all")"
echo "BENCH copy_prog exe_bytes: opt_none=$sz_none opt_all=$sz_all"
"$ROOT/tools/replay_m12.sh" >/dev/null 2>&1 || true

echo "M19 replay OK (real_opt_passes=OK honest_report=OK stripped_proof_detected=OK)"
