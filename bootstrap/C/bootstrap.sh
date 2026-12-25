#!/usr/bin/env bash
# Offline C bootstrap acceptance for the E1 compiler snapshot.
#
# Uses only a C compiler and coreutils. Never invokes Rust, Cargo, Git or a
# previously built Laras binary.
#
#   bootstrap/C/bootstrap.sh [workdir]
#
# With no workdir a fresh temporary directory is used. Exit code 0 means:
#   1. snapshot.c compiled to a C seed,
#   2. the seed built the native compiler from the E1 source,
#   3. the native compiler rebuilt itself and both binaries are identical,
#   4. the product flow (new/check/build/run) works from the rebuilt compiler.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
CC="${CC:-cc}"

if [ "$#" -ge 1 ]; then
    work="$1"
    mkdir -p "$work"
else
    work="$(mktemp -d)"
fi
work="$(cd "$work" && pwd)"

sysroot="$root/compiler/sysroot/linux"
source_file="$root/bootstrap/E1/src/app/main.laras"
snapshot="$here/snapshot.c"
meta="$here/snapshot.c.meta.json"

pair_c="$here/pair_verify.c"
pin="$here/pair_pin.txt"

test -f "$snapshot" || { echo "missing $snapshot" >&2; exit 1; }
test -f "$meta" || { echo "missing $meta" >&2; exit 1; }
test -f "$pair_c" || { echo "missing $pair_c" >&2; exit 1; }
test -f "$pin" || { echo "missing $pin" >&2; exit 1; }
test -d "$sysroot" || { echo "missing $sysroot" >&2; exit 1; }
test -f "$source_file" || { echo "missing $source_file" >&2; exit 1; }

# Strict pre-seed pair check (R03): a dedicated C11 validator compiled by
# the host toolchain checks the pinned revision before opening the C output,
# strict unique-key JSON structure/types, actual input bytes and digest, and
# the exact C bytes to be compiled. No seed binary or cache is trusted.
"$CC" -std=gnu11 -O2 -o "$work/pair_verify" "$pair_c"
"$work/pair_verify" "$pin" "$snapshot" "$meta" \
    "$sysroot/linux.laras" "$source_file" || exit 1

# The shipped v0.13 seed has SRC_CAP=131072 baked in. The current
# source exceeds it, so the seed alone cannot build step 2; a bridge
# compiler (SRC_CAP=262144) built from the bridge revision must build
# native1 first (see "Regeneration" in bootstrap/C/README.md). Fail
# loudly here instead of with the seed's opaque read-cap error.
src_bytes="$(wc -c < "$source_file")"
if [ "$src_bytes" -gt 131072 ]; then
    echo "source is $src_bytes bytes, above the shipped seed SRC_CAP=131072" >&2
    echo "build the bridge compiler first (see Regeneration in bootstrap/C/README.md)" >&2
    exit 1
fi

echo "work=$work"
echo "cc=$CC"

# 1. C seed from the canonical snapshot.
"$CC" -std=gnu11 -O2 -o "$work/seed" "$snapshot"

# 2. Seed builds the native compiler.
"$work/seed" "$sysroot" build "$source_file" "$work/native1"

# 3. The native compiler rebuilds itself; the successor must be identical.
"$work/native1" "$sysroot" build "$source_file" "$work/native2"
cmp "$work/native1" "$work/native2"

# 4. Product flow from the rebuilt compiler.
"$work/native2" "$sysroot" new "$work/app"
"$work/native2" "$sysroot" check "$work/app/src/app/main.laras"
"$work/native2" "$sysroot" build "$work/app/src/app/main.laras" "$work/app/built"
out="$("$work/native2" "$sysroot" run "$work/app/src/app/main.laras" "$work/app/ran")"
test "$out" = "Hello, LARAS!"

if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$work/seed" "$work/native1" "$work/native2"
fi
echo "C_BOOTSTRAP: PASS"
