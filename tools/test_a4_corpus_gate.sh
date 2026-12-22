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

make_full_tree() {
  local dst="$1"
  make_copy "$dst"
  mkdir -p "$dst/tools" "$dst/experiments/m00"
  cp -a "$ROOT/tools/env.sh" "$ROOT/tools/verify_corpus_inventory.py" "$ROOT/tools/replay_all.sh" "$dst/tools/"
  # Provide harmless marker stubs for subordinate scripts strictly to prove ZERO
  # downstream execution when the A4 pre-gate fails (not used for positive pass).
  for s in replay_m01.sh replay_m02.sh replay_m03.sh replay_m04.sh replay_m05.sh \
           replay_m06.sh replay_m07.sh replay_m08.sh replay_m09.sh replay_m10.sh \
           replay_m11.sh replay_m12.sh replay_m13.sh replay_m14.sh replay_m15.sh \
           replay_m16.sh replay_m17.sh replay_m18.sh replay_m19.sh replay_m20.sh \
           replay_m21.sh; do
    cat >"$dst/tools/$s" <<'STUB'
#!/usr/bin/env bash
echo "DOWNSTREAM_RAN" >> "${LARAS_DOWNSTREAM_MARKER:?}"
exit 0
STUB
    chmod +x "$dst/tools/$s"
  done
  cat >"$dst/experiments/m00/replay.sh" <<'STUB'
#!/usr/bin/env bash
echo "DOWNSTREAM_RAN" >> "${LARAS_DOWNSTREAM_MARKER:?}"
exit 0
STUB
  chmod +x "$dst/experiments/m00/replay.sh"
}

expect_rc() {
  local label="$1"
  local want_rc="$2"
  local dir="$3"
  local want_token="${4:-}"
  local roots="${5:-$dir/tests/a4/inventory_roots.sha256}"
  set +e
  out="$(LARAS_RUN_ID="selftest-$label" python3 "$VERIFIER" --root "$dir" --roots-file "$roots" 2>&1)"
  rc=$?
  set -e
  if [[ "$rc" -ne "$want_rc" ]]; then
    echo "FAIL [$label] expected rc=$want_rc got rc=$rc output='$out'"
    exit 1
  fi
  if [[ -n "$want_token" && "$out" != *"$want_token"* ]]; then
    echo "FAIL [$label] missing expected token '$want_token' in output='$out'"
    exit 1
  fi
  echo "PASS [$label] rc=$rc :: $(echo "$out" | tr '\n' ' ')"
}

# 1. Valid baseline copy
make_copy "$TMP/c1"
expect_rc "valid_copy" 0 "$TMP/c1" "CORPUS_VERIFY_STATUS=PASS CODE=0 REASON=OK RUN_ID=selftest-valid_copy CORPUS_FILES=20 CASES=52 HOLDOUTS=3"

# 2. Mutated fixture (1-byte change) with exact causal fields
make_copy "$TMP/c2"
FIX_REL="tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.laras"
EXP_SHA="$(sha256sum "$TMP/c2/$FIX_REL" | awk '{print $1}')"
echo " " >> "$TMP/c2/$FIX_REL"
OBS_SHA="$(sha256sum "$TMP/c2/$FIX_REL" | awk '{print $1}')"
expect_rc "mutated_fixture" 16 "$TMP/c2" "REASON=HASH_MISMATCH"
set +e
mut_out="$(LARAS_RUN_ID="selftest-mut-detail" python3 "$VERIFIER" --root "$TMP/c2" 2>&1)"
mut_rc=$?
set -e
if [[ "$mut_rc" -ne 16 || "$mut_out" != *"REL_PATH=$FIX_REL"* || "$mut_out" != *"EXPECTED_SHA256=$EXP_SHA"* || "$mut_out" != *"OBSERVED_SHA256=$OBS_SHA"* ]]; then
  echo "FAIL [mutated_fixture_causal_fields] rc=$mut_rc out='$mut_out'"
  exit 1
fi
echo "PASS [mutated_fixture_causal_fields] rc=16 path=$FIX_REL exp=$EXP_SHA obs=$OBS_SHA"

# 3. Deleted manifest.md
make_copy "$TMP/c3"
rm "$TMP/c3/tests/m14_m21/helium_corpus/manifest.md"
expect_rc "deleted_manifest" 15 "$TMP/c3" "REASON=MISSING_FILE"

# 4. Jointly modified fixture + corpus_inventory.json (root digest still pinned outside)
make_copy "$TMP/c4"
echo " " >> "$TMP/c4/$FIX_REL"
python3 - "$TMP/c4" <<'PY'
import hashlib, json, sys
from pathlib import Path
root = Path(sys.argv[1])
inv_p = root / "tests/a4/corpus_inventory.json"
inv = json.loads(inv_p.read_text())
f_p = root / "tests/m14_m21/helium_corpus/positive/01_arith_u8_checked.laras"
data = f_p.read_bytes()
for rec in inv["files"]:
    if rec["path"] == "positive/01_arith_u8_checked.laras":
        rec["sha256"] = hashlib.sha256(data).hexdigest()
        rec["bytes"] = len(data)
