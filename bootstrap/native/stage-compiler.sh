#!/bin/sh
# Both seed paths must compile the same module closure.
set -eu
src=$1
work=$2
for file in frontend/tokens diagnostics/diag frontend/consts frontend/lexer \
    semantic/rules diagnostics/diagnostics semantic/source_graph ir/tac ir/tac_state ir/tac_collections ../library/alloc/pace ir/laras_to_tac \
    backend/host_x64 backend/tac_x64 backend/native_image driver/native_cc
do
    cp -- "$src/$file.laras" "$work/"
done
