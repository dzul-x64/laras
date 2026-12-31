# Editor integration

The [Zed adapter](../../extensions/zed-laras/README.md) connects the editor to Laras tooling. The server owns language decisions. An adapter handles discovery, startup and editor-specific presentation.

For a quick check, open a valid program, introduce an unknown name without saving, correct it and close the file. The error should appear on the right identifier, disappear after correction and stay cleared. If it persists, record the editor version, server path, file URI and edit sequence. Avoid including private source.

VS Code, VSCodium and RSCode are planned clients of one shared extension. Installation, debugger support and compatibility must be established separately for each host. Protocol tests cannot establish editor behavior.
