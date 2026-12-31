import * as vscode from "vscode";
import {
  LanguageClient,
  LanguageClientOptions,
  ServerOptions,
} from "vscode-languageclient/node";

let client: LanguageClient | undefined;

export function activate(context: vscode.ExtensionContext): void {
  const cfg = vscode.workspace.getConfiguration("laras");
  const command = cfg.get<string>("serverPath", "laras-lsp");
  const args = cfg.get<string[]>("serverArgs", []);

  const serverOptions: ServerOptions = {
    command,
    args,
  };

  const clientOptions: LanguageClientOptions = {
    documentSelector: [{ scheme: "file", language: "laras" }],
    synchronize: {
      fileEvents: vscode.workspace.createFileSystemWatcher("**/*.laras"),
    },
  };

  client = new LanguageClient(
    "laras-lsp",
    "Laras Language Server",
    serverOptions,
    clientOptions
  );

  context.subscriptions.push(client);
  void client.start();
}

export function deactivate(): Thenable<void> | undefined {
  return client ? client.stop() : undefined;
}
