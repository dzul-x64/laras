#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export ELAN_HOME="${ELAN_HOME:-/home/da578/.cache/m00/elan-home}"
export PATH="$ELAN_HOME/bin:$PATH"

echo "== [1/4] Lean PO-10 Compose end-to-end proof and hygiene scan"
lake --dir "$ROOT/formal" build Compose

if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' \
  "$ROOT/formal/Compose" "$ROOT/formal/Compose.lean"; then
  echo "ERROR: forbidden Lean construct found"
  exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/4] Rust workspace tests, release build and zero-dependency check"
(cd "$ROOT/compiler" && cargo test --quiet && cargo build --release --quiet)
EXT_DEPS="$(cd "$ROOT/compiler" && cargo tree --prefix none --edges normal | grep -vE '^$|^hova-(frontend|semantic|sir|mir|regalloc|encode|link|abi|memory|unsafe-check|opt|ext|cli)\b' || true)"
if [[ -n "$EXT_DEPS" ]]; then
  echo "ERROR: unexpected external Cargo dependencies:"
  echo "$EXT_DEPS"
  exit 1
fi
echo "rust_external_deps=0"

echo "== [3/4] Integer, branch, and loop vertical-slice replay (normal + trap)"
RUST_BIN="$ROOT/compiler/target/release/hova"
F_INT="$ROOT/tests/m02/helium_fixtures/positive/01_checked_and_wrapping.hova"
F_LOOP="$ROOT/tests/m02/helium_fixtures/positive/06_control_flow_and_loops.hova"

out_ok="$("$RUST_BIN" eval-mir "$F_INT" checked_add_u8 120 5)"
out_trap="$("$RUST_BIN" eval-mir "$F_INT" checked_add_u8 255 1)"
if [[ "$out_ok" != "VAL 125" && "$out_ok" != "VAL u8 125" && "$out_ok" != "VAL i64 125" ]]; then
  echo "ERROR: unexpected normal checked_add_u8 result: $out_ok"
  exit 1
fi
if [[ "$out_trap" != "TRAP OVERFLOW" ]]; then
  echo "ERROR: unexpected trap checked_add_u8 result: $out_trap"
  exit 1
fi
out_loop="$("$RUST_BIN" eval-mir "$F_LOOP" sum_to 5)"
if [[ "$out_loop" != "VAL 15" ]]; then
  echo "ERROR: unexpected loop sum_to 5 result: $out_loop"
  exit 1
fi
echo "slice_normal=$out_ok slice_trap=$out_trap slice_loop=$out_loop"

echo "== [4/4] Emit, link with pinned ld, verify executable and bind certificate digest"
TMPD="$(mktemp -d /tmp/m08-replay.XXXXXX)"
trap 'rm -rf "$TMPD"' EXIT
OBJ="$TMPD/checked_add_u8.o"
EXE="$TMPD/checked_add_u8"
"$RUST_BIN" emit-obj "$OBJ"
ld -m elf_x86_64 -nostdlib -e checked_add_u8 -o "$EXE" "$OBJ"
"$RUST_BIN" verify-exec "$EXE"

OBJ_SHA="$(sha256sum "$OBJ" | awk '{print $1}')"
EXE_SHA="$(sha256sum "$EXE" | awk '{print $1}')"
LD_VER="$(ld --version | head -n 1)"
echo "cert_target=x86_64-unknown-linux-gnu profile=baseline64"
echo "cert_linker=$LD_VER"
echo "cert_obj_sha256=$OBJ_SHA"
echo "cert_exe_sha256=$EXE_SHA"

echo "== [5/5] Execute real linked ELF64 binaries on Linux host (normal + SIGILL trap)"
OBJ_OK="$TMPD/run_ok.o"
EXE_OK="$TMPD/run_ok"
"$RUST_BIN" emit-runnable "$OBJ_OK" 120 5
ld -m elf_x86_64 -nostdlib -e _start -o "$EXE_OK" "$OBJ_OK"
"$RUST_BIN" verify-runnable "$EXE_OK" 120 5
set +e
"$EXE_OK"
rc_ok=$?
set -e
if [[ "$rc_ok" -ne 125 ]]; then
  echo "ERROR: expected exit code 125 from linked binary (120+5), got $rc_ok"
  exit 1
fi
echo "PASS host_exec_normal (120+5 -> exit=$rc_ok)"

OBJ_TR="$TMPD/run_trap.o"
EXE_TR="$TMPD/run_trap"
"$RUST_BIN" emit-runnable "$OBJ_TR" 255 1
ld -m elf_x86_64 -nostdlib -e _start -o "$EXE_TR" "$OBJ_TR"
"$RUST_BIN" verify-runnable "$EXE_TR" 255 1
set +e
"$EXE_TR" 2>/dev/null
rc_tr=$?
set -e
if [[ "$rc_tr" -ne 132 ]]; then
  echo "ERROR: expected SIGILL (132) from linked binary (255+1 -> ud2), got $rc_tr"
  exit 1
fi
echo "PASS host_exec_trap (255+1 -> ud2 SIGILL exit=$rc_tr)"

echo "M08 replay OK (po10_composed=true slice_normal_and_trap=OK host_exec=OK)"
