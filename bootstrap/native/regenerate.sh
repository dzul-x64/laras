#!/bin/sh
# Regenerate the Linux compiler from a trusted Laras executable. Build in a
# private module directory so unrelated files cannot shadow imports.
# Use --fast only for local development iteration (single g1 build, skips g2/g3 check).
set -eu
fast_mode=0
if [ "${1:-}" = "--fast" ]; then
    fast_mode=1
    shift
fi
[ "$#" = 2 ] || { echo "usage: $0 [--fast] SEED NEW_EXECUTABLE" >&2; exit 2; }
case "$1" in
    /*) seed=$1 ;;
    *) seed=$PWD/$1 ;;
esac
[ -f "$seed" ] && [ -x "$seed" ] || exit 2
out=$2
[ ! -e "$out" ] && [ ! -L "$out" ] || exit 2
src=$(CDPATH='' cd -- "$(dirname -- "$0")/../../compiler" && pwd -P)
work=$(mktemp -d -- "$(dirname -- "$out")/.laras.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM
sh "$src/../bootstrap/native/stage-compiler.sh" "$src" "$work"
(
    cd -- "$work"
    PATH=/nonexistent
    export PATH
    "$seed" native_cc.laras linux-x64 g1
    if [ "$fast_mode" = 0 ]; then
        ./g1 native_cc.laras linux-x64 g2
        ./g2 native_cc.laras linux-x64 g3
    fi
)
if [ "$fast_mode" = 1 ]; then
    ln -T -- "$work/g1" "$out"
else
    cmp -- "$work/g2" "$work/g3"
    # Exclusive publication on the same filesystem, including under races.
    ln -T -- "$work/g3" "$out"
fi
