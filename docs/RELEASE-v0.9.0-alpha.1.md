# LARAS v0.9.0-alpha.1

First public alpha of the LARAS 0.9 driver: install from a versioned archive,
create a project, compile and run it without a checkout or Rust.

## Assets

- `laras-0.9.0-alpha.1-linux-x86_64.tar.gz`
- `laras-0.9.0-alpha.1-linux-x86_64.tar.gz.sha256`

## Quickstart

```bash
set -eu
pkg=laras-0.9.0-alpha.1-linux-x86_64
url=https://github.com/dzul-x64/programming-language/releases/download/v0.9.0-alpha.1
curl -fL "$url/$pkg.tar.gz" -o "$pkg.tar.gz"
curl -fL "$url/$pkg.tar.gz.sha256" -o "$pkg.tar.gz.sha256"
sha256sum -c "$pkg.tar.gz.sha256"
mkdir -p "$HOME/.local/opt"
prefix="$HOME/.local/opt/$pkg"
mkdir "$prefix"
tar -xzf "$pkg.tar.gz" --strip-components=1 -C "$prefix"
export PATH="$prefix/bin:$PATH"
laras --version
laras new hello
cd hello
laras check-project laras.mod
laras build-project laras.mod -o hello
./hello
```

Expected output: `Hello, LARAS!` and exit code 0.

## What this alpha is

- Linux x86-64, baseline64, SysV ABI, language profile 0.5, experimental.
- Rust `laras` driver plus the Linux sysroot sources; no Rust or Cargo needed
  to use it.
- `laras new`, `laras lock`, `laras check-project`, `laras build-project`, plus
  the existing developer commands.
- Tested on Ubuntu 24.04 x86-64. Other distributions are not promised.
- GNU `ld` must be available in `PATH` when linking.

## What it is not

- Not independently qualified. The v0.8 qualification remains BLOCKED and
  production remains on HOLD.
- Not a complete implementation of the LARAS language; it is the E1 subset.
- No package manager, registry, LSP, optimizer, telemetry or auto-update.

The checksum verifies download integrity. It is not an independent signature.

## License

Apache License 2.0. Copyright 2026 Dzulkifli Anwar.
