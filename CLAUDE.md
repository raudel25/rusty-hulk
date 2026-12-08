# rusty-hulk

A compiler for HULK, the teaching language of MatCom (University of Havana),
written in Rust. The language reference for this project is
`docs/LANGUAGE.md`; the official specification is
`pages/appendix-hulk-syntax.qmd` in https://github.com/matcom/hulk.

## Commands

```sh
cargo build                      # regenerates the parser if the grammar changed
cargo test                       # parser, semantic, program and internal tests
HULK_BLESS=1 cargo test --test programs_test   # write the expected output of tests/programs
cargo run -- compile file.hulk   # parse and type check a program
cargo run -- run file.hulk       # compile to CIL and run in the VM
cargo run -- run --backend interpreter file.hulk   # run with the interpreter
cargo run -- cil file.hulk       # print the CIL of a program
cargo run -- mips file.hulk      # print the MIPS assembly of a program
cargo run -- run --backend mips file.hulk          # run it with SPIM
cargo run -- build file.hulk     # native executable (ARM64 or x86-64)
cargo run -- asm file.hulk       # print the native assembly
cargo run -- fmt file.hulk       # format a program in place (--check to only report)
cargo run -- lsp                 # language server (stdio), used by editors
cd editors/vscode && yarn install && yarn package   # VS Code extension (.vsix)
```

The AST and the parser are a separate crate of the workspace,
`crates/hulk_syntax`, because the generated `grammar.rs` is about 40 MB of
Rust: it is only compiled when the grammar or the AST change, never for the
tests or the rest of the compiler. Regenerating and compiling it takes about
20 seconds locally (much more in CI, which caches it). In `Cargo.toml`,
`opt-level = 3` in the `build-override` of the dev and release profiles keeps
the generation from taking minutes and `debug = false` for `hulk_syntax` halves the compilation; do not
remove them. The main crate reexports `hulk_ast` and `hulk_parser`, so they
keep their paths (`crate::hulk_ast::Expr`).

## Layout

```
crates/hulk_syntax/src/
  hulk_parser/grammar.lalrpop   LALRPOP grammar (LR(1)), with error recovery
  hulk_parser/helper.rs         AST builders used by the grammar
  hulk_ast/                     AST: Node, Expr, DecType, DecFunc, DecVar...
src/
  hulk_visitor/                 NodeVisitor and ExprVisitor traits
  hulk_macros/                  macro expansion, before the semantic check
  hulk_semantic_check/
    hulk_semantic_check.rs      pipeline (check, semantic_check, main_type)
    checked_program.rs          CheckedProgram: expression types, calls, layouts
    layouts.rs                  type layouts for the CheckedProgram
    semantic_context/           types, functions, variable scopes, builtins
    semantic_visitor/           the visitors (see below)
  hulk_backend/                 Backend trait: executes checked programs
  hulk_cil/                     CIL: ir, lower (CheckedProgram -> CIL), optimize, printer, vm
  hulk_mips/                    CIL -> MIPS32 (codegen.rs) and its runtime (runtime.s)
  hulk_native/                  CIL -> ARM64 (arm64.rs) and x86-64 (x86_64.rs), runtime.c
  hulk_backend/math.rs          sin, cos, exp, log, ^, % and number digits, mirrored by runtime.s
  hulk_interpreter/             tree-walking interpreter, reference of the tests
  hulk_cli.rs                   CLI commands (compile, run); backend() picks the Backend
  hulk_fmt/                     formatter: printer.rs (AST -> Doc, precedence, comments), doc.rs (layout)
  hulk_lsp.rs                   `hulk lsp`: diagnostics (UTF-16 positions) and formatting
tests/
  parser_test.rs                parser tests
  semantic_test.rs              semantic tests (error messages, inferred types)
  programs_test.rs              runs tests/programs with every Backend
  programs/                     name.hulk + name.out (output) / name.err (runtime error)
  cil_test.rs                   snapshots of the CIL text
  mips_test.rs                  the MIPS collector frees memory (small heap)
  native_test.rs                the native collector, and hulk build
  fmt_test.rs                   the style of hulk fmt; every program of tests/programs formats
  lsp_test.rs                   positions, diagnostics and a session with hulk lsp
editors/vscode/                 VS Code extension: TextMate grammar, snippets, LSP client, commands
docs/LANGUAGE.md                the HULK dialect implemented, and its decisions
```

## Semantic pipeline

`hulk_semantic_check::check` runs, in order:

0. `hulk_macros::expand`: replaces the invocations of macros by their bodies
   (a syntactic pass on a copy of the program, which the `CheckedProgram`
   then owns). After it, no `Node::Macro`, `Expr::BlockCall`, `Expr::Symbol`
   or `Expr::Match` remains, so the visitors and backends treat them as
   errors.
1. `TypeCollector`: registers type and protocol names.
2. `FunctionCollector`: registers signatures, parents (`Object` by default) and
   constructors. Then inheritance cycles are detected, inherited constructor
   arguments are resolved and protocols are collected structurally.
