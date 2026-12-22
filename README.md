# HOVA

HOVA is a small systems language and compiler for Linux x86-64. The 0.9
public alpha ships the Rust `hova` driver with the Linux sysroot sources.

- Language profile: `0.5` (baseline64, SysV ABI, `opt=none`), experimental.
- Status: **public alpha**, subset E1, **not independently qualified**.
- Production status: **HOLD**. Do not treat this alpha as a production
  compiler.
- Target: Linux x86-64 only, tested on Ubuntu 24.04 x86-64. Other
  distributions are not promised.

## Install (no Rust, no checkout)

The archive is a versioned prefix. Extract it under your own directory and put
its `bin` on `PATH` for the current shell.

```bash
set -eu
pkg=hova-0.9.0-alpha.1-linux-x86_64
url=https://github.com/dzul-x64/programming-language/releases/download/v0.9.0-alpha.1
curl -fL "$url/$pkg.tar.gz" -o "$pkg.tar.gz"
curl -fL "$url/$pkg.tar.gz.sha256" -o "$pkg.tar.gz.sha256"
sha256sum -c "$pkg.tar.gz.sha256"
mkdir -p "$HOME/.local/opt"
prefix="$HOME/.local/opt/$pkg"
mkdir "$prefix"
tar -xzf "$pkg.tar.gz" --strip-components=1 -C "$prefix"
export PATH="$prefix/bin:$PATH"
hova --version
```

If the download fails, the pre-release is not published yet or the tag moved;
stop instead of installing an unverified file.

The checksum proves the download matches the published file. It is not an
independent signature.

`export` only affects the current shell. To keep it, add
`export PATH="$prefix/bin:$PATH"` to your shell profile. To remove the
installation, delete only that version directory after reviewing its contents:

```bash
rm -rf "$HOME/.local/opt/hova-0.9.0-alpha.1-linux-x86_64"
```

Fish users: `set -gx PATH "$prefix/bin" $PATH` for the active session.

## Quickstart

```bash
hova --version
hova new hello
cd hello
hova check-project hova.mod
hova build-project hova.mod -o hello
./hello
```

`hova new` writes `hova.mod`, `src/app/main.hova` and `hova.lock` into a new
directory. The starter program writes `Hello, HOVA!` and one LF to stdout and
exits 0.

Edit `src/app/main.hova`. The byte array controls the message; for example
changing `33, 10` to `63, 10` changes `!` to `?`. Review the change, refresh the
lock, then check and build again:

```bash
hova lock hova.mod
hova check-project hova.mod
hova build-project hova.mod -o hello
./hello
```

A stale lock is rejected on purpose: `hova.lock` records the manifest, the
sources, the trusted sysroot, the compiler executable and `ld` that were
current when it was written. It approves *local* inputs; inspect what changed
before running `hova lock`. `check-project` and `build-project` never relock
silently.

`hova build-project` produces an ordinary static ELF you run directly. The
byte array is data, stdout receives it, and the exit code is `0` on success.

## Limits

- Profile 0.5 only: one executable module tree rooted at `src`, entry
  `app.main`, no dependencies, no native objects.
- `hova.lock` is local-machine evidence, not a portable signature.
- `ld` (GNU binutils) must be in `PATH` when linking.
- The sysroot is resolved from the installed prefix
  (`<prefix>/share/hova/sysroot/linux`) or an explicit `--sysroot DIR`.
- No package manager, registry, LSP, optimizer or telemetry in this alpha.
- The compiler is not independently qualified. Prefer trusted sources and
  keep your own backups.

## License

Apache License 2.0. Copyright 2026 Dzulkifli Anwar. See `LICENSE` and `NOTICE`.

