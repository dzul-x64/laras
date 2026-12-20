#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"
VERIFIER="$ROOT/tools/verify_corpus_inventory.py"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

make_copy() {
  local dst="$1"
  rm -rf "$dst"
  mkdir -p "$dst/tests"
  cp -a "$ROOT/tests/a4" "$dst/tests/a4"
  cp -a "$ROOT/tests/m14_m21" "$dst/tests/m14_m21"
  cp -a "$ROOT/tests/m21" "$dst/tests/m21"
}

expect_rc() {
  local label="$1"
  local want_rc="$2"
  local dir="$3"
  local roots="${4:-$dir/tests/a4/inventory_roots.sha256}"
  set +e
  out="$(python3 "$VERIFIER" --root "$dir" --roots-file "$roots" 2>&1)"
  rc=$?
  set -e
  if [[ "$rc" -ne "$want_rc" ]]; then
    echo "FAIL [$label] expected rc=$want_rc got rc=$rc output='$out'"
    exit 1
  fi
  echo "PASS [$label] rc=$rc :: $out"
}

# 1. Valid baseline copy
make_copy "$TMP/c1"
expect_rc "valid_copy" 0 "$TMP/c1"

# 2. Mutated fixture (1-byte change)
make_copy "$TMP/c2"
echo " " >> "$TMP/c2/tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.hova"
expect_rc "mutated_fixture" 16 "$TMP/c2"

# 3. Deleted manifest.md
make_copy "$TMP/c3"
rm "$TMP/c3/tests/m14_m21/helium_corpus/manifest.md"
expect_rc "deleted_manifest" 15 "$TMP/c3"

# 4. Jointly modified fixture + corpus_inventory.json (root digest still pinned outside!)
make_copy "$TMP/c4"
echo " " >> "$TMP/c4/tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.hova"
python3 - "$TMP/c4" <<'PY'
import hashlib, json, sys
from pathlib import Path
root = Path(sys.argv[1])
inv_p = root / "tests/a4/corpus_inventory.json"
inv = json.loads(inv_p.read_text())
f_p = root / "tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.hova"
data = f_p.read_bytes()
for rec in inv["files"]:
    if rec["path"] == "positive/01_arith_u8_checked.hova":
        rec["sha256"] = hashlib.sha256(data).hexdigest()
        rec["bytes"] = len(data)
inv_p.write_text(json.dumps(inv, indent=2) + "\n")
PY
expect_rc "jointly_modified_fixture_and_inventory" 11 "$TMP/c4"

# 5. Extra unexpected file in corpus
make_copy "$TMP/c5"
echo "extra" > "$TMP/c5/tests/m14_m21/helium_corpus/positive/99_extra.hova"
expect_rc "extra_file" 15 "$TMP/c5"

# 6. Duplicate/replaced identity with unchanged total (modified inventory + updated root check separately)
make_copy "$TMP/c6"
python3 - "$TMP/c6" <<'PY'
import hashlib, json, sys
from pathlib import Path
root = Path(sys.argv[1])
inv_p = root / "tests/a4/corpus_inventory.json"
inv = json.loads(inv_p.read_text())
inv["files"][0] = dict(inv["files"][1])
inv_p.write_text(json.dumps(inv, indent=2) + "\n")
roots_p = root / "tests/a4/inventory_roots.sha256"
lines = []
for rel in ("tests/a4/corpus_inventory.json", "tests/a4/holdout_inventory.json"):
    d = hashlib.sha256((root / rel).read_bytes()).hexdigest()
    lines.append(f"{d}  {rel}")
roots_p.write_text("\n".join(lines) + "\n")
PY
expect_rc "duplicate_identity_same_total" 14 "$TMP/c6"

# 7. Symlink escape
make_copy "$TMP/c7"
echo "secret" > "$TMP/outside.hova"
ln -sf "$TMP/outside.hova" "$TMP/c7/tests/m14_m21/helium_corpus/positive/99_link.hova"
expect_rc "symlink_escape" 13 "$TMP/c7"

# 8. Modified expected.json
make_copy "$TMP/c8"
echo " " >> "$TMP/c8/tests/m14_m21/helium_corpus/expected.json"
expect_rc "modified_expected_json" 16 "$TMP/c8"

# 9. Missing root digests file
make_copy "$TMP/c9"
rm "$TMP/c9/tests/a4/inventory_roots.sha256"
expect_rc "missing_roots_file" 10 "$TMP/c9"

# 10. Restored copy passes again
make_copy "$TMP/c10"
expect_rc "restored_valid" 0 "$TMP/c10"

# 11. Aggregate propagation test via replay_all.sh copy
make_copy "$TMP/agg"
mkdir -p "$TMP/agg/tools"
cp "$ROOT/tools/env.sh" "$ROOT/tools/verify_corpus_inventory.py" "$ROOT/tools/replay_all.sh" "$TMP/agg/tools/"
echo " " >> "$TMP/agg/tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.hova"
set +e
agg_out="$(bash "$TMP/agg/tools/replay_all.sh" 2>&1)"
agg_rc=$?
set -e
if [[ "$agg_rc" -eq 0 ]]; then
  echo "FAIL [aggregate_propagation] replay_all.sh succeeded despite mutated fixture!"
  exit 1
fi
echo "PASS [aggregate_propagation] replay_all.sh failed closed with rc=$agg_rc"

echo "A4_SELF_TEST_OK (11/11 controls PASS)"
