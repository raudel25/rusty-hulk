import * as vscode from "vscode";
import {
  LanguageClient,
  LanguageClientOptions,
  ServerOptions,
} from "vscode-languageclient/node";

let client: LanguageClient | undefined;
let terminal: vscode.Terminal | undefined;

function config(): vscode.WorkspaceConfiguration {
  return vscode.workspace.getConfiguration("hulk");
}

function hulkPath(): string {
  return config().get<string>("path") || "hulk";
}

/** Starts `hulk lsp`, which publishes the errors of the open programs. */
async function startClient(context: vscode.ExtensionContext): Promise<void> {
  if (!config().get<boolean>("lsp.enable", true)) {
    return;
  }

  const serverOptions: ServerOptions = {
    command: hulkPath(),
    args: ["lsp"],
  };
  const clientOptions: LanguageClientOptions = {
    documentSelector: [
      { scheme: "file", language: "hulk" },
      { scheme: "untitled", language: "hulk" },
    ],
  };

  client = new LanguageClient("hulk", "HULK Language Server", serverOptions, clientOptions);
  try {
    await client.start();
  } catch (error) {
    client = undefined;
    const choice = await vscode.window.showWarningMessage(
      `Could not start the HULK language server with "${hulkPath()} lsp": install rusty-hulk ` +
        "(cargo install --path .) or set hulk.path. Highlighting still works.",
      "Open Settings"
    );
    if (choice === "Open Settings") {
      vscode.commands.executeCommand("workbench.action.openSettings", "hulk.path");
    }
  }
}

async function stopClient(): Promise<void> {
  if (client) {
    const stopping = client;
    client = undefined;
    await stopping.stop();
  }
}

function quote(arg: string): string {
  if (process.platform === "win32") {
    return `"${arg}"`;
  }
  return `'${arg.replace(/'/g, `'\\''`)}'`;
}

/** Saves the active HULK file and runs `hulk <args> <file>` in the HULK terminal. */
async function runHulk(args: string[]): Promise<void> {
  const editor = vscode.window.activeTextEditor;
  if (!editor || editor.document.languageId !== "hulk") {
    vscode.window.showErrorMessage("Open a .hulk file first");
    return;
  }
  const document = editor.document;
  if (document.isUntitled) {
    vscode.window.showErrorMessage("Save the file before running it");
    return;
  }
  if (document.isDirty && !(await document.save())) {
    return;
  }

  if (!terminal || terminal.exitStatus !== undefined) {
    terminal = vscode.window.createTerminal("HULK");
  }
  terminal.show(true);
  const command = [hulkPath(), ...args, document.uri.fsPath].map(quote).join(" ");
  terminal.sendText(command);
}

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  context.subscriptions.push(
    vscode.commands.registerCommand("hulk.run", () => {
      const backend = config().get<string>("backend");
      return runHulk(backend ? ["run", "--backend", backend] : ["run"]);
    }),
    vscode.commands.registerCommand("hulk.compile", () => runHulk(["compile"])),
    vscode.commands.registerCommand("hulk.showCil", () => runHulk(["cil"])),
    vscode.commands.registerCommand("hulk.showMips", () => runHulk(["mips"])),
    vscode.commands.registerCommand("hulk.showAsm", () => runHulk(["asm"])),
    vscode.commands.registerCommand("hulk.restartServer", async () => {
      await stopClient();
      await startClient(context);
    }),
    vscode.workspace.onDidChangeConfiguration(async (event) => {
      if (event.affectsConfiguration("hulk.path") || event.affectsConfiguration("hulk.lsp.enable")) {
        await stopClient();
        await startClient(context);
      }
    }),
    vscode.window.onDidCloseTerminal((closed) => {
      if (closed === terminal) {
        terminal = undefined;
      }
    })
  );

  await startClient(context);
}

export function deactivate(): Thenable<void> | undefined {
  return client?.stop();
}
