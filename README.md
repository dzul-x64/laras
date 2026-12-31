# Laras

**Made for humans. Built for machines.**

Laras is an experimental general-purpose language that compiles readable, typed programs to native executables. *Laras* is Indonesian for harmony or alignment. The idea is to bring the code I want to read closer to the work I want the machine to do.

```laras
use:
    linux

pub fn main() -> u64:
    println("Hello, World!")
    return 0
```

## Status

- **Version**: `laras 0.9.0-alpha.1` (experimental)
- **Targets**: Linux x86-64 (ELF), Windows x86-64 (PE, verified fixed-point `g1 == g2 == g3` under Wine), and `freestanding-x64` (verified in QEMU)
- **Module syntax**: `use:` blocks only (legacy `import` keyword removed)
- **Bootstrap**: Verified self-hosting C11 bootstrap pair in `bootstrap/C/`
- **Tooling**: `laras`, `laras-native`, `laras-lsp`, and Zed editor extension (`extensions/zed-laras/`)
- **Note**: No external signed release authority or independent seed exists yet; builds are verified locally from source.

## Download & First Install (Linux x86-64)

No pre-built signed release archive is published yet. Install locally from source.

Prerequisites: `bash`, `gcc`, GNU `coreutils`, `diffutils`.

```sh
# Build the native bootstrap tool once from a trusted seed (or use an existing laras binary)
laras build tools/bootstrap/laras_bootstrap.laras /tmp/laras-bootstrap

# Path A: From an existing trusted native seed executable
/tmp/laras-bootstrap install /path/to/laras-native "$HOME/.local/opt/laras"

# Path B: Offline disaster recovery from pinned C11 snapshot (bootstrap/C/)
/tmp/laras-bootstrap recover "$HOME/.local/opt/laras"
# Or run the single minimal C cold-recovery launcher directly:
bash bootstrap/C/bootstrap.sh "$HOME/.local/opt/laras"

export PATH="$HOME/.local/opt/laras:$PATH"
laras --version
```

The installer creates missing parent directories, stages an isolated build tree with `PATH=/nonexistent`, verifies `g2 == g3` byte-identical regeneration, builds `laras`, `laras-native`, and `laras-lsp`, runs the 13/13 LSP verification suite, and validates project creation before publishing atomically.

## Quick Start

```sh
laras new hello
laras check hello
laras build hello hello/hello
./hello/hello
```

## Troubleshooting

- **`Permission denied` running `bootstrap/C/bootstrap.sh`**: invoke with `bash bootstrap/C/bootstrap.sh ...`.
- **`PAIR: FAIL input_digest mismatch`**: pinned inputs (`bootstrap/C/snapshot.c`, `bootstrap/C/snapshot.c.meta.json`, `compiler/sysroot/linux/linux.laras`, `bootstrap/E1/src/app/main.laras`) must match `bootstrap/C/pair_pin.txt`. Never edit the pin to bypass verification.
- **`laras: command not found`**: add your install directory (e.g. `$HOME/.local/opt/laras`) to `PATH`.
- **Editor diagnostics / LSP**: verify `laras verify lsp $(command -v laras-lsp)` passes 13/13 and check [docs/reference/EDITORS.md](docs/reference/EDITORS.md).

## Philosophy & Inspiration

Laras prioritizes readability, safety, truthful diagnostics, visible cost, deterministic cleanup, fast feedback, and standalone native binaries without a mandatory C toolchain, foreign runtime, or GC. Full design decisions and provenance references are maintained in [Laras_Philosophy.md](docs/spec/Laras_Philosophy.md).

## Repository Layout

| Path | Purpose |
|---|---|
| `bootstrap/` | Pinned C11 seed (`C/` incl. minimal cold-recovery launcher `bootstrap.sh`) and E1 bootstrap compiler (`E1/`) |
| `compiler/` | Front-end, semantic analysis, IR/TAC, x86-64/PE/freestanding/WASM backends, driver, and Linux sysroot |
| `library/` | Core (`core/`), allocation/ownership (`alloc/`, incl. `pace` and `gpmdi`), and standard library modules (`std/`) |
| `packages/` | Optional standalone packages outside `library/std/` (`web/`, `ops/`, `concurrency/`, `queue/`, `security/`, `terse/`, `aethelgard/`) |
| `tools/` | Language server (`lsp/`), proof checker (`verify/`), layer harness (`harness/`), Tree-sitter grammar (`tree-sitter-laras/`), docs server (`docs/`), and packaging utilities |
| `examples/` | Layered enterprise examples (`l1_toolchain/`–`l5_app_ux/`), freestanding kernel, and SIMD dispatch (`l2_runtime_os/simd_parallel/`) |
| `extensions/` | Zed (`zed-laras/`) and VS Code (`vscode-laras/`) editor extensions |
| `docs/` | Guides, tutorials, cookbook, editor setup, specs (`docs/spec/`), and design notes |
| `tests/` | Verification suites and corpus fixtures |

## Documentation

- [Documentation Index](docs/README.md)
- [Language Specification](docs/spec/Laras_Language_Specification.md)
- [Compiler Architecture](docs/spec/Laras_Compiler_Architecture.md)
- [API Guidelines](docs/spec/Laras_API_Guidelines.md)
- [Philosophy](docs/spec/Laras_Philosophy.md) · [Roadmap](docs/spec/Laras_Roadmap.md)
- [Editors (Zed / LSP)](docs/reference/EDITORS.md)
- [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Changelog](CHANGELOG.md)

## License

See [LICENSE](LICENSE) and [NOTICE](NOTICE).
