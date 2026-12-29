#!/bin/sh
# Regenerate the Linux compiler from a trusted Laras executable. Build in a
# private module directory so unrelated files cannot shadow imports.
set -eu
[ "$#" = 2 ] || { echo "usage: $0 SEED NEW_EXECUTABLE" >&2; exit 2; }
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
    ./g1 native_cc.laras linux-x64 g2
    ./g2 native_cc.laras linux-x64 g3
)
cmp -- "$work/g2" "$work/g3"
# Exclusive publication on the same filesystem, including under races.
ln -T -- "$work/g3" "$out"
