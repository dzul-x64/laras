#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"
LARAS="$ROOT/compiler/target/release/laras"
CORR_CHECK="$ROOT/formal/.lake/build/bin/corr_check"
SRC="$ROOT/tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.laras"
LOOP_SRC="$ROOT/tests/m14_m21/helium_corpus/positive/06_loop_sum_and_empty.laras"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "== [1/4] Two-run isolated build reproducibility =="
"$LARAS" build "$SRC" -o "$TMP/run1" --fn checked_add_u8 --args 120,5 >/dev/null
"$LARAS" build "$SRC" -o "$TMP/run2" --fn checked_add_u8 --args 120,5 >/dev/null
sha1="$(sha256sum "$TMP/run1" | awk '{print $1}')"
sha2="$(sha256sum "$TMP/run2" | awk '{print $1}')"
if [[ "$sha1" != "$sha2" ]]; then
  echo "FAIL non-reproducible build: $sha1 vs $sha2"
  exit 1
fi
echo "PASS reproducible_two_run_sha256=$sha1"

echo "== [2/4] Frozen Helium corpus & holdout strict inventory gate (A4) =="
set +e
python3 "$ROOT/tools/verify_corpus_inventory.py" --root "$ROOT"
a4_m21_rc=$?
set -e
echo "A4_M21_CHILD_RC=$a4_m21_rc"
if [[ "$a4_m21_rc" -ne 0 ]]; then
  echo "M21_ABORTED_AT=A4_GATE CHILD_RC=$a4_m21_rc" >&2
  exit "$a4_m21_rc"
fi
echo "PASS corpus_and_holdout_inventory_verified"

echo "== [3/4] Evaluator self-audit (5 injected fault controls) =="
# Control 1: Corrupted ELF artifact byte after validation must be rejected
"$LARAS" build "$LOOP_SRC" -o "$TMP/valid_loop" --fn sum_range --args 1,10 >/dev/null
cp "$TMP/valid_loop" "$TMP/corrupt_loop"
python3 - "$TMP/corrupt_loop" <<'PY'
import sys
p = sys.argv[1]
b = bytearray(open(p, 'rb').read())
# Flip a byte inside ELF e_machine header (offset 18)
b[18] ^= 0x01
open(p, 'wb').write(b)
PY
# Re-verify corrupt ELF fails cleanly via laras-link / cannot pass execution
set +e
"$TMP/corrupt_loop" >/dev/null 2>&1
rc_bad_elf=$?
set -e
if [[ "$rc_bad_elf" -eq 0 ]]; then
  echo "FAIL corrupted ELF executed with rc=0"
  exit 1
fi
echo "PASS audit_corrupted_elf_rejected (rc=$rc_bad_elf)"

# Control 2: Removed proof artifact must flip report to missing_proof and exit nonzero
set +e
rep_miss="$(LARAS_PROOF_DIR="$TMP/no_proofs" "$LARAS" report "$SRC")"
rc_miss=$?
set -e
if [[ "$rc_miss" -eq 0 || "$rep_miss" != *"missing_proof"* ]]; then
  echo "FAIL audit removed proof still accepted (rc=$rc_miss): $rep_miss"
  exit 1
fi
echo "PASS audit_removed_proof_detected (rc=$rc_miss)"

# Control 3: Tampered correspondence cert (wrong digest / swapped IR) rejected by corr_check
"$LARAS" export-correspondence "$SRC" "$TMP/good.cert" >/dev/null
"$CORR_CHECK" "$TMP/good.cert" >/dev/null
sed 's/^DIGEST|.*$/DIGEST|0000000000000000/' "$TMP/good.cert" >"$TMP/stale.cert"
if "$CORR_CHECK" "$TMP/stale.cert" >/dev/null 2>&1; then
  echo "FAIL audit stale digest accepted by corr_check"
  exit 1
fi
echo "PASS audit_stale_digest_rejected"

# Control 4: Empty correspondence cert rejected by corr_check
: >"$TMP/empty.cert"
if "$CORR_CHECK" "$TMP/empty.cert" >/dev/null 2>&1; then
  echo "FAIL audit empty cert accepted by corr_check"
  exit 1
fi
echo "PASS audit_empty_cert_rejected"

# Control 5: Deferred feature denial under build must emit no artifact
rm -f "$TMP/denied_out"
set +e
"$LARAS" build "$SRC" -o "$TMP/denied_out" --fn checked_add_u8 --args 120,5 --feature avx512 >/dev/null 2>&1
rc_den=$?
set -e
if [[ "$rc_den" -eq 0 || -e "$TMP/denied_out" ]]; then
  echo "FAIL audit deferred feature not denied"
  exit 1
fi
echo "PASS audit_deferred_denial_no_artifact (rc=$rc_den)"

echo "== [4/4] Lean workspace hygiene scan =="
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal" --exclude-dir=.lake; then
  echo "FAIL Lean hygiene violation"
  exit 1
fi
echo "PASS lean_hygiene_clean"

echo "M21 replay OK (reproducible=OK self_audit=5/5 lean_hygiene=OK)"
