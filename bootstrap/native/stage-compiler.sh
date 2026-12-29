#!/bin/sh
# Both seed paths must compile the same module closure.
set -eu
src=$1
work=$2
for file in e2/selfhost/tokens e2/selfhost/diag e2/selfhost/consts e2/selfhost/lexer \
    typed_ir/rules typed_ir/diagnostics typed_ir/source_graph typed_ir/tac std/pace laras_native/laras_to_tac \
    laras_native/host_x64 laras_native/tac_x64 laras_native/native_image laras_native/native_cc
do
    cp -- "$src/$file.laras" "$work/"
done
