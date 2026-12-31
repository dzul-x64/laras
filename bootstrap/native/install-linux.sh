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
dest_parent=$(dirname -- "$dest")
mkdir -p -- "$dest_parent"
work=$(mktemp -d -- "$dest_parent/.laras-install.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM
mkdir -- "$work/bin" "$work/src" "$work/bin/lib"
# Public std modules; tls remains optional per docs/B08_FEATURE_STATUS.md.
repo_root=$base/../..
cp -- "$repo_root/library/core/core.laras" "$work/bin/lib/"
cp -- "$repo_root/library/alloc/pace.laras" "$repo_root/library/alloc/pace_coord.laras" "$repo_root/library/alloc/owned.laras" "$repo_root/library/alloc/gpmdi.laras" "$work/bin/lib/"
for module in a11y archive array btree_store business char cmp codec_gfx collections compress conc config convert csv data db_engine dbguard decimal deployplan dispatch distguard docnode eco_engine ecogate embguard encoding error ffi fmt hash http i18n interop json lockcheck math media_gfx_engine mediacut mem ml money net net_auth net_engine num numeric observe os os_engine osguard path pkg plugin profile proofstate random reactive regex replayhist rtguard sci_engine searchguard security serde simckpt simd slice spatial sql str sync target_engine taskguard tcp thread tls_handshake transport udp url units versioning wal wasm windowguard witness workflow
do
    cp -- "$repo_root/library/std/$module.laras" "$work/bin/lib/"
done
"$base/regenerate.sh" "$1" "$work/bin/laras-native"
cp -- "$source_tree/driver/laras.laras" "$source_tree/driver/policy_check.laras" "$repo_root/tools/lsp/editor.laras" "$repo_root/tools/lsp/lsp_lint.laras" "$repo_root/tools/lsp/lsp_semantic.laras" "$repo_root/tools/lsp/lsp_alloc.laras" "$repo_root/tools/lsp/lsp_d22.laras" "$work/src/"
cp -- "$source_tree/std/iter_verify.laras" "$work/src/"
cp -- "$repo_root/tools/lsp/main.laras" "$work/src/server.laras"
for module in ../library/std/url ../library/alloc/pace frontend/tokens frontend/consts diagnostics/diag \
    frontend/lexer semantic/rules diagnostics/diagnostics semantic/source_graph ir/tac ir/tac_state ir/tac_collections ir/laras_to_tac \
    backend/tac_c11 backend/tac_wasm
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
