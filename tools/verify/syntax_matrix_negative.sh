#!/usr/bin/env bash
set -u

CC="${LARAS_NATIVE:-/tmp/laras-v3-dir/laras-native}"
TMP_DIR="/tmp/laras-g2-neg"
rm -rf "$TMP_DIR"
mkdir -p "$TMP_DIR"

pass=0
fail=0
diverged=0
pending=0

run_expect_fail() {
    local label="$1"
    local expect_rc="$2"
    local code="$3"
    local src="$TMP_DIR/${label}.laras"
    local out="$TMP_DIR/${label}.out"
    printf "%s\n" "$code" > "$src"
    "$CC" "$src" linux-x64 "$out" -O0 --no-cache >/dev/null 2>&1
    local rc=$?
    if [[ "$rc" -eq "$expect_rc" ]]; then
        echo "IMPLEMENTED_VERIFIED  ${label} (rc=${rc})"
        pass=$((pass + 1))
    else
        echo "MISMATCH              ${label} (expect=${expect_rc}, got=${rc})"
        fail=$((fail + 1))
    fi
}

run_divergence() {
    local label="$1"
    local code="$2"
    local src="$TMP_DIR/${label}.laras"
    local out="$TMP_DIR/${label}.out"
    printf "%s\n" "$code" > "$src"
    "$CC" "$src" linux-x64 "$out" -O0 --no-cache >/dev/null 2>&1
    local rc=$?
    if [[ "$rc" -eq 0 ]]; then
        echo "KNOWN_DIVERGENCE      ${label} (currently accepted rc=0; G1 target=reject)"
        diverged=$((diverged + 1))
    else
        echo "IMPLEMENTED_VERIFIED  ${label} (rejected rc=${rc})"
        pass=$((pass + 1))
    fi
}

run_target_pending() {
    local label="$1"
    local code="$2"
    local src="$TMP_DIR/${label}.laras"
    local out="$TMP_DIR/${label}.out"
    printf "%s\n" "$code" > "$src"
    "$CC" "$src" linux-x64 "$out" -O0 --no-cache >/dev/null 2>&1
    local rc=$?
    if [[ "$rc" -ne 0 ]]; then
        echo "APPROVED_TARGET_PEND  ${label} (not yet implemented, rc=${rc})"
        pending=$((pending + 1))
    else
        echo "IMPLEMENTED_VERIFIED  ${label} (rc=0)"
        pass=$((pass + 1))
    fi
}

# --- Implemented & verified negative cases ---
run_expect_fail "a02_bare_after_label" 81 $'fn p(a: u64, b: u64) -> u64:\n    return a + b\npub fn main() -> u64:\n    return p(b: 2, 1)'
run_expect_fail "a02_duplicate_label" 81 $'fn p(a: u64, b: u64) -> u64:\n    return a + b\npub fn main() -> u64:\n    return p(a: 1, a: 2)'
run_expect_fail "a02_unknown_label" 81 $'fn p(a: u64, b: u64) -> u64:\n    return a + b\npub fn main() -> u64:\n    return p(c: 1, b: 2)'
run_expect_fail "immutable_assign" 49 $'pub fn main() -> u64:\n    x := 1\n    x = 2\n    return x'
run_expect_fail "qmark_not_active_yet" 80 $'fn f() -> Result<u64, u64>:\n    return ok(1)\nfn g() -> Result<u64, u64>:\n    v := f()?\n    return ok(v)\npub fn main() -> u64:\n    return 0'

# --- Implemented & verified unreachable statement rejections (G1 #1) ---
run_expect_fail "trailing_after_break" 81 $'pub fn main() -> u64:\n    while true:\n        break\n        println("dead")\n    return 0'
run_expect_fail "trailing_after_continue" 81 $'pub fn main() -> u64:\n    while true:\n        continue\n        println("dead")\n    return 0'
run_expect_fail "trailing_after_return" 81 $'pub fn main() -> u64:\n    return 0\n    println("dead")'

# --- Known divergences (G1 target = reject, current parser accepts) ---
run_divergence "reversed_bare_ident_a02" $'fn p(owner: u64, ticket: u64) -> u64:\n    return owner + ticket\npub fn main() -> u64:\n    owner := 1\n    ticket := 2\n    return p(ticket, owner)'

# --- Approved G1 targets (acceptance tests for next implementation phase) ---
run_target_pending "top_level_script_no_main" $'println("hello")'
run_target_pending "implicit_tail_expr_fn" $'fn add_one(v: u64) -> u64:\n    v + 1\npub fn main() -> u64:\n    println(add_one(1))\n    return 0'

rm -rf "$TMP_DIR"
echo "--- SUMMARY: verified=${pass} diverged=${diverged} target_pending=${pending} mismatch=${fail} ---"
[[ "$fail" -eq 0 ]]
