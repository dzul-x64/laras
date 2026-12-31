#!/bin/bash
# Offline disaster recovery only. Keep the C translator private and install
# the same native frontend as the seed-based path.
set -euo pipefail
[[ $# == 1 ]] || { echo "usage: $0 NEW_DIRECTORY" >&2; exit 2; }
[[ $(uname -sm) == 'Linux x86_64' && ! -e $1 && ! -L $1 ]] || exit 2
base=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd -P)
src=$base/../../compiler
work=$(mktemp -d)
work=$(realpath -- "$work")
trap 'rm -rf -- "$work"' EXIT
trap 'exit 1' HUP INT TERM
unset LARAS_E2 LARAS_SYSROOT
export CC=gcc
t_stage=$(date +%s%3N)
bash "$base/../C/bootstrap.sh" "$work/seed"
echo "TIMING: c_bootstrap_ms=$(( $(date +%s%3N) - t_stage ))"
mkdir "$work/self" "$work/frontend"
t_stage=$(date +%s%3N)
"$work/seed/native2" "$src/sysroot/linux" build "$src/e2/main.laras" "$work/g0"
cp "$src"/e2/selfhost/*.laras "$src/frontend/tokens.laras" "$src/frontend/consts.laras" "$src/frontend/lexer.laras" "$src/diagnostics/diag.laras" "$src/semantic/rules.laras" "$work/self/"
cp "$src/ir/tac.laras" "$src/ir/tac_state.laras" "$src/ir/tac_collections.laras" "$src/semantic/source_graph.laras" "$src/ir/laras_to_tac.laras" "$work/self/"
gcc -O1 -c "$src/laras_cli/laras_host.c" -o "$work/host.o"
(
    cd "$work/self"
    cp main.laras input.laras
    ../g0 emit-c seed.laras g1.c
    gcc -std=c11 -O1 g1.c -o g1
    for i in 1 2; do
        "./g$i"
        next=$((i+1))
        mv output.c "g$next.c"
        gcc -std=c11 -O1 -x c - -x none "$work/host.o" <"g$next.c" -o "g$next"
    done
    cmp g2.c g3.c
    cmp g2 g3
)
echo "TIMING: e2_selfhost_ms=$(( $(date +%s%3N) - t_stage ))"
t_stage=$(date +%s%3N)
sh "$base/stage-compiler.sh" "$src" "$work/frontend"
(
    cd "$work/frontend"
    ../self/g3 emit-c native_cc.laras frontend.c
    gcc -std=c11 -O1 frontend.c "$work/host.o" -o ../seed-native
)
echo "TIMING: seed_native_ms=$(( $(date +%s%3N) - t_stage ))"
t_stage=$(date +%s%3N)
"$base/install-linux.sh" "$work/seed-native" "$1"
echo "TIMING: install_linux_ms=$(( $(date +%s%3N) - t_stage ))"
