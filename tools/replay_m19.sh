#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"
LARAS="$ROOT/compiler/target/release/laras"
CORPUS="$ROOT/tests/m14_m21/helium_corpus/positive"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "== [1/4] Build release laras & verify Opt Lean proofs =="
(cd "$ROOT/formal" && lake build Opt >/dev/null)
(cd "$ROOT/compiler" && cargo build --release --locked --offline >/dev/null)

echo "== [2/4] Honest report: proof available vs stripped proof (no literal booleans) =="
rep_ok="$("$LARAS" report "$CORPUS/01_arith_u8_checked.laras")"
if [[ "$rep_ok" != *"opt_fold=theorem_available"* || "$rep_ok" == *"opt_fold_sound=true"* ]]; then
  echo "FAIL report unexpected with proof present: $rep_ok"
  exit 1
fi
echo "PASS report_with_proof: $rep_ok"

set +e
rep_miss="$(LARAS_PROOF_DIR="$TMP/empty_proofs" "$LARAS" report "$CORPUS/01_arith_u8_checked.laras")"
rc_miss=$?
set -e
if [[ "$rc_miss" -ne 4 || "$rep_miss" != *"opt_fold=missing_proof"* || "$rep_miss" != *"opt_copy=missing_proof"* ]]; then
  echo "FAIL report did not detect stripped proof (rc=$rc_miss): $rep_miss"
  exit 1
fi
echo "PASS report_missing_proof (rc=$rc_miss): $rep_miss"

# A5 negative: empty file instead of real proof .olean
mkdir -p "$TMP/zero_proofs/Opt"
: > "$TMP/zero_proofs/Opt/Proofs.olean"
: > "$TMP/zero_proofs/Opt/MirOpt.olean"
set +e
rep_zero="$(LARAS_PROOF_DIR="$TMP/zero_proofs" "$LARAS" report "$CORPUS/01_arith_u8_checked.laras")"
rc_zero=$?
set -e
if [[ "$rc_zero" -ne 4 || "$rep_zero" != *"opt_fold=invalid_proof"* ]]; then
  echo "FAIL report accepted empty proof file (rc=$rc_zero): $rep_zero"
  exit 1
fi
echo "PASS report_empty_proof_rejected (rc=$rc_zero)"

# A5 negative: directory instead of regular file
mkdir -p "$TMP/dir_proofs/Opt/Proofs.olean" "$TMP/dir_proofs/Opt/MirOpt.olean"
set +e
rep_dir="$(LARAS_PROOF_DIR="$TMP/dir_proofs" "$LARAS" report "$CORPUS/01_arith_u8_checked.laras")"
rc_dir=$?
set -e
if [[ "$rc_dir" -ne 4 || "$rep_dir" != *"opt_fold=invalid_proof"* ]]; then
  echo "FAIL report accepted directory-as-proof (rc=$rc_dir): $rep_dir"
  exit 1
fi
echo "PASS report_dir_proof_rejected (rc=$rc_dir)"

# A5 negative: two 1-byte fake .olean files MUST be rejected against pinned proof_root.sha256!
mkdir -p "$TMP/onebyte_proofs/Opt"
printf "x" > "$TMP/onebyte_proofs/Opt/Proofs.olean"
printf "y" > "$TMP/onebyte_proofs/Opt/MirOpt.olean"
set +e
rep_1b="$(LARAS_PROOF_DIR="$TMP/onebyte_proofs" "$LARAS" report "$CORPUS/01_arith_u8_checked.laras")"
rc_1b=$?
set -e
if [[ "$rc_1b" -ne 4 || "$rep_1b" != *"opt_fold=invalid_proof"* ]]; then
  echo "FAIL report accepted 1-byte fake proof files (rc=$rc_1b): $rep_1b"
  exit 1
fi
echo "PASS report_onebyte_fake_proof_rejected (rc=$rc_1b)"

# A5 negative: swapped Opt/Proofs.olean and Opt/MirOpt.olean MUST be rejected!
mkdir -p "$TMP/swap_proofs/Opt"
cp "$ROOT/formal/.lake/build/lib/lean/Opt/MirOpt.olean" "$TMP/swap_proofs/Opt/Proofs.olean"
cp "$ROOT/formal/.lake/build/lib/lean/Opt/Proofs.olean" "$TMP/swap_proofs/Opt/MirOpt.olean"
set +e
rep_sw="$(LARAS_PROOF_DIR="$TMP/swap_proofs" "$LARAS" report "$CORPUS/01_arith_u8_checked.laras")"
rc_sw=$?
set -e
if [[ "$rc_sw" -ne 4 || "$rep_sw" != *"opt_fold=invalid_proof"* ]]; then
  echo "FAIL report accepted swapped proof files (rc=$rc_sw): $rep_sw"
  exit 1
fi
echo "PASS report_swapped_proof_rejected (rc=$rc_sw)"

