# Laras

**Made for humans. Built for machines.**

Laras is an experimental general-purpose language that compiles readable, typed programs to native executables. *Laras* is Indonesian for harmony or alignment. The idea is to bring the code I want to read closer to the work I want the machine to do.

```laras
fn main() -> u64:
    println("Hello, World!")
    return 0
```

[Download](#download) · [Install](#install-on-linux-x64) · [First project](#run-your-first-project) · [Language tour](#a-small-example) · [Status](#what-works-today) · [Wine](#windows-programs-under-wine) · [Design references](#where-the-ideas-come-from)

## Download

Start on **Linux x86-64**. This guide covers the source distribution based on [a0a917e](https://github.com/dzul-x64/laras/tree/a0a917e82b41f8eb740db5203dbd346cd7bda309). It reports `laras 0.9.0-alpha.1`. The GitHub releases list was empty at review time. The version string alone does not identify a specific build.

Choose one source.

- **Already have the Laras source archive?** Extract it, open a terminal in the folder containing this README and `bootstrap/`, then continue with installation.
- **Browser download.** [Download the reviewed checkout as a ZIP](https://github.com/dzul-x64/laras/archive/a0a917e82b41f8eb740db5203dbd346cd7bda309.zip). Extract it and open the extracted folder. The full checkout includes contributor material.
- **Git.** For a reproducible checkout, run the commands below in a directory where `laras` does not exist. To try the latest main instead, omit the last command. Newer revisions can behave differently.

```sh
git clone --branch main https://github.com/dzul-x64/laras.git
cd laras
git checkout --detach a0a917e82b41f8eb740db5203dbd346cd7bda309
```

## Install on Linux x64

Open a terminal in the source folder. Run each block in order and stop if a command fails. The commands below use Bash. From fish, start `bash` first. Check the machine and working directory.

```sh
uname -sm
test -f bootstrap/native/recover-linux.sh && echo "Laras source found"
```

Expect `Linux x86_64` and `Laras source found`. Use a writable filesystem that permits program execution. The source build uses Bash, a POSIX shell, GNU coreutils, `cmp`, GCC, the C library headers and linker. On Debian or Ubuntu, the following installs the build prerequisites if missing.

```sh
sudo apt-get update
sudo apt-get install build-essential coreutils diffutils
```

On Void Linux the corresponding packages are `base-devel`, `coreutils` and `diffutils`. Run the build itself as your normal user. If an archive extractor dropped executable permissions, restore them first.

```sh
chmod +x bootstrap/native/*.sh
unset LARAS_E2 LARAS_SYSROOT
mkdir -p "$HOME/.local/opt"
dest="$HOME/.local/opt/laras-a0a917e"
```

Choose **one** installation path. Both create the destination and refuse to replace an existing directory. If you already installed this build, skip to PATH setup. If you extracted the compact source archive instead of cloning, run the same commands from its `laras` folder.

### First build from source

If you have no accepted native compiler, use the repository's cold recovery path. This compiles a pinned C snapshot, rebuilds the compiler in stages, compares successive generations and installs the native tools. It can take several minutes. The source snapshot and host tools are part of the trust assumptions.

```sh
bash bootstrap/native/recover-linux.sh "$dest"
```

Look for `PAIR: PASS`, `C_BOOTSTRAP: PASS`, `LSP_VERIFY: PASS` and `CHECK: OK`. Continue only after a successful exit.

### Install with an independently trusted seed

A seed is a compatible Linux x64 `laras-native` executable that can build the next compiler. Use this path only if you already have a trusted copy and an expected SHA-256 from an independently authenticated source. Set `LARAS_SEED` to its absolute path and `LARAS_SEED_SHA256` to that digest.

```sh
test -x "${LARAS_SEED:?Set LARAS_SEED}" &&
  printf '%s  %s\n' "${LARAS_SEED_SHA256:?Set the trusted digest}" "$LARAS_SEED" |
  sha256sum -c - &&
  sh bootstrap/native/install-linux.sh "$LARAS_SEED" "$dest"
```

Keep the provenance with the seed. Matching successive compiler binaries demonstrates reproducibility under the supplied inputs. It cannot establish independent trust in a binary built by the same recovery chain.

### Put Laras on PATH

Keep `laras`, `laras-native`, `laras-lsp` and `lib/` together. The CLI locates its siblings in the installation directory.

```sh
export PATH="$dest:$PATH"
command -v laras
laras --version
laras doctor
```

The first command affects this shell. To persist it, add the following line once to `~/.bashrc` or `~/.zshrc` and open a new terminal.

```sh
export PATH="$HOME/.local/opt/laras-a0a917e:$PATH"
```

In fish, run this once in the fish shell.

```fish
fish_add_path "$HOME/.local/opt/laras-a0a917e"
```

To upgrade, install into a fresh versioned directory and change PATH after checking the new build. To uninstall, remove its PATH entry and move only the corresponding installation folder to the trash. Projects can live elsewhere.

## Run your first project

Run the next commands from a writable folder outside the source tree. Choose a fresh project name.

```sh
mkdir -p "$HOME/laras-projects"
cd "$HOME/laras-projects"
laras new hello
laras check hello
laras run hello
laras build hello greet
./greet
```

The CLI creates `hello/laras.toml` and `hello/src/main.laras`. The check prints `CHECK: OK`. Both run commands print `Hello, Laras!`. Change the greeting in the source and run `laras run hello` again. The existing `greet` executable keeps its old greeting until rebuilt. Choose a fresh output name for the next build.

For a **single file**, save the example at the top as `hello.laras` in its own directory.

```sh
laras check hello.laras
laras run hello.laras
laras build hello.laras hello-app
./hello-app
```

Expect `Hello, World!` and exit code 0. Try replacing the quoted text with an undeclared name. Run `laras check hello.laras` to see the diagnostic, then restore the original line.

## Everyday commands

| Task | Command | Effect |
|---|---|---|
| Discover commands | `laras --help` | Show the installed CLI's command list |
| Check formatting | `laras fmt --check hello.laras` | Inspect formatting without requesting a rewrite |
| Format | `laras fmt hello.laras` | Rewrite the file. Review the diff |
| Check whitespace | `laras lint hello.laras` | Report trailing whitespace |
| Inspect a diagnostic | `laras explain OVERFLOW` | Ask for the explanation associated with a code |
| Explore interactively | `laras repl` | Open a stateful session |
| Examine contracts | `laras vcgen hello.laras` | Inspect supported obligations. An empty scan proves no property |
| Generate API data | `laras doc --json hello.laras` | Request machine-readable documentation |
| Time a program | `laras bench hello.laras` | Build once and measure five successful runs |

For Zed, make sure the editor process can find `laras-lsp` on PATH. In a full checkout, use Zed's development extension installer with `extensions/zed-laras`. Open a `.laras` file, introduce an unknown name without saving, then correct it. Check that the diagnostic appears and clears. The command-line protocol check and this editor interaction exercise different paths.

## What works today

| Area | Observed at the reviewed revision | Boundary |
|---|---|---|
| Linux x64 | Source recovery, native regeneration, project creation, checking, running and ELF builds | An independently supplied trusted seed was unavailable |
| Language server | 13 protocol checks passed, including an unmatched cancellation followed by a valid hover | Interactive Zed behavior needs separate confirmation |
| Standard library | 78 installed modules and 78 isolated verifier programs built and ran successfully | The source-root `verify std` run listed 49 distinct standard-library verifiers. The optional TLS verifier required local sources |
| Windows x64 | A greeting program compiled to a PE32+ console executable | Running under Wine remains unverified. Building the compiler itself for Windows returned `LARAS_70` |
| Wider ecosystem | Examples and small contracts cover parts of the design | A function checking one dependency edge cannot detect a cycle across a graph. A payment-state classifier alone cannot recover a transaction |

The full checkout contains the project-wide verification inputs. From its root run `laras verify std` and `laras verify lsp`. The compact source package includes only the files needed for installation and the examples in this guide. Use the full checkout for repository-wide checks. Treat programs and build scripts as trusted input.

### How the pieces fit together

The design covers 35 areas. This map describes their responsibilities. A design entry can be ahead of the code. Look at the scope of the operation you need before choosing a module.

| If you want to… | Parts of the design | Example of the boundary |
|---|---|---|
| Run work efficiently | 01 Compute, 23 Concurrency, 05 Distributed Systems | Choosing a local CPU strategy and sending work to another machine carry different costs and permissions. |
| Store and exchange data | 03 Database Engine, 21 Database Abstraction, 32 Serialization, 14 Data Engineering | A decoded record still needs validation, transaction handling and recovery. |
| Ship a service | 04 Networking, 06 Security, 11 Cloud and Deployment, 16 Automation, 30 Workflows | A request can time out after the server commits. Reconcile before repeating a payment. |
| Build tools and libraries | 19 Interoperability, 20 Packages, 25 Plugins, 15 Developer Ecosystem | A compatible function signature still needs ownership, dependency and permission checks. |
| Understand a change | 12 Observability, 24 Search, 26 Developer Intelligence, 31 Versioning | A source edit can invalidate an earlier measurement or proof. |
| Work with mathematics | 13 Scientific Computing, 34 Formal Mathematics, 02 Machine Learning, 29 Simulation | Numerical agreement on one example cannot certify a general theorem. |
| Build an interface | 22 Reactive Programming, 27 Internationalization, 28 Accessibility, 17 Documents | A translated or condensed view should preserve the action, its consequences and its identity. |
| Work with devices | 09 Operating Systems, 10 Embedded and IoT, 18 Real-Time Computing | Ownership of a peripheral and a timing guarantee require separate evidence. |
| Create interactive worlds | 07 Multimedia, 08 Game Development, 33 Spatial Computing | A reproducible frame requires known input, timing, coordinates and simulation state. |
| Read and write Laras | 35 Syntax Consistency | A reader should see when a value changes, ownership moves or an operation may fail. |

## Windows programs under Wine

On a Linux machine with Wine installed, run these commands from the folder containing the generated `hello` project. Install Wine with your distribution’s package manager and check that the `file` command is available. Use a new output filename. Keep this Wine prefix separate from your regular applications.

```sh
wine --version
export WINEPREFIX="$HOME/.local/share/laras-wine"
mkdir -p "$HOME/.local/share"
laras build hello greet.exe --target windows-x64 &&
  file greet.exe &&
  wine ./greet.exe
```

A successful program should print `Hello, Laras!` and exit with code 0. Check `echo $?` immediately. File identification alone only checks the executable format. The compiler, installation, self-rebuild and inventory application require their own Wine runs.

## Troubleshooting

| Symptom | Check first |
|---|---|
| `laras: command not found` | Run `"$HOME/.local/opt/laras-a0a917e/laras" --version`. If it works, update PATH and restart the terminal or editor |
| Installer exits with code 2 | Check architecture, arguments, parent directory and whether the destination already exists |
| Permission denied | Restore script execute permissions. Check whether the source or temporary filesystem forbids execution |
| `PAIR: FAIL` | Restore the matching snapshot, metadata, pin and exact bootstrap inputs from one revision. Even a comment can change the input digest |
| `LARAS_9` | Check local imports, the sibling `lib/` directory and stale sysroot overrides. Optional packages may need a separate provider |
| `LARAS_70` | A required operation is unavailable for the chosen target. Keep the failing input and report the operation and target |

## A small example

Count the scores that meet a passing grade of 60.

```laras
fn passed(score: u64) -> bool:
    return score >= 60

fn main() -> u64:
    mut scores: List<u64> := []

    scores.add(45)
    scores.add(80)
    scores.add(90)

    println(scores.iter().filter(passed).count())

    scores.free()
    return 0
```

The program prints `2`. Both 80 and 90 reach the cutoff. Change 45 to 60 and the count becomes `3`. The list owns its storage and the last call releases it.

Read `score: u64` as an unsigned 64-bit parameter. The arrow gives the result type. `mut` allows the list to change. The iterator passes each score to `passed` and counts the values it accepts.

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

My university picked Java for our object-oriented programming course. I still think a greeting should take less explaining.

Anyway, I've spent quite some time exploring different programming languages, and I'm genuinely impressed by what people have managed to accomplish with them. What bothers me is how many seemingly unnecessary trade-offs I have to deal with just to enjoy their advantages.

I want Rust's attention to memory safety, Go's simplicity and Dart's development experience. I also want to keep build times, storage and runtime costs small enough for my own laptop.

And before anyone tells me to buy a better laptop, I have a better idea. How about we make better software?

That's pretty much how Laras came into existence. I wanted a language that I could comfortably read, write, compile, and run on my own machine without constantly having to reconsider my hardware specifications.

## Philosophy

I'm particularly interested in how much complexity we can eliminate from programming without sacrificing the capabilities that made things complex in the first place.

There's a difference between eliminating complexity and hiding it somewhere else. I'd prefer to do the former whenever possible. When complexity is unavoidable, at least make it explicit, understandable, and worth its existence.

A few things I care about

- **Readability.** I shouldn't have to mentally transpile someone else's code into a language I understand.
- **Simplicity.** If we already have a perfectly reasonable way to do something, why introduce three more?
- **Correctness.** Let the compiler deal with mistakes it can identify instead of making me discover them at runtime.
- **Performance.** I paid for my hardware. I'd like to actually benefit from it.
- **Productivity.** Compilation time, memory consumption, disk writes, and tooling responsiveness are part of the developer experience.
- **Independence.** Installing an entire collection of unrelated development tools just to compile a program feels a little excessive.
- **Predictability.** I want to know when my program allocates memory, releases resources, performs expensive operations, or does something potentially stupid.

I want programs to manage storage without a mandatory garbage collector.

## Where the ideas come from

The language references below explain what I value in other tools. The compiler section lists techniques to evaluate. The ecosystem section distinguishes the components in the source tree from design work that still needs a working consumer.

### Languages

| Reference | What it brings to Laras |
|---|---|
| Python | Indentation makes the shape of a program visible. I want a single source file to be enough for a useful script. |
| C | Data layout, calling conventions and the machine boundary matter. The recovery compiler starts from generated C, while routine native builds use the installed Laras tools. |
| Rust | Ownership, borrowing, explicit failure and traits are the main safety references. The reference documentation also provides a model for specifying edge cases. |
| Go | Small commands and a straightforward way to express concurrent tasks inform the toolchain and concurrency design. Laras aims to keep ownership and cleanup predictable without a mandatory collector. |
| Dart | I want short edit cycles, readable API names, useful diagnostics and guides built around tasks people can actually finish. |
| V | Small, runnable examples and direct syntax are useful benchmarks for how much a reader must learn before writing a program. |
| Bash | Scripts should compose files, processes and streams. The design keeps arguments separate so ordinary text cannot silently become shell syntax. |
| C++ and Java | The examples above illustrate the generic constraints and entry-point boilerplate that motivated the project. They are comparisons, not prerequisites. |
| JavaScript and TypeScript | Web interoperability targets for binding design. A boundary must describe data conversion, exceptions and ownership before code can cross it safely. |

### Compilers and verification

- [LLVM](https://llvm.org/docs/Passes.html) provides a reference for data-flow analysis, constant propagation, dead-code elimination and [vectorization](https://llvm.org/docs/Vectorizers.html). In Laras even an unused calculation may have to remain if it can trap.
- [GCC](https://gcc.gnu.org/onlinedocs/gcc/Optimize-Options.html) is a reference for optimization trade-offs among build time, code size and execution time. GCC also builds the cold recovery chain.
- [Rust's MIR](https://rustc-dev-guide.rust-lang.org/mir/optimizations.html) illustrates how to work with typed operations and control flow before choosing machine instructions. Laras has its own [typed representation](compiler/ir/tac.laras), [lowering](compiler/ir/laras_to_tac.laras) and [x64 emitter](compiler/backend/tac_x64.laras).
- HOVA was the earlier language experiment. Slow feedback and repeated verification work helped shape Laras's emphasis on incremental compilation and reusable evidence. Lean belongs to the earlier proof work. The current direction is a small native checker with explicit assumptions.

These are design references. A listed optimization needs a working implementation, a semantic check and measurements before it can be described as supported.

### Components and application references

| Component or reference | Role and current boundary |
|---|---|
| [PACE](https://github.com/civitas-project/pace) | Reference for ownership, storage budgets and reuse. The [Laras module](compiler/std/pace.laras) adapts those ideas. The Rust project is separate. |
| GPMDI and SQLite | GPMDI explores changing physical representation while preserving data integrity. SQLite provides a concrete transaction and recovery comparison. Changing storage must preserve the application contract. |
| CVN, Typst and LaTeX | CVN connects an expression to its data, notation and executable meaning. Typst and LaTeX are interchange targets. Unsupported dynamic content must remain identifiable. |
| TERSE | Select the relevant symbols, rules and evidence for a human or agent. The compiler remains responsible for program meaning. |
| XPRAX | Design reference for interactive components and accessibility. A label, keyboard action and visual state should refer to the same operation. |
| Zed, LSP and Tree-sitter | Zed is the reference editor. LSP carries diagnostics and navigation. Tree-sitter supports editor syntax tooling. The Zed adapter is separate from the native compiler. |
| ElysiaJS and Flutter | HTTP adapters and declarative cross-platform UI are separate influences. The goal is to reuse the same inventory operation across CLI, HTTP and UI. |
| Vercel, Docker and Podman | Simple deployment is the experience target. Typed plans, explicit provider capabilities and generated configuration are design goals. A plan validator alone cannot deploy a service. |
| PyTorch, TensorFlow and NumPy | Comparison points for tensors, training, computation graphs and data exchange. A borrowed buffer still needs compatible layout and a valid lifetime. These are not required runtime packages. |
| Vulkan, WebGPU and CPU rasterization | The graphics design starts with a scalar pixel reference. Vulkan and WebGPU are candidates for accelerated native and web rendering. OpenGL, Metal, Direct3D 12 and wgpu remain platform options to evaluate. |
| WebAssembly and C | Separate portability targets. Emitting a small module or rebuilding a compiler from C does not establish full language coverage on either target. |
| Wine | A way to execute Windows programs during testing on Linux. A Wine result should always identify the host and version. |

## What comes next

My first priority is a compiler and standard library I can rely on in daily work. A small inventory application exercises storage, concurrency, networking and error handling together. CVN then gives the toolchain a second concrete task. Start with a mean, show where each number came from and preserve the difference between an exact fraction and integer division.

## Contributing

Start with a program you want to write. Include the smallest input, the expected behavior, the actual result, the revision and the host. A useful performance report compares the same work before and after a change. Remove credentials and personal paths before sharing output.

The [full repository](https://github.com/dzul-x64/laras) contains the [contributor guide](https://github.com/dzul-x64/laras/blob/main/CONTRIBUTING.md), [documentation](https://github.com/dzul-x64/laras/tree/main/docs) and editor extension. See [SECURITY.md](SECURITY.md) for private reporting.

## License

Apache License 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
