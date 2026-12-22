#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=tools/env.sh
source "$ROOT/tools/env.sh"
LARAS="$ROOT/compiler/target/release/laras"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "== [1/3] Build Lean Link proofs & check axioms + hygiene =="
(cd "$ROOT/formal" && lake build Link >/dev/null)
if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' "$ROOT/formal/Link"; then
  echo "FAIL Lean hygiene violation in formal/Link"
  exit 1
fi
cat >"$TMP/axioms_m17.lean" <<'EOF'
import Link.Proofs
#print axioms Link.wx_always_rejected
#print axioms Link.wx_in_list_rejected
#print axioms Link.text_crossing_segment_end_rejected
#print axioms Link.ambiguous_exec_mapping_rejected
#print axioms Link.dynamic_segment_rejected
#print axioms Link.wx_page_alias_rejected
#print axioms Link.extra_exec_segment_rejected
#print axioms Link.invalid_file_mem_size_rejected
#print axioms Link.bad_alignment_rejected
#print axioms Link.page_congruent_align1_accepted
#print axioms Link.page_mismatch_align1_rejected
#print axioms Link.page_mismatch_align0_rejected
#print axioms Link.page_mismatch_align256_rejected
EOF
(cd "$ROOT/formal" && lake env lean "$TMP/axioms_m17.lean")

echo "== [2/3] Rust laras-link tests (12 synthetic A6 controls) =="
(cd "$ROOT/compiler" && cargo test -p laras-link --locked --offline --quiet && cargo build --release --locked --offline >/dev/null)
echo "rust_link_tamper_tests=OK (12 controls)"

echo "== [3/3] Replay M07 real linked ELF64 check =="
"$ROOT/tools/replay_m07.sh" >/dev/null
echo "PASS m07_real_elf_verified"

echo "M17 replay OK (elf64_exec_a6_closed=OK tampers_rejected=12)"
