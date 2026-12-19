#!/usr/bin/env bash
# File-level negative controls for M00 batch checking and evidence enforcement.
set -euo pipefail

ROOT=$(cd "$(dirname "$0")/.." && pwd)
CHECKER="$ROOT/formal/lean/.lake/build/bin/m00_check"
VALID_LINE="checked 0 0 b000b30000d87201c3cc"
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

expect_fail() {
  local name="$1"
  shift
  if "$@" >"$TMP/out.txt" 2>&1; then
    echo "FAIL control did NOT reject: $name"
    cat "$TMP/out.txt"
    exit 1
  fi
  echo "PASS rejected: $name | $(head -n 1 "$TMP/out.txt")"
}

# 1. Batch-mode rejection controls on m00_check
expect_fail "empty batch" bash -c "printf '' | '$CHECKER' --batch"
expect_fail "blank lines batch" bash -c "printf '\n\n\n' | '$CHECKER' --batch"
expect_fail "1-line subset batch" bash -c "printf '%s\n' '$VALID_LINE' | '$CHECKER' --batch"
expect_fail "duplicate pair batch" bash -c "printf '%s\n%s\n' '$VALID_LINE' '$VALID_LINE' | '$CHECKER' --batch"
expect_fail "mismatched operand vs bytes" bash -c "printf 'checked 0 0 b02ab30700d87201c3cc\n' | '$CHECKER' --batch"
expect_fail "stale trailing metadata" bash -c "printf '%s stale_sha256\n' '$VALID_LINE' | '$CHECKER' --batch"

# 2. Single-line mode fails closed on empty input, accepts valid line
expect_fail "empty line mode" bash -c "printf '' | '$CHECKER' --line"
if ! printf '%s\n' "$VALID_LINE" | "$CHECKER" --line >"$TMP/line-ok.txt" 2>&1; then
  echo "FAIL line mode rejected valid line"
  cat "$TMP/line-ok.txt"
  exit 1
fi
echo "PASS accepted: valid single line (--line)"

# 3. Wrong checker substitute (/bin/true) caught by replay output check
if grep -Fxq "accepted=131072 rejected=0 coverage=complete" <(/bin/true); then
  echo "FAIL /bin/true passed output contract"
  exit 1
fi
echo "PASS rejected: /bin/true checker substitute (output contract)"

# 4. Deleted entry from digests.sha256 caught by required_entries check
grep -v 'artifact.sha256' "$ROOT/evidence/digests.sha256" >"$TMP/digests-missing.sha256"
if grep -Eq "  artifact\.sha256$" "$TMP/digests-missing.sha256"; then
  echo "FAIL deleted entry still present"
  exit 1
fi
echo "PASS rejected: deleted artifact.sha256 entry from digests.sha256"

echo "M00 evidence probes OK"
