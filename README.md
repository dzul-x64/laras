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

## Build from Source (Linux x86-64)

Prerequisites: `bash`, `gcc`, GNU `coreutils`, `diffutils`.

```sh
bash bootstrap/native/recover-linux.sh "$HOME/.local/opt/laras"
export PATH="$HOME/.local/opt/laras:$PATH"
laras --version
```

The recovery script verifies the pinned C snapshot pair (`bootstrap/C/pair_pin.txt`), bootstraps `seed → native1 == native2`, builds the native compiler and LSP, runs the 13/13 LSP verification suite, and checks project creation.

## Quick Start

```sh
laras new hello
laras check hello
laras build hello hello/hello
./hello/hello
```

## Repository Layout

| Path | Purpose |
|---|---|
| `bootstrap/` | Pinned C11 seed (`C/`), E1 bootstrap compiler (`E1/`), and shell recovery scripts (`native/`) |
| `compiler/` | Front-end, semantic analysis, IR/TAC, x86-64/PE/freestanding backends, driver, and Linux sysroot |
| `library/` | Core (`core/`), allocation/ownership (`alloc/`), and standard library modules (`std/`) |
| `tooling/` | Language server (`lsp/`) and proof checker (`verify/`) |
| `tools/` | Pure Laras packaging, smoke, and corpus gate tools (`*.laras`) |
| `examples/` | End-to-end examples including freestanding kernel (`os_d09/native_kernel/`) and SIMD dispatch (`simd_parallel/`) |
| `extensions/` | Zed editor extension (`zed-laras/`) with Tree-sitter grammar and LSP wiring |
| `docs/` | Guides, editor setup, style, layout migration, and archived milestone logs (`docs/archive/`) |
| `tests/` | Verification suites and corpus fixtures |

## Documentation

- [Documentation Index](docs/README.md)
- [Language Specification](Laras_Language_Specification.md)
- [Compiler Architecture](Laras_Compiler_Architecture.md)
- [API Guidelines](Laras_API_Guidelines.md)
- [Editors (Zed / LSP)](docs/reference/EDITORS.md)
- [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Changelog](CHANGELOG.md)

## License

See [LICENSE](LICENSE) and [NOTICE](NOTICE).
