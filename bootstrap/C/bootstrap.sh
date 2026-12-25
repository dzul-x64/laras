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
meta="$here/snapshot.meta.json"

test -f "$snapshot" || { echo "missing $snapshot" >&2; exit 1; }
test -f "$meta" || { echo "missing $meta" >&2; exit 1; }
test -d "$sysroot" || { echo "missing $sysroot" >&2; exit 1; }
test -f "$source_file" || { echo "missing $source_file" >&2; exit 1; }

# Pair consistency (R03): never consume a mixed snapshot/meta pair.
# Newer meta carries output.sha256 (checked against the actual
# snapshot bytes); the shipped v0.13 pair has no output field, so
# its header revision/digest are checked against the meta instead.
if grep -q '"output"' "$meta"; then
    want="$(sed -n 's/.*"sha256": *"\([0-9a-f]*\)".*/\1/p' "$meta" | tail -n 1)"
    have="$(sha256sum "$snapshot" | awk '{print $1}')"
    if [ -z "$want" ] || [ "$want" != "$have" ]; then
        echo "PAIR: FAIL snapshot/meta pair mismatch (output sha256)" >&2
        exit 1
    fi
else
    rev="$(sed -n 's/.*"source_revision": *"\([^"]*\)".*/\1/p' "$meta")"
    dig="$(sed -n 's/.*"input_digest": *"\([^"]*\)".*/\1/p' "$meta")"
    pair_ok=1
    grep -q "source-revision: $rev" "$snapshot" || pair_ok=0
    grep -q "input-digest: sha256:$dig" "$snapshot" || pair_ok=0
    if [ "$pair_ok" -ne 1 ]; then
        echo "PAIR: FAIL snapshot/meta pair mismatch (header vs meta)" >&2
        exit 1
    fi
fi
echo "PAIR: PASS snapshot/meta consistent"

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