# A5 negative: truncated valid proof artifact MUST be rejected!
mkdir -p "$TMP/trunc_proofs/Opt"
head -c 64 "$ROOT/formal/.lake/build/lib/lean/Opt/Proofs.olean" > "$TMP/trunc_proofs/Opt/Proofs.olean"
cp "$ROOT/formal/.lake/build/lib/lean/Opt/MirOpt.olean" "$TMP/trunc_proofs/Opt/MirOpt.olean"
set +e
rep_tr="$(LARAS_PROOF_DIR="$TMP/trunc_proofs" "$LARAS" report "$CORPUS/01_arith_u8_checked.laras")"
rc_tr=$?
set -e
if [[ "$rc_tr" -ne 4 || "$rep_tr" != *"opt_fold=invalid_proof"* ]]; then
  echo "FAIL report accepted truncated proof file (rc=$rc_tr): $rep_tr"
  exit 1
fi
echo "PASS report_truncated_proof_rejected (rc=$rc_tr)"

echo "== [3/4] Real laras build --opt none vs --opt all (transformed vs refused trap) =="
cat >"$TMP/copy_prog.laras" <<'EOF'
pub fn f(a: u64, b: u64) -> u64:
    x: u64 := a
    y: u64 := x
    return y + b
EOF
"$LARAS" build "$TMP/copy_prog.laras" -o "$TMP/b_none" --fn f --args 10,25 --opt none --report "$TMP/r_none.txt" >/dev/null
"$LARAS" build "$TMP/copy_prog.laras" -o "$TMP/b_all" --fn f --args 10,25 --opt all --report "$TMP/r_all.txt" >/dev/null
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
cat >"$TMP/trap_prog.laras" <<'EOF'
pub fn f(a: u8, b: u8) -> u8:
    x: u8 := a
    y: u8 := b
    return x + y
EOF
"$LARAS" build "$TMP/trap_prog.laras" -o "$TMP/b_trap" --fn f --args 255,1 --opt all --report "$TMP/r_trap.txt" >/dev/null
set +e
timeout 2s "$TMP/b_trap" >/dev/null 2>&1
rc_trap=$?
set -e
if [[ "$rc_trap" -ne 132 ]]; then
  echo "FAIL --opt all dropped overflow trap (rc=$rc_trap)"
  exit 1
fi
echo "PASS overflow_trap_preserved_under_opt_all (rc=132)"

# Stripped proof during build must fail closed with rc=4 and publish zero artifact
mkdir -p "$TMP/empty_proofs"
set +e
noproof_out="$(LARAS_PROOF_DIR="$TMP/empty_proofs" "$LARAS" build "$TMP/copy_prog.laras" -o "$TMP/b_noproof" --fn f --args 10,25 --opt all --report "$TMP/r_noproof.txt" 2>&1)"
rc_noproof=$?
set -e
if [[ "$rc_noproof" -ne 4 ]]; then
  echo "FAIL stripped proof build expected rc=4, got rc=$rc_noproof: $noproof_out"
  exit 1
fi
echo "$noproof_out" | grep -q "BUILD_ERR opt_proof_invalid: status=missing_proof"
if [[ -e "$TMP/b_noproof" ]]; then
  echo "FAIL stripped proof build published artifact $TMP/b_noproof"
  exit 1
fi
echo "PASS stripped_proof_rejected_on_build (rc=4, no artifact)"

echo "== [4/4] Lean opt_check translation validator + paired size check + M12 regression =="
OPT_CHECK="$ROOT/formal/.lake/build/bin/opt_check"
(cd "$ROOT/formal" && lake build opt_check >/dev/null)
cat >"$TMP/opt_valid.cert" <<'EOF'
MODE|all
BEFORE|movi:0:8:120;movi:1:8:5;bin:add:2:0:1:8:false:false
AFTER|movi:0:8:120;movi:1:8:5;movi:2:8:125
EOF
"$OPT_CHECK" "$TMP/opt_valid.cert" >/dev/null
echo "PASS opt_check_valid_in_range_fold"

cat >"$TMP/opt_flag_bad.cert" <<'EOF'
MODE|fold
BEFORE|movi:0:8:255;movi:1:8:1;bin:add:2:0:1:8:false:true
AFTER|movi:0:8:255;movi:1:8:1;movi:2:8:0
EOF
if "$OPT_CHECK" "$TMP/opt_flag_bad.cert" >/dev/null 2>&1; then
  echo "FAIL opt_check accepted unsafe flag-producing fold!"
  exit 1
fi
echo "PASS opt_check_refused_flag_fold"

cat >"$TMP/opt_ovf_bad.cert" <<'EOF'
MODE|fold
BEFORE|movi:0:8:200;movi:1:8:100;bin:add:2:0:1:8:false:false
AFTER|movi:0:8:200;movi:1:8:100;movi:2:8:44
EOF
if "$OPT_CHECK" "$TMP/opt_ovf_bad.cert" >/dev/null 2>&1; then
  echo "FAIL opt_check accepted overflowing fold!"
  exit 1
fi
echo "PASS opt_check_refused_overflow_fold"

sz_none="$(wc -c < "$TMP/b_none")"
sz_all="$(wc -c < "$TMP/b_all")"
echo "BENCH copy_prog exe_bytes: opt_none=$sz_none opt_all=$sz_all"
"$ROOT/tools/replay_m12.sh"

echo "M19 replay OK (real_opt_passes=OK honest_report=OK stripped_proof_detected=OK opt_check=OK)"
