# Laras Extension for Zed

Provides `.laras` language configuration, basic syntax highlighting queries,
and `laras-lsp` stdio server metadata for Zed.

## Current Capabilities (Baseline `97075b1`)

- File association: `.laras`
- Language server (`laras-lsp` native binary, zero Python/Rust runtime):
  - `initialize` (`textDocumentSync: 1` full sync, `hoverProvider`, `definitionProvider`, `referencesProvider`, `renameProvider`, `signatureHelpProvider`, `codeActionProvider`, `completionProvider`, `documentFormattingProvider: true`)
  - `textDocument/didOpen`, `didChange`, `didClose` -> `publishDiagnostics` (including `E2_ERR 40` on named narrowing)
  - `textDocument/formatting` (deterministic idempotent; second pass produces zero edits)
  - `textDocument/rename` (rejects collisions with JSON-RPC `-32602`)
  - `shutdown` / `exit`
- Grammar status: dedicated Laras Tree-sitter grammar in `grammars/laras/grammar.js` (`src/parser.c` generated with `tree-sitter 0.27.3`, `tree_sitter_laras.dll` `64512 bytes`, valid `TSLanguage` export verified) and minimal Rust/Wasm host adapter `extension.wasm` (`228065 bytes`, pure host glue with zero compiler logic).

## Install & Usage (Windows / Linux)

1. Stage matching `e2`, `laras`, and `laras-lsp` binaries into a single
   user-local directory (on Windows: `%LOCALAPPDATA%\Laras\bin`).
2. Add the server command to your Zed `settings.json` under `lsp`:
   ```jsonc
   "lsp": {
     "laras-lsp": {
       "binary": {
         "path": "<user-bin>/laras-lsp"
       }
     }
   }
   ```
3. To register the dev extension in Zed, open the Command Palette and run
   `zed: install dev extension`, selecting `extensions/zed-laras/`.

## Rollback

- Remove the `"laras-lsp"` block from Zed `settings.json` (or restore your
  private backup).
- Uninstall the dev extension from Zed's Extensions panel.
- Remove the staged user-local directory (`%LOCALAPPDATA%\Laras`) if no longer
  needed.