3. `TypeInference` (only if there were no errors so far), with three passes:
   - `Collect`: declarations only.
   - `Infer`: visits the strongly connected components of the dependency graph
     (`dependency_graph.rs`, Tarjan) in dependency order, repeating each one
     until its signatures stop changing (at most `MAX_ITERATIONS`).
   - `Check`: one last visit; errors are only reported here (`report`). Errors
     about types that cannot be inferred are dropped for nodes that have other
     errors or depend on one that has them (`dependents_of`). This pass also
     records the type of every expression and how every call is resolved.
4. `build_layouts` (`layouts.rs`): attribute and method layouts of every
   type. `check` returns all of it as a `CheckedProgram`, the input of the
   backends.

Inference rules worth knowing before changing `type_inference.rs`:

- Variable states (`InferenceState`) are `Equal`, `Parent` (lower bound),
  `Child` (upper bound) and `Between(upper, lower)`; `replace` only moves them
  monotonically, which is what makes the iteration terminate.
- Arguments are inferred from their use in the body only, never from calls.
- Return types only grow (joined with `minimum_subtype`).
- Properties and methods live in separate namespaces: property states are in
  `property_context`, methods in the type's functions.
- `self` and `base` are not keywords; `is_method_self` tells the real `self`
  from a variable that hides it.

## MIPS

The MIPS backend needs SPIM: `brew install spim`. The native backends need
`cc` (ARM64 on Apple Silicon; x86-64 on Linux, or on macOS through Rosetta).
The program suite skips the backends this machine cannot run.
`src/hulk_backend/math.rs`, the math of `src/hulk_mips/runtime.s` and
`src/hulk_native/runtime.c` must do the same operations in the same order, so
every backend prints the same digits; change them together. The C runtime is
compiled with `-ffp-contract=off` for the same reason.

## Garbage collector

The CIL virtual machine and the MIPS runtime collect garbage with mark-sweep
at safepoints (see "Memory" in `docs/LANGUAGE.md`). The rules that keep it
correct:

- In the virtual machine, every live `Word` must be in a `Frame` at a
  safepoint; natives never collect.
- In `runtime.s`, the stack stays 8-aligned (frames of multiples of 8), and a
  function that calls HULK code (toString through the dispatch) keeps a tagged
  copy of the pointers it needs afterwards in an 8-aligned slot of its frame.
  Raw blocks (the elements of a vector) are allocated with `rt_alloc_raw`.
- The `cil-gc-stress` and `mips-gc-stress` backends of the program suite
  catch missing roots. To check that a test catches a bug, break the
  collector on purpose and see it fail.

## Branches, CI and releases

- `develop` is the working branch. `main` only receives releases.
- `.github/workflows/ci.yml`: build and tests on Linux and macOS, on every
  push (except `main`) and on every pull request. It is also called by the
  release workflow.
- `.github/workflows/release.yml`: on every push to `main`, if the version in
  `Cargo.toml` has no tag yet, it runs the tests, builds the `hulk` binary for
  Linux (x86-64) and macOS (ARM64) in `--release`, and publishes the GitHub
  release `vX.Y.Z` with those packages (tar.gz), the VS Code extension
  (`hulk-X.Y.Z.vsix`, which has the version of the compiler) and the notes of
  that version from `CHANGELOG.md`.
- To release, use the `/release` skill (`.claude/skills/release/`) or
  `scripts/release.sh <major|minor|patch|X.Y.Z> [--dry-run]` from a clean
  `develop` in sync with origin. The script bumps the version (also in
  `editors/vscode/package.json`), dates the
  changelog, runs the tests, merges `develop` into `main` and pushes both.
  Always confirm with the user before running it without `--dry-run`.
- Keep `## [Unreleased]` in `CHANGELOG.md` up to date as changes land: it
  becomes the release notes.

## Conventions

- Error messages are plain sentences without a final period, e.g.
  `Argument x of function f must be Number, got String`. Tests assert them
  exactly, so update `tests/semantic_test.rs` when changing one.
- Runtime behavior is tested with programs in `tests/programs`, not with Rust
  tests, so every backend runs the same suite: the interpreter and the CIL
  must produce the same output and errors. Review blessed files (written from
  the interpreter) before committing them.
- Every semantic check gets a test, plus a test of a valid program that must
  not report it (false positives matter as much as missed errors).
- When the specification decides something, follow it and cite the line in
  `docs/LANGUAGE.md`; when it does not, record the decision there.
- When the tokens or keywords of `grammar.lalrpop` change, update
  `editors/vscode/syntaxes/hulk.tmLanguage.json` (and the snippets if the
  syntax of a construct changes).
- The formatter prints the AST, which has no parentheses or comments: the
  precedence levels of `src/hulk_fmt/printer.rs` mirror the grammar, and the
  comments are scanned from the source and put back between the lines of
  programs, blocks, types, protocols and matches. `format` reparses its
  output and refuses it unless the AST and the comments are the same, so a
  grammar change that the printer does not follow shows up as an error in
  `fmt_test.rs` instead of a changed program.
- Grammar changes must not introduce LR conflicts; prefer duplicating a
  precedence level (see the `*Tail` rules) over ambiguity.
- Commit messages are short and lowercase, describing the change.
- Record user-visible changes in `CHANGELOG.md`.
