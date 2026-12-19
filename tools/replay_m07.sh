#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export ELAN_HOME="${ELAN_HOME:-/home/da578/.cache/m00/elan-home}"
export PATH="$ELAN_HOME/bin:$PATH"

echo "== [1/4] Lean PO-09 Link proofs and hygiene scan"
lake --dir "$ROOT/formal" build Link

if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' \
  "$ROOT/formal/Link" "$ROOT/formal/Link.lean"; then
  echo "ERROR: forbidden Lean construct found"
  exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/4] Rust link tests, release build and dependency check"
(cd "$ROOT/compiler" && cargo test --quiet && cargo build --release --quiet)
EXT_DEPS="$(cd "$ROOT/compiler" && cargo tree --prefix none --edges normal | grep -vE '^$|^hova-(frontend|semantic|sir|mir|regalloc|encode|link|abi|memory|unsafe-check|opt|ext|cli)\b' || true)"
if [[ -n "$EXT_DEPS" ]]; then
  echo "ERROR: unexpected external Cargo dependencies:"
  echo "$EXT_DEPS"
  exit 1
fi
echo "rust_external_deps=0"

echo "== [3/4] Link emitted .o with pinned ld and validate executable"
LD_VER="$(ld --version | head -n 1)"
echo "pinned_linker=$LD_VER"
TMPD="$(mktemp -d /tmp/m07-replay.XXXXXX)"
trap 'rm -rf "$TMPD"' EXIT
RUST_BIN="$ROOT/compiler/target/release/hova"
OBJ="$TMPD/checked_add_u8.o"
EXE="$TMPD/checked_add_u8"
"$RUST_BIN" emit-obj "$OBJ"
ld -m elf_x86_64 -nostdlib -e checked_add_u8 -o "$EXE" "$OBJ"
"$RUST_BIN" verify-exec "$EXE"
EXE_SHA="$(sha256sum "$EXE" | awk '{print $1}')"
echo "validated_exec_sha256=$EXE_SHA"

echo "== [4/4] Real file-level tamper rejection controls"
python3 - "$EXE" "$TMPD" <<'PY'
import struct, sys
exe_path, tmpd = sys.argv[1], sys.argv[2]
data = bytearray(open(exe_path, "rb").read())
e_entry = struct.unpack_from("<Q", data, 24)[0]
e_phoff = struct.unpack_from("<Q", data, 32)[0]
e_phnum = struct.unpack_from("<H", data, 56)[0]

entry_off = None
exec_ph_off = None
for i in range(e_phnum):
    base = e_phoff + i * 56
    p_type, p_flags = struct.unpack_from("<II", data, base)
    p_offset, p_vaddr, _, p_filesz, _ = struct.unpack_from("<QQQQQ", data, base + 8)
    if p_type == 1 and (p_flags & 1) and p_vaddr <= e_entry < p_vaddr + p_filesz:
        entry_off = p_offset + (e_entry - p_vaddr)
        exec_ph_off = base
        break

assert entry_off is not None and exec_ph_off is not None

# Tamper 1: flip 1 byte in code at e_entry
t1 = bytearray(data)
t1[entry_off + 2] ^= 0x02
open(f"{tmpd}/t1_flip", "wb").write(t1)

# Tamper 2: mark executable PT_LOAD as RWX (PF_R | PF_W | PF_X = 7)
t2 = bytearray(data)
struct.pack_into("<I", t2, exec_ph_off + 4, 7)
open(f"{tmpd}/t2_rwx", "wb").write(t2)

# Tamper 3: shift e_entry to unmapped address
t3 = bytearray(data)
struct.pack_into("<Q", t3, 24, 0xDEADBEEF)
open(f"{tmpd}/t3_entry", "wb").write(t3)
PY

for pair in "t1_flip:CodeMismatch" "t2_rwx:WritableExecutable" "t3_entry:EntryNotExecutable"; do
  name="${pair%%:*}"
  want="${pair##*:}"
  set +e
  out="$("$RUST_BIN" verify-exec "$TMPD/$name")"
  rc=$?
  set -e
  if [[ "$rc" -eq 0 ]] || ! echo "$out" | grep -q "$want"; then
    echo "ERROR: tamper $name not rejected with $want (rc=$rc out=$out)"
    exit 1
  fi
  echo "PASS tamper $name -> $out"
done

echo "M07 replay OK (exec_verified=true tampers_rejected=3)"
