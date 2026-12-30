#!/bin/sh
# Install a regenerated Linux x64 toolchain into a new directory. A private
# build tree isolates local imports. The final rename publishes all three tools.
set -eu
[ "$#" = 2 ] || { echo "usage: $0 TRUSTED_NATIVE_SEED NEW_DIRECTORY" >&2; exit 2; }
[ "$(uname -sm)" = "Linux x86_64" ] || exit 2
base=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)
source_tree=$base/../../compiler
dest=$2
[ ! -e "$dest" ] && [ ! -L "$dest" ] || exit 2
work=$(mktemp -d -- "$(dirname -- "$dest")/.laras-install.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM
mkdir -- "$work/bin" "$work/src" "$work/bin/lib"
# Public std modules; tls remains optional per docs/B08_FEATURE_STATUS.md.
for module in a11y archive array business char cmp collections compress conc config convert core csv data dbguard decimal deployplan dispatch distguard docnode ecogate embguard encoding error ffi fmt hash http i18n interop json lockcheck math mem mediacut ml money net num numeric observe os osguard owned pace pace_coord path pkg plugin profile proofstate random reactive regex replayhist rtguard searchguard security serde simckpt simd slice spatial sql str sync taskguard tcp thread transport udp url units versioning wasm windowguard witness workflow
do
    cp -- "$source_tree/std/$module.laras" "$work/bin/lib/"
done
"$base/regenerate.sh" "$1" "$work/bin/laras-native"
cp -- "$source_tree/laras_cli/laras.laras" "$source_tree/laras_lsp/editor.laras" "$work/src/"
cp -- "$source_tree/std/iter_verify.laras" "$work/src/"
cp -- "$source_tree/laras_lsp/main.laras" "$work/src/server.laras"
for module in std/url std/pace frontend/tokens frontend/consts diagnostics/diag \
    frontend/lexer semantic/rules diagnostics/diagnostics semantic/source_graph ir/tac ir/laras_to_tac
do
    cp -- "$source_tree/$module.laras" "$work/src/"
done
(
    cd -- "$work/src"
    PATH=/nonexistent
    export PATH
    ../bin/laras-native laras.laras linux-x64 ../bin/laras
    ../bin/laras-native server.laras linux-x64 ../bin/laras-lsp
    ../bin/laras verify lsp ../bin/laras-lsp
    ../bin/laras build iter_verify.laras iterator
    observed=$(./iterator)
    expected=$(printf '%s\n' 1 2 12 3 4 14 1 2 1 11 12 13 14)
    [ "$observed" = "$expected" ]
    ../bin/laras new 'smoke project'
    printf '%s\n' 'use:' '    core' 'pub fn main() -> u64:' '    return core.sat_add_u8(40 as u8, 2 as u8)' >'smoke project/library.laras'
    ../bin/laras build 'smoke project/library.laras' library
    rc=0
    ./library || rc=$?
    [ "$rc" -eq 42 ]
    ../bin/laras check 'smoke project'
    ../bin/laras build 'smoke project' smoke
    [ "$(./smoke)" = 'Hello, Laras!' ]
)
mv -nT -- "$work/bin" "$dest"
[ ! -e "$work/bin" ]