inv_p.write_text(json.dumps(inv, indent=2) + "\n")
PY
expect_rc "jointly_modified_fixture_and_inventory" 11 "$TMP/c4" "REASON=ROOT_DIGEST_MISMATCH"

# 5. Extra unexpected file in corpus
make_copy "$TMP/c5"
echo "extra" > "$TMP/c5/tests/m14_m21/helium_corpus/positive/99_extra.laras"
expect_rc "extra_file" 15 "$TMP/c5" "REASON=EXTRA_FILE"

# 6. Duplicate/replaced identity with unchanged total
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
expect_rc "duplicate_identity_same_total" 11 "$TMP/c6" "REASON=EXTERNAL_ANCHOR_MISMATCH"

# 7. Symlink escape
make_copy "$TMP/c7"
echo "secret" > "$TMP/outside.laras"
ln -sf "$TMP/outside.laras" "$TMP/c7/tests/m14_m21/helium_corpus/positive/99_link.laras"
expect_rc "symlink_escape" 13 "$TMP/c7" "REASON=SYMLINK"

# 8. Modified expected.json
make_copy "$TMP/c8"
echo " " >> "$TMP/c8/tests/m14_m21/helium_corpus/expected.json"
expect_rc "modified_expected_json" 16 "$TMP/c8" "REASON=HASH_MISMATCH"

# 9. Missing root digests file
make_copy "$TMP/c9"
rm "$TMP/c9/tests/a4/inventory_roots.sha256"
expect_rc "missing_roots_file" 10 "$TMP/c9" "REASON=MISSING"

# 10. Restored copy passes again
make_copy "$TMP/c10"
expect_rc "restored_valid" 0 "$TMP/c10" "CORPUS_VERIFY_STATUS=PASS"

# 11. Aggregate propagation: valid -> corrupt (exact rc=16 + causal fields + NO downstream) -> restored
make_full_tree "$TMP/agg"
MARKER="$TMP/agg_downstream.marker"
rm -f "$MARKER"
set +e
val_out="$(LARAS_RUN_ID="agg-valid" LARAS_DOWNSTREAM_MARKER="$MARKER" bash "$TMP/agg/tools/replay_all.sh" 2>&1)"
val_rc=$?
set -e
if [[ "$val_rc" -ne 0 || ! -f "$MARKER" ]]; then
  echo "FAIL [aggregate_valid_control] rc=$val_rc marker_exists=$(test -f "$MARKER" && echo yes || echo no) out='$val_out'"
  exit 1
fi
echo "PASS [aggregate_valid_control] rc=0 downstream_ran=yes"

rm -f "$MARKER"
echo " " >> "$TMP/agg/$FIX_REL"
set +e
agg_out="$(LARAS_RUN_ID="agg-corrupt" LARAS_DOWNSTREAM_MARKER="$MARKER" bash "$TMP/agg/tools/replay_all.sh" 2>&1)"
agg_rc=$?
set -e
if [[ "$agg_rc" -ne 16 ]]; then
  echo "FAIL [aggregate_propagation_rc] expected exact rc=16 got rc=$agg_rc out='$agg_out'"
  exit 1
fi
if [[ "$agg_out" != *"REASON=HASH_MISMATCH"* || "$agg_out" != *"REL_PATH=$FIX_REL"* || "$agg_out" != *"EXPECTED_SHA256=$EXP_SHA"* || "$agg_out" != *"OBSERVED_SHA256=$OBS_SHA"* || "$agg_out" != *"A4_PREGATE_CHILD_RC=16"* || "$agg_out" != *"RUN_ID=agg-corrupt"* ]]; then
  echo "FAIL [aggregate_propagation_fields] missing causal fields in out='$agg_out'"
  exit 1
fi
if [[ -e "$MARKER" ]]; then
  echo "FAIL [aggregate_propagation_no_downstream] downstream executed despite A4 failure!"
  exit 1
fi
echo "PASS [aggregate_propagation] exact rc=16 HASH_MISMATCH path=$FIX_REL no_downstream=true"

cp -a "$ROOT/$FIX_REL" "$TMP/agg/$FIX_REL"
rm -f "$MARKER"
set +e
rst_out="$(LARAS_RUN_ID="agg-restored" LARAS_DOWNSTREAM_MARKER="$MARKER" bash "$TMP/agg/tools/replay_all.sh" 2>&1)"
rst_rc=$?
set -e
if [[ "$rst_rc" -ne 0 || ! -f "$MARKER" ]]; then
  echo "FAIL [aggregate_restored_control] rc=$rst_rc out='$rst_out'"
  exit 1
fi
echo "PASS [aggregate_restored_control] rc=0 downstream_ran=yes"

echo "A4_SELF_TEST_OK (11/11 controls PASS with exact causal rc & zero downstream)"
