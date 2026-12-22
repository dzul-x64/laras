#!/usr/bin/env bash
# Build the public alpha archive from an already-built release binary.
# Usage: tools/package-alpha.sh <laras-binary> <sysroot-linux-dir> <out-dir> [commit-sha]
# No file is rebuilt here: the binary and sysroot come from the same checkout.
set -euo pipefail

bin=${1:?supply the release laras binary}
sysroot=${2:?supply compiler/sysroot/linux}
out=${3:?supply the asset output directory}
commit=${4:-unknown}
pkg=laras-0.9.0-alpha.1-linux-x86_64
root=$(cd "$(dirname "$0")/.." && pwd)

[[ -x $bin ]] || { echo "not executable: $bin" >&2; exit 1; }
[[ -d $sysroot ]] || { echo "not a sysroot dir: $sysroot" >&2; exit 1; }
mkdir -p "$out"
out=$(cd "$out" && pwd)

stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
dest=$stage/$pkg
mkdir -p "$dest/bin" "$dest/share/laras/sysroot"
install -m 0755 "$bin" "$dest/bin/laras"
cp -a "$sysroot" "$dest/share/laras/sysroot/linux"

{
  printf '# LARAS %s\n\n' "$pkg"
  printf -- '- Version: `laras 0.9.0-alpha.1` (public alpha)\n'
  printf -- '- Target: Linux x86-64, baseline64, SysV ABI (profile 0.5)\n'
  printf -- '- Built from commit: `%s`\n' "$commit"
  printf -- '- Sysroot: `share/laras/sysroot/linux` (Linux library sources)\n'
  printf -- '- Language status: experimental, subset E1; not independently qualified\n'
  printf -- '- Production status: HOLD\n\n'
  printf 'Run `laras --help`. The compiler needs GNU ld in PATH when it links\n'
  printf 'projects. The archive is a versioned prefix: remove only its directory.\n'
} > "$dest/VERSION.md"

if [[ -f $root/README.md ]]; then
  cp "$root/README.md" "$dest/README.md"
fi
license=
for cand in LICENSE LICENSE.md COPYING; do
  if [[ -f $root/$cand ]]; then license=$root/$cand; break; fi
done
if [[ -n $license ]]; then
  cp "$license" "$dest/${license##*/}"
else
  cat > "$dest/DISTRIBUTION-NOTICE" <<'EOF'
No license is declared in the LARAS source repository. This archive is for
evaluation only; redistribution terms must be set by the copyright owner
before any public release.
EOF
fi
if [[ -f $root/NOTICE ]]; then
  cp "$root/NOTICE" "$dest/NOTICE"
fi

tar -C "$stage" -czf "$out/$pkg.tar.gz" "$pkg"
( cd "$out" && sha256sum "$pkg.tar.gz" > "$pkg.tar.gz.sha256" )

# Refuse traversal, absolute paths, links and special files in the archive.
tar -tvzf "$out/$pkg.tar.gz" | while read -r mode _ _ _ _ name _; do
  case $mode in
    -*|d*) ;;
    *) echo "archive member is not a regular file or directory: $name" >&2; exit 1 ;;
  esac
  case $name in
    /*|*..*) echo "unsafe archive member: $name" >&2; exit 1 ;;
    "$pkg"|"$pkg"/*) ;;
    *) echo "member outside $pkg: $name" >&2; exit 1 ;;
  esac
done
tar -tzf "$out/$pkg.tar.gz" | grep -qx "$pkg/bin/laras"
tar -tzf "$out/$pkg.tar.gz" | grep -q "^$pkg/share/laras/sysroot/linux/"
echo "PACKAGED $out/$pkg.tar.gz"
cat "$out/$pkg.tar.gz.sha256"
