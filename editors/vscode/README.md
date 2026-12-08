# HULK for VS Code

Support for [HULK](https://github.com/matcom/hulk), the teaching language of
MatCom, with the [rusty-hulk](https://github.com/raudel25/rusty-hulk) compiler.

- Syntax highlighting, comments, brackets and indentation for `.hulk` files.
- Snippets: `type`, `protocol`, `function`, `let`, `if`, `while`, `for`,
  `def`, `match`, generators and lambdas.
- Parser and semantic errors while you type, from `hulk lsp`.
- Formatting with `hulk fmt`'s style and the indentation of the editor (its
  tab size, with spaces or tabs): **Format Document** (Shift+Alt+F, ⇧⌥F on
  macOS), or
  on save with `"[hulk]": { "editor.formatOnSave": true }` in the settings.
- Commands (palette and the ▶ button): **HULK: Run File**, **Compile File**,
  **Show CIL**, **Show MIPS**, **Show Native Assembly** and **Restart
  Language Server**. They run `hulk` in a terminal.

## Requirements

The `hulk` binary of rusty-hulk, in the `PATH` or in `hulk.path`:

```sh
cargo install --path .     # in the rusty-hulk repository
```

Without it the highlighting and the snippets still work.

## Settings

| Setting           | Default  | Description                                           |
| ----------------- | -------- | ----------------------------------------------------- |
| `hulk.path`       | `"hulk"` | Path to the `hulk` binary                             |
| `hulk.backend`    | `""`     | `--backend` of Run File (`native`, `cil`, `interpreter`, `mips`...) |
| `hulk.lsp.enable` | `true`   | Show the errors while editing                         |

## Development

```sh
cd editors/vscode
yarn install
yarn compile             # bundles src/extension.ts into out/extension.js
yarn package             # hulk-X.Y.Z.vsix
code --install-extension hulk-0.1.0.vsix
```

Or open `editors/vscode` in VS Code and press F5 to start an Extension
Development Host. The grammar in `syntaxes/hulk.tmLanguage.json` follows the
lexer of `crates/hulk_syntax/src/hulk_parser/grammar.lalrpop`: update both
together.
