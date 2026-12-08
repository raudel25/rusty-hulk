# Changelog

All notable changes to this project are documented here. The format is based
on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.2.0] - 2026-12-07

### Added

- `hulk lsp`: a language server that shows the parser and semantic errors of
  a program while it is edited.
- `hulk fmt [--check] [--indent <n|tab>] <file>...`: a formatter. Four
  spaces of indentation by default (editors use their own), lines of up to
  80 columns, only the parentheses the precedence needs, and the comments and
  blank lines of the source. It checks that the formatted program parses to
  the same AST before writing it. `hulk lsp` formats too.
- A VS Code extension (`editors/vscode`): syntax highlighting, snippets, the
  errors from `hulk lsp`, formatting (Format Document, or format on save),
  and commands to run a file or show its CIL, MIPS or native assembly.
  Each release has it as `hulk-X.Y.Z.vsix`, with the version of `hulk`.

### Fixed

- Identifiers must start with a letter, as the specification says (L327):
  `_x` is the parser error `Identifier _x must start with a letter`.
- An argument returned by a function with a declared return type is inferred
  from it also when the body is a block, an `if` or a `let`:
  `function q(x): Number { x; }` infers `x: Number`, as `=> x` did.

## [0.1.0] - 2026-12-06

### Changed

- `hulk run` compiles to native code for the machine by default
  (`--backend native`), and falls back to the CIL virtual machine where there
  is no native target or no `cc`; `--backend cil` keeps the virtual machine.
  The executable is reused while the program does not change, since macOS
  takes about half a second to check a new one the first time it runs.
- The AST and the parser are a crate of their own (`crates/hulk_syntax`), so
  the large generated parser is only compiled when the grammar changes: the
  CI caches it, and changing the compiler rebuilds in half the time.
- The CIL virtual machine resolves locals, labels, functions, methods and
  attributes when it loads a program, instead of looking them up by name: it
  runs about 4 times faster.
- The command is `hulk` (`cargo install --path .` installs it).
- Numbers are printed with up to 15 significant digits, like `%.15g`
  (`0.1 + 0.2` is `0.3`), and `sin`, `cos`, `exp`, `log`, `^` and `%` use the
  same algorithm in every backend, so all of them print the same.
- A loop with no iterations is `null`, which can be printed, compared and
  tested with `is`; only arithmetic, conditions, indexing and methods other
  than `Object`'s fail with it.
- The order of the types a type conforms to is sorted, so the CIL is stable.
- `hulk` without arguments shows the help instead of compiling `./main.hulk`.
- The help texts are embedded in the binary, so `hulk --help` works from any
  directory.
- The semantic check returns a `CheckedProgram` with the type of every
  expression, how every call is resolved and the layout of every type, and
  the backends receive it instead of the AST.
- `is` and `as` with protocols and function types use the conformance of the
  semantic check, instead of only comparing method names and arities.
- Errors about types that cannot be inferred are no longer hidden by any other
  error in the program, only by errors in the same declaration or in the ones
  it depends on.

### Added

- Releases on GitHub with the `hulk` binary for Linux (x86-64) and macOS
  (Apple Silicon), published from `main` by `scripts/release.sh`.
- Native backends: ARM64 (Apple Silicon) and x86-64 (Linux, and macOS through
  Rosetta), generated from the CIL and linked with a runtime in C.
  `hulk build` makes an executable, `hulk asm` prints its assembly and
  `hulk run --backend arm64|x86-64` runs a program. The CI tests them on Linux
  and macOS.
- Macros (`def`), expanded before the semantic check: body blocks
  (`repeat(3) { ... }`), symbolic arguments (`@x`), placeholders (`$iter`),
  sanitized variables and pattern matching with `match`.
- The `Enumerable` protocol (`iter(): Iterable`): `for` and generators over an
  enumerable iterate the iterable its `iter()` returns.
- `size()` on strings: the number of characters.
- Continuous integration with GitHub Actions, running every test with SPIM.
- Optimizer on the CIL, used by the CIL and MIPS backends: copy propagation,
  constant and branch folding, removal of unreachable code and of dead code
  with liveness analysis. `hulk cil` prints the optimized CIL.
- Errors show the line of the source with the span underlined.
- Mark-sweep garbage collector in the CIL virtual machine and the MIPS
  runtime, at safepoints, with a stress mode that the program suite also runs.
  The MIPS heap is a 64 MB arena; exhausting it is `Out of memory`.
- MIPS backend: `hulk mips` prints MIPS32 assembly for SPIM, with a runtime
  written by hand, and `hulk run --backend mips` runs it. The program suite
  runs with it when `spim` is installed.
- Compilation to CIL, a three-address code after the BANNER IR of the HULK
  book, with 64-bit NaN-boxed values, and a virtual machine that runs it.
  `hulk run` uses it, and `hulk cil` prints the CIL of a program.
