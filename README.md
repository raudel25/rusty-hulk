# rusty-hulk

[![CI](https://github.com/raudel25/rusty-hulk/actions/workflows/ci.yml/badge.svg)](https://github.com/raudel25/rusty-hulk/actions/workflows/ci.yml)

A compiler for [HULK](https://github.com/matcom/hulk), the teaching language
of MatCom (University of Havana), written in Rust. It follows the path of the
HULK book: from source to a type-checked program, to CIL (the book's BANNER
three-address code), to MIPS32 assembly and native ARM64 and x86-64 code,
with a garbage collector.

```
             parser            semantic check            lowering            code generation
 .hulk  ─────────────▶  AST  ─────────────────▶ checked ──────────▶  CIL  ─────────────────▶ MIPS32 (SPIM)
                                 (inference)    program                │   ─────────────────▶ ARM64 / x86-64
                                                   │                   ▼                      (default)
                                                   ▼               CIL virtual
                                              interpreter          machine
```

## Features

- **The core of HULK**: expressions, `let`, `if`/`elif`/`else`, `while`,
  `for`, functions, types with inheritance and `base`, protocols, vectors and
  generators, `is`/`as`, and the builtins (`print`, `sqrt`, `sin`, `cos`,
  `exp`, `log`, `rand`, `range`, `PI`, `E`).
- **Functors and lambdas**: functions as values, closures, and conformance of
  functions to protocols with an `invoke` method.
- **Enumerables** (`iter()`) and **macros**, expanded at compile time: body
  blocks, symbolic arguments, placeholders, hygienic variables and pattern
  matching with `match`.
- **Type inference** of variables, arguments, return types and properties,
  with clear error messages and their position.
- **Five backends** that behave exactly alike, down to the digits they print
  and the position of runtime errors:
  - a tree-walking **interpreter**, the reference of the tests;
  - **CIL**, a three-address code with `.TYPES`, `.DATA` and `.CODE`, run in a
    virtual machine (the default when there is no native target or no `cc`);
  - **MIPS32** assembly with a hand-written runtime, run with SPIM;
  - native **ARM64** and **x86-64** executables, linked with a runtime in C
    (the default, for the architecture of the machine):
    `hulk build program.hulk && ./program`.
- **64-bit NaN-boxed values** in CIL and MIPS: numbers are plain doubles, and
  booleans, pointers and `null` live in the NaN space.
- **An optimizer on the CIL**: copy propagation, constant folding and dead
  code elimination with liveness analysis, for both compiled backends.
- **Mark-sweep garbage collector** in the CIL virtual machine and the MIPS
  runtime.

## Getting started

Each [release](../../releases) has the `hulk` binary for Linux (x86-64) and
macOS (Apple Silicon): unpack it and put `hulk` in your `PATH`. The native
backends need a C compiler (`cc`); without it, `hulk run` uses the CIL
virtual machine.

To build it from source, you need [Rust](https://www.rust-lang.org/tools/install) and a C compiler
(`cc`), which the native backends use. The MIPS backend also needs the SPIM
simulator:

```sh
brew install spim        # macOS; on Linux, your package manager's spim
```

Build and run the tests:

```sh
cargo build
cargo test               # skips the MIPS backend if spim is not installed
```

Install the `hulk` command, or use `cargo run --` in its place:

```sh
cargo install --path .
```

### VS Code

The [HULK extension](editors/vscode) adds highlighting, snippets, the errors
of the program while you type and formatting (from `hulk lsp`), and commands
to run a file.
It needs the `hulk` command installed as above. Each
[release](../../releases) has it as `hulk-X.Y.Z.vsix`:

```sh
code --install-extension hulk-X.Y.Z.vsix
```

Or build it from source:

```sh
cd editors/vscode
yarn install
yarn package                              # hulk-0.1.0.vsix
code --install-extension hulk-0.1.0.vsix
```

## Usage

```sh
hulk compile program.hulk                        # check a program
hulk run program.hulk                            # run it (native code)
hulk run --backend cil program.hulk              # in the CIL virtual machine
hulk run --backend interpreter program.hulk      # with the interpreter
hulk run --backend mips program.hulk             # compiled to MIPS, with SPIM
hulk cil program.hulk                            # print its CIL
hulk mips program.hulk > program.s               # print its MIPS assembly
hulk build program.hulk && ./program             # native executable
hulk asm program.hulk                            # print its native assembly
hulk fmt program.hulk                            # format it (--check to only report)
hulk lsp                                         # language server, for editors
hulk --help run                                  # help of a command
```

## Example

```hulk
protocol Speaker {
    speak(): String;
}

type Animal(name: String) {
    name = name;
    speak(): String => "...";
    describe(): String => self.name @@ "says" @@ self.speak();
}

type Dog inherits Animal {
    speak(): String => "woof";
}

function fib(n: Number): Number => if (n < 2) n else fib(n - 1) + fib(n - 2);

let pets = [new Dog("Rex"), new Animal("Tom")] in {
    for (pet in pets) print(pet.describe());
    print([fib(n) | n in range(0, 10)]);
    print(pets[0] is Speaker);
    print(sqrt(2) / 2);
};
```

With any backend:

```
Rex says woof
Tom says ...
[0, 1, 1, 2, 3, 5, 8, 13, 21, 34]
true
0.707106781186548
```

Errors are reported with their position:

```
$ hulk run broken.hulk
Runtime error at line 1, column 28: Index 5 out of range for vector of size 3
  |
1 | let v = [1, 2, 3] in print(v[5]);
  |                            ^^^^
```

And `hulk cil` shows what the program is compiled to:

```
function Dog.speak {
    PARAM self ;
    LOCAL t0 ;
    t0 = LOAD s2 ;
    RETURN t0 ;
}
```

## Tests

- `tests/programs/`: HULK programs with their expected output (`.out`) or
  runtime error (`.err`), run with **every backend**: the interpreter, CIL,
  MIPS, and CIL and MIPS with the garbage collector in stress mode. Write the
  expected files of a new program with
  `HULK_BLESS=1 cargo test --test programs_test`, and review them.
- `tests/semantic_test.rs` and `tests/parser_test.rs`: error messages and
  inferred types.
- `tests/cil_test.rs`: the format of the CIL; `tests/mips_test.rs`: the MIPS
  collector frees memory.

GitHub Actions runs all of them on every push to `main` and every pull
request (`.github/workflows/ci.yml`), on Linux (x86-64 and MIPS) and on macOS
with Apple Silicon (ARM64, x86-64 through Rosetta and MIPS).

## Project layout

```
crates/hulk_syntax/     the AST and the LALRPOP grammar, in their own crate
src/
  hulk_semantic_check/  type collection, inference and checking; CheckedProgram
  hulk_backend/         the Backend trait, number formatting and shared math
  hulk_interpreter/     tree-walking interpreter
  hulk_cil/             CIL: lowering, optimizer, printer and virtual machine
  hulk_mips/            MIPS32 code generation and its runtime (runtime.s)
  hulk_native/          ARM64 and x86-64 code generation and its runtime (runtime.c)
  hulk_cli.rs           the commands
  hulk_fmt/             the formatter (hulk fmt)
  hulk_lsp.rs           the language server (hulk lsp)
editors/vscode/         the VS Code extension
docs/LANGUAGE.md        the HULK dialect implemented, CIL, MIPS and memory
CLAUDE.md               notes for working on the code
CHANGELOG.md            what changed
```

## Documentation

[`docs/LANGUAGE.md`](docs/LANGUAGE.md) describes the language as implemented,
with references to the official specification and every decision where the
specification is silent, plus the design of CIL, the MIPS backend and the
garbage collector.

## Development

- `develop` is the working branch and `main` holds the released versions.
- GitHub Actions builds and tests every push and pull request on Linux and
  macOS.
- A push to `main` publishes the release: the version in `Cargo.toml` becomes
  the tag `vX.Y.Z`, with the `hulk` binary for Linux and macOS, the VS Code
  extension and the notes of that version from the changelog.
- Releases are made with `scripts/release.sh <major|minor|patch|X.Y.Z>
  [--dry-run]` from `develop` (or the `/release` skill in Claude Code).
  Changes are recorded in the `[Unreleased]` section of `CHANGELOG.md` as
  they land.

## License

[MIT](LICENSE)
