# LARAS

LARAS is a small systems language and compiler for Linux x86-64. The 0.9
public alpha ships the Rust `laras` driver with the Linux sysroot sources.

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
pkg=laras-0.9.0-alpha.1-linux-x86_64
url=https://github.com/dzul-x64/laras/releases/download/v0.9.0-alpha.1
curl -fL "$url/$pkg.tar.gz" -o "$pkg.tar.gz"
curl -fL "$url/$pkg.tar.gz.sha256" -o "$pkg.tar.gz.sha256"
sha256sum -c "$pkg.tar.gz.sha256"
mkdir -p "$HOME/.local/opt"
prefix="$HOME/.local/opt/$pkg"
mkdir "$prefix"
tar -xzf "$pkg.tar.gz" --strip-components=1 -C "$prefix"
export PATH="$prefix/bin:$PATH"
laras --version
```

If the download fails, the pre-release is not published yet or the tag moved;
stop instead of installing an unverified file.

The checksum proves the download matches the published file. It is not an
independent signature.

`export` only affects the current shell. To keep it, add
`export PATH="$prefix/bin:$PATH"` to your shell profile. To remove the
installation, delete only that version directory after reviewing its contents:

```bash
rm -rf "$HOME/.local/opt/laras-0.9.0-alpha.1-linux-x86_64"
```

Fish users: `set -gx PATH "$prefix/bin" $PATH` for the active session.

## Quickstart

```bash
laras --version
laras new hello
cd hello
laras run
```

`laras new` writes `laras.toml`, `src/app/main.laras` and `laras.lock` into a
new directory. The starter program writes `Hello, LARAS!` and one LF to stdout
and exits 0.

Edit `src/app/main.laras` and run again. A local source edit never needs a
relock: the byte array controls the message, so changing `33, 10` to `63, 10`
changes `!` to `?` on the next `laras run`. `laras run hello.laras` runs a
single file without a project. `laras build` writes the executable to
`target/<project directory name>`; pass `-o PATH` to override it.

`laras.lock` approves the *trusted inputs*: the manifest, dependencies, the
sysroot, the compiler executable and `ld`. It never approves your source tree.
When a trusted input changes, review it and run `laras lock` (optionally with
the manifest path) before building or running again; `run`, `build`,
`check-project` and `build-project` never relock silently.

Projects that still have `laras.mod` keep working. A directory holding both
`laras.mod` and `laras.toml` is rejected as a conflict. `check-project` and
`build-project` accept either manifest file.

`laras build-project` produces an ordinary static ELF you run directly. The
byte array is data, stdout receives it, and the exit code is `0` on success.

## Limits

- Profile 0.5 only: one executable module tree rooted at `src`, entry
  `app.main`, no dependencies, no native objects.
- `laras.lock` is local-machine evidence, not a portable signature.
- `ld` (GNU binutils) must be in `PATH` when linking.
- The sysroot is resolved from the installed prefix
  (`<prefix>/share/laras/sysroot/linux`) or an explicit `--sysroot DIR`.
- No package manager, registry, LSP, optimizer or telemetry in this alpha.
- The compiler is not independently qualified. Prefer trusted sources and
  keep your own backups.

## License

Apache License 2.0. Copyright 2026 Dzulkifli Anwar. See `LICENSE` and `NOTICE`.

