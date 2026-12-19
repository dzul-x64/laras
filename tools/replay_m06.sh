#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
export ELAN_HOME="${ELAN_HOME:-/home/da578/.cache/m00/elan-home}"
export PATH="$ELAN_HOME/bin:$PATH"

echo "== [1/4] Lean PO-07-08 Encode proofs and hygiene scan"
lake --dir "$ROOT/formal" build Encode

if grep -rnE '\b(sorry|admit|axiom|partial|unsafe|native_decide)\b' \
  "$ROOT/formal/Encode" "$ROOT/formal/Encode.lean"; then
  echo "ERROR: forbidden Lean construct found"
  exit 1
fi
echo "lean_hygiene=OK"

echo "== [2/4] Rust encode tests, release build and dependency check"
(cd "$ROOT/compiler" && cargo test --quiet && cargo build --release --quiet)
EXT_DEPS="$(cd "$ROOT/compiler" && cargo tree --prefix none --edges normal | grep -vE '^$|^hova-(frontend|semantic|sir|mir|regalloc|encode|link|abi|memory|unsafe-check|opt|ext|cli)\b' || true)"
if [[ -n "$EXT_DEPS" ]]; then
  echo "ERROR: unexpected external Cargo dependencies:"
  echo "$EXT_DEPS"
  exit 1
fi
echo "rust_external_deps=0"

echo "== [3/4] Emit ELF64 .o and verify with objdump"
TMPD="$(mktemp -d /tmp/m06-replay.XXXXXX)"
trap 'rm -rf "$TMPD"' EXIT
RUST_BIN="$ROOT/compiler/target/release/hova"
OBJ="$TMPD/checked_add_u8.o"
"$RUST_BIN" emit-obj "$OBJ"

DISASM="$(objdump -d -M intel "$OBJ")"
echo "$DISASM"
for pat in "add    al,cl" "jb" "ret" "ud2" "mov    rax,0x2a" "add    r15,r8"; do
  if ! echo "$DISASM" | grep -q "$pat"; then
    echo "ERROR: objdump missing expected pattern: $pat"
    exit 1
  fi
done
echo "objdump_check=OK"

echo "== [4/4] Byte-for-byte cross-check against nasm -f bin"
cat > "$TMPD/ref.asm" <<'EOF'
BITS 64
add al, cl
jc .trap
ret
.trap:
ud2
mov rax, dword 42
add r15, r8
ret
EOF
nasm -f bin "$TMPD/ref.asm" -o "$TMPD/ref.bin"
objcopy -O binary --only-section=.text "$OBJ" "$TMPD/got.bin"
cmp "$TMPD/ref.bin" "$TMPD/got.bin"
BYTES="$(wc -c < "$TMPD/got.bin" | tr -d ' ')"
echo "nasm_byte_match=OK (text_bytes=$BYTES)"
echo "M06 replay OK (obj_verified=true nasm_match=true)"
