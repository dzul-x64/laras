# Laras

**Made for humans. Built for machines.**

Laras is a general-purpose programming language designed to be readable by humans and efficient for machines to execute. The name comes from the Indonesian word *laras*, meaning harmony or alignment. In this context, the alignment between humans and machines.

Experimental · [First time here](#first-time-here) · [Documentation](docs/README.md) · [Status](#status)

## Why?

Well, I have a few problems with existing programming languages.

For instance, I don't particularly enjoy reading something like this.

```cpp
template <typename T>
std::enable_if_t<std::is_arithmetic_v<T>, T>
sum(const std::vector<T>& values) {
    return std::accumulate(values.begin(), values.end(), T{});
}
```

Or this.

```rust
fn sum<T>(values: &[T]) -> T
where
    T: Copy + std::iter::Sum<T>,
{
    values.iter().copied().sum()
}
```

And sometimes, I'm just too lazy to type all of this.

```java
public class Main {
    public static void main(String[] args) {
        System.out.println("Hello, World!");
    }
}
```

Fuck you, Java. I've hated this language ever since my university decided to use it for my Object-Oriented Programming course.

Anyway, I've spent quite some time exploring different programming languages, and I'm genuinely impressed by what people have managed to accomplish with them. What bothers me is how many seemingly unnecessary trade-offs I have to deal with just to enjoy their advantages.

I like Rust's approach to memory safety, but the amount of time and storage consumed during development is ridiculous. I like Go's simplicity, but it comes with a garbage collector, which, in my opinion, is the garbage itself. I like Dart's developer experience, but I'd rather have that experience without paying as much for its development runtime.

And before anyone tells me to buy a better laptop, I have a better idea. How about we make better software?

That's pretty much how Laras came into existence. I wanted a language that I could comfortably read, write, compile, and run on my own machine without constantly having to reconsider my hardware specifications.

## What does it look like?

```laras
use:
    linux

pub fn main() -> u64:
    println("Hello, World!")
    return 0
```

## Philosophy

I'm particularly interested in how much complexity we can eliminate from programming without sacrificing the capabilities that made things complex in the first place.

There's a difference between eliminating complexity and hiding it somewhere else. I'd prefer to do the former whenever possible. When complexity is unavoidable, at least make it explicit, understandable, and worth its existence.

A few things I care about:

- **Readability.** I shouldn't have to mentally transpile someone else's code into a language I understand.
- **Simplicity.** If we already have a perfectly reasonable way to do something, why introduce three more?
- **Correctness.** Let the compiler deal with mistakes it can identify instead of making me discover them at runtime.
- **Performance.** I paid for my hardware. I'd like to actually benefit from it.
- **Productivity.** Compilation time, memory consumption, disk writes, and tooling responsiveness are part of the developer experience.
- **Independence.** Installing an entire collection of unrelated development tools just to compile a program feels a little excessive.
- **Predictability.** I want to know when my program allocates memory, releases resources, performs expensive operations, or does something potentially stupid.

Also, no garbage collector. I'm quite serious about that one.


The same idea applies across the ecosystem. When two tools need the same behavior, I want to share the implementation. When they need different guarantees, I want to see exactly where they differ and what each choice costs.

[Design decisions and influences](docs/spec/Laras_Philosophy.md)

## First time here

On Linux x86-64, start at the repository root. Choose one path.

### Check the compiler without an existing Laras installation

Use Bash, GCC, GNU coreutils and diffutils. The [C bootstrap](bootstrap/C/bootstrap.sh) checks the pinned snapshot, rebuilds the E1 compiler twice, compares the binaries and runs a sample project.

```sh
work=$(mktemp -d)
CC=gcc bash bootstrap/C/bootstrap.sh "$work"
```

Look for `C_BOOTSTRAP: PASS`. The directory contains a working E1 compiler and a sample. Run it again with the explicit Linux sysroot.

```sh
"$work/native2" "$PWD/compiler/sysroot/linux" run "$work/app/src/app/main.laras" "$work/again"
```

This path stops at E1. It leaves the full `laras` CLI uninstalled. A clean machine still needs a trusted native toolchain for the installation below.

### Install with an existing toolchain

Use a working `laras` CLI and a trusted `laras-native` on your path. The [installer](tools/bootstrap/laras_bootstrap.laras) requires a new destination. It rebuilds the native compiler, compares generations two and three and publishes the binaries together.

```sh
work=$(mktemp -d)
seed=$(command -v laras-native) &&
laras build tools/bootstrap/laras_bootstrap.laras "$work/laras-bootstrap" &&
"$work/laras-bootstrap" install "$seed" "$HOME/.local/opt/laras"
```

### Put Laras on PATH

After `BOOTSTRAP_INSTALL: PASS`, run these commands in your shell.

```sh
export PATH="$HOME/.local/opt/laras:$PATH"
laras --version
```

## Quick Start

With the CLI installed, [write a single file](docs/book/README.md) or create a project.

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
- **Editor diagnostics / LSP**: verify `laras verify lsp "$(command -v laras-lsp)"` passes and check [docs/reference/EDITORS.md](docs/reference/EDITORS.md).

## Status

- **Version**: `laras 0.9.0-alpha.1` (experimental)
- **Targets**: Linux x86-64 (ELF), Windows x86-64 (PE, verified fixed-point `g1 == g2 == g3` under Wine), and `freestanding-x64` (verified in QEMU)
- **Module syntax**: `use:` blocks only (legacy `import` keyword removed)
- **Bootstrap**: Verified self-hosting C11 bootstrap pair in `bootstrap/C/`
- **Tooling**: `laras`, `laras-native`, `laras-lsp`, and Zed editor extension (`extensions/zed-laras/`)
- **Note**: No external signed release authority or independent seed exists yet; builds are verified locally from source.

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
