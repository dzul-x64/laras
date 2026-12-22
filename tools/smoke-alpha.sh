#!/usr/bin/env bash
# Trusted release archive only. Run in an isolated throwaway user environment.
set -euo pipefail
pkg=laras-0.9.0-alpha.1-linux-x86_64
archive=$(realpath -- "${1:?supply the tar.gz path}")
[[ ${archive##*/} == "$pkg.tar.gz" ]]
cd "$(dirname "$archive")"
sha256sum "$pkg.tar.gz" | cmp - "$pkg.tar.gz.sha256"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export HOME="$tmp/home"
prefix="$HOME/path with spaces/$pkg"
mkdir -p "$prefix" "$tmp/projects"
touch "$HOME/keep"
tar -xzf "$archive" --strip-components=1 -C "$prefix"
export PATH="$prefix/bin:/usr/bin:/bin"
cd "$tmp/projects"
[[ $(command -v laras) == "$prefix/bin/laras" ]]
laras --version > version
[[ $(head -n1 version) == 'laras 0.9.0-alpha.1' ]]
laras --help > help
grep -Fq build-project help
laras new hello
cd hello
src=src/app/main.laras
test -s "$src"
test -s laras.lock
check_program() {
  laras check-project laras.mod
  laras build-project laras.mod -o "$1"
  test -x "$1"
  LC_ALL=C readelf -h "$1" > header
  grep -q ELF64 header
  grep -q 'X86-64' header
  "./$1" > actual 2> errors
  test ! -s errors
  printf '%s\n' "$2" | cmp - actual
}
check_program hello 'Hello, LARAS!'
sed -i 's/33, 10/63, 10/' "$src"
grep -q '63, 10' "$src"
if laras build-project laras.mod -o stale > diag 2>&1; then exit 1; fi
grep -iq lock diag
test ! -e stale
laras lock laras.mod
check_program changed 'Hello, LARAS?'
cp "$src" "$tmp/saved"
cp laras.lock "$tmp/lock"
printf '\n???\n' >> "$src"
if laras lock laras.mod > diag 2>&1; then
  if laras build-project laras.mod -o broken > diag 2>&1; then exit 1; fi
else
  cmp laras.lock "$tmp/lock"
fi
test -s diag
cat diag
if grep -Eiq 'panicked|segmentation fault' diag; then exit 1; fi
test ! -e broken
cp "$tmp/saved" "$src"
laras lock laras.mod
check_program restored 'Hello, LARAS?'
rm -rf -- "$prefix"
test ! -e "$prefix"
test -f "$HOME/keep"
test -s "$src"
echo 'Local archive smoke completed. Inspect the source diagnostic above.'
