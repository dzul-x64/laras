# Laras for VS Code

Thin VS Code extension reusing the native `laras-lsp` binary.

## Configuration

- `laras.serverPath` (default: `laras-lsp`) — path to the installed `laras-lsp` binary (for example `~/.local/share/laras/laras-lsp`).
- `laras.serverArgs` (default: `[]`) — optional extra arguments.

## Build & Package (`.vsix`)

```bash
cd extensions/vscode-laras
npm install
npm run compile
npx @vscode/vsce package
code --install-extension laras-language-0.1.0.vsix
```