- `hulk run --backend interpreter` runs a program with the interpreter instead
  of the CIL.
- Tree-walking interpreter: `hulk run` executes programs, reporting runtime
  errors (invalid casts, indexes out of range, stack overflow) with their
  position. The CLI runs it through the `Backend` trait, so a compiler can
  replace it.
- `tests/programs`: HULK programs with their expected output or runtime
  error, run with every backend.
- Keyword expressions (`let`, `if`, `while`, `for`) as the last operand of an
  operator, as in `total + if (c) 1 else 0`.
- Generator vectors with a single bar, `[x ^ 2 | x in range(1, 10)]`.
- Functions and lambdas can be passed where a functor protocol (with an
  `invoke` method) is expected, and untyped lambda arguments take their types
  from the expected functor.
- Structural conformance between protocols.
- Return type annotations in lambdas, `(x: Number): Boolean => x > 0`. A
  declared return type also infers untyped returned arguments, in lambdas and
  functions.
- `base(args)` in methods, calling the closest inherited implementation.
- Builtin `Range` type, returned by `range` and implementing `Iterable` and
  `Number*`.
- Builtin functions `print`, `sqrt`, `sin`, `cos`, `exp`, `log`, `rand` and
  `range`, and the constants `PI` and `E`.
- `size()` method on vectors.
- Type inference of return types, method calls, properties and `self`, ordered
  by a dependency graph of strongly connected components so that recursive and
  later-declared functions are inferred.
- Inherited constructor arguments: a type without arguments that passes none to
  its parent takes its parent's arguments.
- Semantic errors for:
  - undefined variables, functions and types, and instantiating protocols or
    `Number`, `String` and `Boolean`;
  - wrong number or type of arguments in calls, `new`, `inherits` and `base`,
    and calling non-callable values;
  - values that do not conform to annotations, declared return types or
    assigned variables, properties and vector elements;
  - invalid operand types, non-`Boolean` conditions, iterating non-iterables
    and invalid indexing;
  - invalid assignment targets (`self`, `PI`, `E`, functions, methods);
  - missing methods and properties, private properties used outside their
    type (including inheritors) and methods used without calling them;
  - inheriting from `Number`, `String` or `Boolean`, overrides with a different
    signature, protocol extensions that break variance, untyped protocol
    methods and duplicated arguments;
  - types that cannot be inferred.
- `docs/LANGUAGE.md`, the reference of the implemented dialect.

### Changed

- Clearer parser errors, reported where the problem is: `let` without `in`, `if`
  without `else`, a missing right operand of `+` or `-`, a missing expression
  after `,`, and unclosed `(` and `[`.

- Arguments without annotation are inferred only from their use in the body of
  their function, never from calls.
- Variables and properties without annotation take the type of their
  initializer, so assigning another type later is an error.
- `==`, `!=`, `<`, `<=`, `>` and `>=` only accept `Number`.
- Untyped operands of `@` and `@@` are inferred as `String`.
- `Iterable` only requires `next()` and `current()`; `reset()` was removed.
- `let` with several variables binds each one in a new scope, so later
  variables see earlier ones.
- `is` can be used in conditions, and the right side of `:=` can be any
  expression.
- Properties and methods are in separate namespaces.
- Types without `inherits` inherit from `Object`.
- The parser is generated with an optimized `lalrpop`, which cuts the build
  from minutes to seconds.

### Removed

- The `Comparable` protocol.

### Fixed

- The MIPS backend ignores the banner that SPIM 8.0 prints even with `-quiet`.
- Strings with characters outside ASCII are emitted as bytes in MIPS, since
  SPIM 8.0 hangs reading them inside `.asciiz`.
- A sign can follow any operator (`2 ^ -2`, `2 * -3`, `1 - -2`); it was only
  accepted at the start of a sum. Signs bind looser than `^`: `-2 ^ 2` is `-4`.
- Inheritance cycles are reported at the declaration of their first type,
  once and in a stable order, with the path that closes them
  (`Inheritance cycle: A -> B -> A`). Before, they had no position and could
  include types that only inherit from the cycle.
- The properties and methods of a type were stored in reverse order, so
  property initializers ran from last to first.
- Protocols and function values did not conform to `Object`.
- Crash on programs with an `if` whose branches have different types, a vector
  literal or a protocol declaration.
- Crash when declaring a variable (double borrow of a scope).
- Crash when a type inherits from an undefined type with arguments.
- Only the first method of each type or protocol was registered.
- Function arguments were stored in a hash map and lost their order.
- Argument variance in protocol conformance was inverted.
- Inference bounds (`Between`) were inverted, and unrelated lower bounds were
  not joined.
- Inferred types were stored in the wrong scope, and undefined variables were
  silently declared.
- Functions declared after a protocol with `extends` were registered as
  methods of that protocol.
- Lambdas with different signatures were considered the same type.
- Function values were shown as `system` in error messages; they are now named
  after their signature.
