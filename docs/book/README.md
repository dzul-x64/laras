# Your first program

These steps use the full `laras` CLI. [Choose a bootstrap path](../../README.md#first-time-here) if you are starting from source. The standalone E1 check uses a separate command.

Verify the installation with `laras --version`, then create a directory containing one file named `hello.laras`.

```laras
use:
    linux

pub fn main() -> u64:
    println("Hello, World!")
    return 0
```

Run these commands from that directory on Linux x64.

```sh
laras run hello.laras
laras build hello.laras hello
./hello
```

The first and third commands each print `Hello, World!`. The program returns exit status 0. The indentation places both statements inside the function. The arrow gives the result type. Console output and the process exit status are separate observations.

Change the message, save, then run the file again. The previously built binary keeps the old message until you build again. For a diagnostic, replace the quoted string with an undeclared name and run `laras check hello.laras`. Restore the string before rebuilding.

If the command is missing, check [PATH setup](../../README.md#put-laras-on-path). Next, try [counting scores](../cookbook/README.md).

## Project configuration

Run `laras new hello` to create `hello/config.laras` and `hello/src/main.laras`.
Run `laras check hello`, `laras run hello` or `laras lock hello` on the directory.
A standalone source file needs no manifest.

The CLI reads a restricted Laras module. Each setting is a zero-argument
function returning one ordinary string literal. The loader checks tokens
without executing user code. Two settings locate the entry point.

```laras
fn project_root() -> string:
    return "src"

fn project_entry() -> string:
    return "main.laras"
```

Keep the other generated fields when changing these two. The required suffixes
are profile, target, os, abi, features, opt, root, kind, entry, policy, dep,
native and caps. Each appears once after the `project_` prefix. Root and entry
must be relative, use forward slashes and contain no parent traversal. The
native x64 driver reads `project_opt()` as `"none"` (default), `"O0"`, `"O1"`,
`"O2"` or `"O3"`. An explicit CLI flag such as `laras build hello app -O2`
overrides it. Use `laras bench hello -O2` for five process timings after one build.
The remaining values are recorded in the manifest digest. They do not override
CLI target selection or install dependencies.

For a previous TOML project, create a separate starter and transfer the values
to the corresponding getters. Check the migrated directory before removing
the old manifest. The legacy E1 `laras.mod` reader is separate. Combining
that file with a native manifest is an error.
