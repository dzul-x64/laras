# Compiler and bootstrap

Follow one program from the [driver](../../compiler/laras_cli/laras.laras) through [module resolution](../../compiler/semantic/source_graph.laras), [lowering](../../compiler/ir/laras_to_tac.laras) and [x64 emission](../../compiler/backend/tac_x64.laras). The [architecture notes](../../Laras_Compiler_Architecture.md) describe the intended boundaries.

## First installation

Use the [source installation guide](../../README.md#first-time-here) when no compiler is installed. Only the following maintainer workflow needs a separately trusted seed.

## Linux x64

From the repository root, choose a trusted compatible native compiler executable and a fresh destination. Use the same revision for every source module. The shell scripts use ordinary Linux utilities. Check executable permissions on the scripts they call.

```sh
work=$(mktemp -d)
sh bootstrap/native/install-linux.sh "$LARAS_SEED" "$work/bin"
"$work/bin/laras" doctor
"$work/bin/laras" verify std
```

Set LARAS_SEED to an absolute executable path before running the commands. Run each step only after its predecessor succeeds. The destination contains the CLI, compiler and language server. A fixed point checks reproducibility under those conditions. It cannot establish that a compiler is correct.

Cold recovery uses `bash bootstrap/native/recover-linux.sh NEW_DIRECTORY` with the pinned recovery inputs and GCC. The private recovery translator has a different role from a public C backend. A successful recovery does not establish that normal regeneration needs GCC.

Record missing prerequisites, the exact failing path and exit status. Never replace a pinned seed to hide a failed comparison.
