#!/usr/bin/env bash
# Assemble a self-hosted Laras product prefix: the Laras-built driver plus
# the trusted Linux sysroot, in the layout the Rust CLI already expects
# (<prefix>/bin/laras and <prefix>/share/laras/sysroot/linux).
#
# usage: tools/package-selfhosted.sh <driver-binary> <out-dir>
set -euo pipefail
driver="${1:?usage: tools/package-selfhosted.sh <driver-binary> <out-dir>}"
out="${2:?usage: tools/package-selfhosted.sh <driver-binary> <out-dir>}"
root="$(cd "$(dirname "$0")/.." && pwd)"
test -x "$driver"
if [ -e "$out" ]; then
    echo "error: '$out' already exists" >&2
    exit 1
fi
mkdir -p "$out/bin" "$out/share/laras/sysroot"
cp "$driver" "$out/bin/laras"
cp -R "$root/compiler/sysroot/linux" "$out/share/laras/sysroot/linux"
printf 'self-hosted Laras driver\nsysroot: share/laras/sysroot/linux\n' >"$out/VERSION.txt"
printf 'PACKAGED %s\n' "$out"
