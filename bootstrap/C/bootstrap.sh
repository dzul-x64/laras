#!/usr/bin/env bash
# Cold/fast bootstrap launcher and full native installer entry-point.
# Usage:
#   bootstrap/C/bootstrap.sh [workdir]             # fast C seed (-O0, single native1)
#   bootstrap/C/bootstrap.sh --verify [workdir]    # full determinism (-O2, native1 == native2 + sample)
#   bootstrap/C/bootstrap.sh --install [dest]      # one-shot full laras-native + laras CLI (no E1)
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"

mode="fast"
if [ "$#" -ge 1 ]; then
    case "$1" in
        --verify)
            mode="verify"
            shift
            ;;
        --install)
            mode="install"
            shift
            ;;
    esac
fi

if [ "$mode" = "install" ]; then
    dest="${1:-$HOME/.local/opt/laras}"
    seed="${LARAS_SEED:-}"
    if [ -z "$seed" ] && command -v laras-native >/dev/null 2>&1; then
        seed="$(command -v laras-native)"
    fi
    if [ -z "$seed" ] || [ ! -x "$seed" ]; then
        echo "BOOTSTRAP_ERROR: --install requires a working laras-native seed (set LARAS_SEED or put laras-native on PATH); E1 fallback is disabled." >&2
        exit 2
    fi
    if [ -e "$dest" ]; then
        echo "BOOTSTRAP_ERROR: destination already exists: $dest" >&2
        exit 2
    fi
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    echo "seed=$seed"
    echo "dest=$dest"
    cd "$root"
    cp -- \
        tools/bootstrap/laras_bootstrap.laras \
        library/alloc/pace.laras \
        library/alloc/pace_coord.laras \
        library/alloc/owned.laras \
        library/alloc/gpmdi.laras \
        "$work/"
    "$seed" "$work/laras_bootstrap.laras" linux-x64 "$work/laras-bootstrap"
    "$work/laras-bootstrap" install "$seed" "$dest"
    exit 0
fi

# Auto-detect fastest compatible C compiler when CC is unset.
# snapshot.c requires GNU C11 builtins (__builtin_*_overflow, __builtin_trap)
# and 6-register inline syscall asm, which TinyCC 0.9.28rc does not support.
if [ -z "${CC:-}" ]; then
    for candidate in clang gcc cc; do
        if command -v "$candidate" >/dev/null 2>&1; then
            CC="$candidate"
            break
        fi
    done
fi
if [ -z "${CC:-}" ]; then
    echo "BOOTSTRAP_ERROR: no C compiler found (tried clang, gcc, cc)" >&2
    exit 1
fi

if [ "$mode" = "verify" ]; then
    CFLAGS="${LARAS_BOOT_CFLAGS:--std=gnu11 -O2}"
else
    CFLAGS="${LARAS_BOOT_CFLAGS:--std=gnu11 -O0}"
fi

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

# Validate the pinned snapshot pair before compiling the seed.
# shellcheck disable=SC2086
"$CC" $CFLAGS -o "$work/pair_verify" "$pair_c"
"$work/pair_verify" "$pin" "$snapshot" "$meta" \
    "$sysroot/linux.laras" "$source_file" || exit 1

echo "work=$work"
echo "cc=$CC"
echo "cflags=$CFLAGS"
echo "mode=$mode"

# 1. C seed from the canonical snapshot.
# shellcheck disable=SC2086
"$CC" $CFLAGS -o "$work/seed" "$snapshot"

# 2. Seed builds the native compiler (single generation).
"$work/seed" "$sysroot" build "$source_file" "$work/native1"

if [ "$mode" = "fast" ]; then
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$work/seed" "$work/native1"
    fi
    echo "C_BOOTSTRAP_FAST: PASS"
    exit 0
fi

# 3. Full --verify: rebuild native2 and require byte-identity.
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
