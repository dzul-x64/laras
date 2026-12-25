# LARAS

LARAS is a small, self-hosted systems language and compiler targeting Linux
x86-64 (static ELF64) and Windows x86-64 (PE32+ via portable C11 emission).
There are **no active Rust sources or Cargo dependencies** in the repository.

- Language profile: `e1` / `0.9.0-alpha.1` (baseline64, `opt=none`), experimental.
- Status: **public alpha**, **not independently qualified**.
- Production status: **HOLD**. Do not treat this alpha as a production compiler.
- Verified hosts/targets (this build):
  - Linux x86-64 (Debian WSL2, `gcc` 14.2.0, `x86_64-w64-mingw32-gcc` 14.2.0)
  - Windows x86-64 (Windows 11, LLVM-MinGW UCRT `clang`)
  - All 4 host-to-target paths (`Linux->Linux`, `Linux->Windows`,
    `Windows->Windows`, `Windows->Linux`) built and verified.

## Quickstart (no Rust, no checkout)

Extract the release archive for your platform (`laras-0.9.0-alpha.1-linux-x86_64.tar.gz`
or `laras-0.9.0-alpha.1-windows-x86_64.zip`), add its `bin` directory to `PATH`,
and verify checksums against the companion `.sha256` file.

```text
laras --version
laras --help
laras new hello
cd hello
laras check
laras run
laras build
```

- `laras new <dir>` writes `laras.toml` and `src/main.laras` into a new
  directory (refuses to overwrite existing paths).
- `laras check`, `laras run`, and `laras build` auto-resolve the sysroot from
  `<prefix>/share/laras/sysroot/linux` (override with `--sysroot <dir>` or
  `LARAS_SYSROOT`).
- Legacy `laras.mod` projects continue to parse into the same internal model.
  A directory containing both `laras.toml` and `laras.mod` is rejected as a
  `MANIFEST_CONFLICT`.
- `laras run` compiles to a temporary path outside the project, executes it,
  propagates the exit code, and cleans up the temporary executable.
- `laras build [dir|file] [out] --target linux-x64|windows-x64` supports both
  native ELF64 and PE32+ output on both hosts (PE32+ uses `clang` on Windows or
  `x86_64-w64-mingw32-gcc` on Linux).
- `laras lock [dir]` computes a portable `laras.lock` digest without absolute
  machine paths.
- `laras fmt [--check] <file>` formats Laras source canonically.
- `laras vcgen <file>` checks `requires`, `ensures`, `invariant`, and
  `decreases` verification obligations.
- `laras explain <code>` explains diagnostic codes; `--json` emits structured
  JSON errors.

## Interactive REPL

Start a stateful in-memory session with:

```text
laras repl
```

- On a TTY, prompts are `>>> ` (main) and `... ` (continuation). On a pipe,
  there are no banners, prompts, ANSI codes, or echoes.
- Supports expressions, `mut`/immutable/const bindings, compound assignments,
  multiline `fn` definitions (closed with a blank line), `print`/`println`,
  checked arithmetic traps, and borrow/mutability diagnostics.
- Session commands: `:help`, `:reset`, `:quit`.
- Recoverable errors (syntax, type, immutable assignment, borrow conflict,
  division by zero) preserve previous valid bindings. On a pipe, execution
  continues and exits non-zero if any error occurred.
- Ctrl+C cancels the pending unit and returns to the prompt.
- Zero per-unit disk writes and no persistent history file by default.

## Offline Bootstrap (Maintainers)

No Rust, Git, or cache is required to rebuild the compiler from the sealed
snapshot pair in `bootstrap/C/`:

- Linux x86-64: `bash bootstrap/C/bootstrap.sh <workdir>`
- Windows x86-64: `powershell -File bootstrap/C/bootstrap.ps1 -WorkDir <workdir>`

Both scripts verify `bootstrap/C/pair_verify.c` strictly against
`bootstrap/C/pair_pin.txt`, `snapshot.c`, and `snapshot.c.meta.json` before
compiling the seed.

To build the unified product CLI & REPL from `compiler/laras_cli/laras.laras`
using the bootstrapped E1 compiler:

```text
python3 compiler/laras_cli/build_cli.py \
  --e1 <path-to-seed> \
  --sysroot compiler/sysroot/linux \
  --src compiler/laras_cli/laras.laras \
  --out <output-laras-binary> \
  --cc <gcc-or-clang> \
  --work <scratch-dir>
```

## Limits

- Alpha compiler: not independently qualified; production status is **HOLD**.
- Single-path operations in the E1 sysroot currently cap path lengths at 255
  UTF-8 bytes (`copy_arg` cap in E1 is 240 bytes; `emit-c` output path cap is
  211 bytes to leave room for `.meta.json` staging).
- Cross-target PE32+ emission requires a host C compiler (`clang` on Windows,
  `x86_64-w64-mingw32-gcc` on Linux).
- No package registry, LSP, optimizer, or telemetry in this alpha.
- The REPL runs user code with the current process permissions (no sandbox).

## License

Apache License 2.0. Copyright 2026 Dzulkifli Anwar. See `LICENSE` and `NOTICE`.
