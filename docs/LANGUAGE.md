# The HULK language in rusty-hulk

This document describes the dialect of HULK that rusty-hulk implements. The
reference is the official specification, `pages/appendix-hulk-syntax.qmd` in
https://github.com/matcom/hulk; references like (L711) point to lines of that
file. Where the specification is silent or ambiguous, the choice made here is
marked as a **decision**.

Status: the front end (parser and semantic analysis) covers the core language.
`hulk run` compiles programs to native ARM64 or x86-64 code (or, where it
cannot, to CIL run in a virtual machine), `hulk run --backend mips` compiles
them to MIPS32 assembly for SPIM, and `hulk build` compiles them to native
executables (see
[Execution](#execution), [CIL](#cil), [MIPS](#mips) and
[Native code](#native-code)).

## Programs

A program is a sequence of function, type and protocol declarations followed by
a single main expression, terminated by `;`:

```hulk
function square(x: Number): Number => x ^ 2;

print(square(4));
```

Comments are `// line` and `/* block */`. Identifiers start with a letter,
followed by letters, digits and `_` (L327): `x_1` is a name, `_x` is the
error `Identifier _x must start with a letter`.

## Expressions

### Literals

- Numbers: `42`, `3.14`, `1e10`.
- Strings: `"hello"`, with the escapes `\"`, `\\`, `\n`, `\t`, `\r`. Single
  quotes (`'hello'`) are also accepted. `s.size()` is the number of
  characters of a string (**decision**: the specification gives strings no
  methods, L72; characters, not bytes, so `"año".size()` is `3`).
- Booleans: `true`, `false`.
- Vectors: `[1, 2, 3]` and generators `[x ^ 2 | x in range(1, 10)]` (the
  `[expr || x in iterable]` form is accepted too).

### Operators

From lowest to highest precedence:

| Operators | Operands | Result |
|---|---|---|
| `@` `@@` (concatenation, `@@` adds a space) | `String` or `Number` | `String` |
| `\|` | `Boolean` | `Boolean` |
| `&` | `Boolean` | `Boolean` |
| `!` (prefix) | `Boolean` | `Boolean` |
| `==` `!=` `<` `<=` `>` `>=` | `Number` | `Boolean` |
| `+` `-` | `Number` | `Number` |
| `*` `/` | `Number` | `Number` |
| prefix `-` `+` | `Number` | `Number` |
| `^` `%` | `Number` | `Number` |

A sign can follow any operator, including another sign: `2 * -3`,
`1 - -2`, `2 ^ -2`. It binds looser than `^`, so `-2 ^ 2` is `-(2 ^ 2)`, `-4`.

**Decision:** `==` and `!=` only compare numbers. The specification lists them
as "arithmetic comparison operators" (L365) and does not define equality for
other types.

The last operand of an operator chain can be a keyword expression (`let`, `if`,
`while`, `for`), which extends as far to the right as possible:

```hulk
total := total + if (x > 0) 1 else 0;   // total + (if (x > 0) 1 else 0)
1 + if (c) 2 else 3 + 4;                 // 1 + (if (c) 2 else (3 + 4))
```

The head of a generator is parsed without a top-level `@` or keyword
expression; use parentheses for those: `[(a @ b) | x in xs]`.

### Blocks

`{ e1; e2; ...; en; }` evaluates each expression and has the value and type of
the last one.

### Variables

```hulk
let a = 6, b = a * 7 in print(b);
```

Each variable is bound in a new scope, so later variables see the earlier ones
(L227), and a variable can hide another with the same name. `x := value`
assigns an existing variable and returns `value`.

### Conditionals and loops

```hulk
if (x > 0) "positive" elif (x < 0) "negative" else "zero";
while (i < 10) i := i + 1;
for (x in range(0, 10)) print(x);
```

`else` is mandatory. `while` and `for` have the type of their body (L711).
`for` works on any value that implements `Iterable`.

### Type tests

`e is T` tests the dynamic type and returns a `Boolean`. `e as T` downcasts; it
is checked at run time (L665), so the compiler accepts any type.

## Functions

```hulk
function inline(x: Number): Number => x + 1;

function full(x: Number): Number {
    let y = x * 2 in y + 1;
}
```

Functions live in a single global namespace, without overloading, and can call
functions declared later (L148). Argument and return annotations are optional;
see [Type inference](#type-inference).

## Types

```hulk
type Point(x: Number, y: Number) {
    x = x;
    y = y;

    norm(): Number => sqrt(self.x ^ 2 + self.y ^ 2);
}

type ColoredPoint(x: Number, y: Number, color: String) inherits Point(x, y) {
    color = color;

    describe() => self.color @@ "point";
}

let p = new ColoredPoint(3, 4, "red") in print(p.norm());
```

- **Constructor arguments** are visible in property initializers and in the
  arguments passed to the parent, but not in methods (L508, L536).
- **Properties** need an initializer, which cannot use `self` or other
  properties. They are private: only the methods of the type that declares
  them can use them, through `self` (not even inheritors, L447).
- **Methods** are public and virtual. Inside them, `self` is the current object
  and `base(args)` calls the implementation of the same method in the closest
  ancestor that has one (L564). `self` and `base` are not keywords: a variable
  with that name hides them.
- A property and a method can share a name (the builtin `Range` has a `current`
  property and a `current()` method).
- **Inheritance:** every type inherits from `Object`. A type that declares no
  arguments and passes none to its parent takes its parent's arguments (L521):
  `type Knight inherits Person { }` is built with `new Knight(first, last)`. It
  is an error to inherit from `Number`, `String` or `Boolean` (L538).
- **Overriding** requires the exact same signature (L542).

## Protocols

```hulk
protocol Hashable {
    hash(): Number;
}

protocol Equatable extends Hashable {
    equals(other: Object): Boolean;
}
```

Protocol methods must be fully annotated (L867). A type implements a protocol
structurally, without declaring it: it must have every method, with arguments
that are supertypes (contravariant) and returns that are subtypes (covariant) of
the protocol's (L899).

A protocol that extends another adds methods, and can redefine inherited ones
under the same variance rule (L869, L901): the same number of arguments, of the
same type or higher, and a return of the same type or lower. That way every
type that conforms to it conforms to its parent.

## Iterables and vectors

```hulk
protocol Iterable {
    next(): Boolean;
    current(): Object;
}
```

`T*` is the protocol of iterables whose `current()` returns `T`. Any type with
`next()` and `current()` can be used in a `for`.

A collection that can be iterated many times implements `Enumerable`, whose
`iter()` gives a new iterable for every iteration (L990):

```hulk
protocol Enumerable {
    iter(): Iterable;
}

type Bag(size: Number) {
    size = size;
    iter(): Countdown => new Countdown(self.size);
}

for (x in new Bag(3)) print(x);   // let it = bag.iter() in while (it.next()) ...
```

A `for` or a generator over a value that is not iterable but has an `iter()`
returning an iterable goes through it, and its elements are the `current()` of
that iterable. **Decision:** whether to call `iter()` is decided by the static
type, so a value typed as `Enumerable` is enumerated even if it is iterable
too.

`T[]` is the type of vectors of `T`. Vectors implement `T*`, have
`size(): Number`, and support indexing `v[i]` (the index is a `Number`).

**Decision:** vector elements can be assigned, `v[i] := x`; the specification
does not say whether vectors are mutable. Vectors are invariant: `Dog[]` is not
a subtype of `Animal[]`.

## Functors and lambdas

These belong to the functors extension (L1093).

```hulk
function apply(f: (Number) -> Number, x: Number) => f(x);

apply((y: Number) => y * 2, 21);
```

Lambdas can annotate their arguments and, with parentheses, their return type:
`(x: Number): Boolean => x > 0`, `(x): Boolean => ...`, `(a, b): Number => ...`,
`(): Number => 1`.

`(A, B) -> R` is the type of values with an `invoke(a: A, b: B): R` method.
Global functions and lambdas can be used as values, and any object with an
`invoke` method can be called as `obj(args)`.

A function or lambda can be passed wherever a functor protocol (a protocol with
an `invoke` method) is expected, if its signature conforms to it (L1138):

```hulk
protocol NumberFilter { invoke(x: Number): Boolean; }

function count_when(numbers: Number*, filter: NumberFilter): Number {
    let total = 0 in {
        for (x in numbers) total := total + if (filter(x)) 1 else 0;
        total;
    };
}

count_when(range(0, 10), (x) => x % 2 == 0);
```

The untyped arguments of a lambda take their types from the expected functor
when the lambda is passed to a parameter or assigned to an annotated variable
(`let f: NumberFilter = (x) => ...`). Function values are named after their
signature in error messages, as in `(Number) -> Boolean`.

**Decision:** if the branches of an `if` are two functions with no common
ancestor and exactly one shared signature protocol, the `if` has that protocol
instead of `Object`, so the result can still be called.

## Macros

Macros (L1224) are expanded at compile time, before the semantic check: every
invocation is replaced by the body of the macro, and the result is checked
and compiled like any other code. `hulk cil` shows no trace of them.

```hulk
def repeat(n: Number, *expr: Object) =>
    let total = n in while (total > 0) { total := total - 1; expr; };

def swap(@a: Object, @b: Object) {
    let temp: Object = a in { a := b; b := temp; };
}

def count($iter: Number, n: Number, *expr: Object) {
    let iter: Number = 0, total: Number = n in
        while (total > 0) { total := total - 1; expr; iter := iter + 1; };
}

repeat(3) { print("hello"); };
swap(@x, @y);
count(i, 3) { print(i); };
```

- **Arguments** are interpolated as expressions (L1281): where the body uses
  `n`, the expression of the argument appears, and it is evaluated where and
  as often as it is used.
- `*expr` is the **body argument**, the block after the invocation:
  `repeat(3) { ... }`. The parentheses are required, even without arguments.
- `@a` is a **symbolic argument** (L1332): the invocation passes a variable,
  `@x`, and the body reads and assigns it.
- `$iter` is a **placeholder** (L1373): the invocation gives a name, `i`, to
  the variable that the body declares as `iter`, which the body block can use.
- **Sanitization** (L1318): every other variable the body declares (`let`,
  `for`, generators, lambda arguments) gets a fresh name (`total$3`), so it
  neither hides nor captures the variables of the invocation.
- **Pattern matching** (L1416): `match` picks, at compile time, the first
  `case` whose pattern has the structure of the expression, binding the
  pattern variables to its parts; `default` matches anything.

  ```hulk
  def simplify(e: Number) {
      match (e) {
          case (x + 0) => simplify(x);
          case (x * 1) => simplify(x);
          default => e;
      };
  }

  print(simplify((42 + 0) * 1));   // compiled as print(42)
  ```

  A pattern is a variable (`x` or `x: Number`), a literal, or `+ - * / ^ %`
  and `-` over patterns. Macros can use other macros and themselves; an
  expansion that nests more than 64 levels is an error.

**Decisions:**

- The types of the parameters and return of a macro, and of pattern
  variables, are not checked when expanding, since there are no types yet:
  the expanded code is checked instead, so a wrong argument is reported where
  the body uses it.
- The type of a pattern variable is a type name (`x: Number`): in
  `x: Number * y` the `*` is a product, not the iterable type `Number*`.
- `def`, `match`, `case` and `default` are keywords.

Expansion errors are semantic errors: a wrong number of arguments, a missing
or unexpected body block, a symbolic or placeholder argument that is not a
symbol or a name, `@x` or `match` outside of a macro, a `match` with no case
that fits and no `default`, an expansion too deep, and macros with the name of
another macro or of a function.

## Builtins

| Name | Signature |
|---|---|
| `print` | `(value: Object): Object` |
| `sqrt`, `sin`, `cos`, `exp` | `(x: Number): Number` |
| `log` | `(base: Number, x: Number): Number` |
| `rand` | `(): Number` |
| `range` | `(min: Number, max: Number): Range` (min inclusive, max exclusive) |
| `PI`, `E` | `Number` constants; they cannot be assigned |

The builtin `Range` type (L925) has the properties `min`, `max` and `current`,
and the methods `next(): Boolean` and `current(): Number`. It implements
`Iterable` and `Number*`.

The builtin types are `Object`, `Number`, `String`, `Boolean` and `Range`.
`Number`, `String` and `Boolean` cannot be instantiated with `new`.

**Decisions:**

- `print` returns `Object`; the specification does not give its type.
- `Object` has the methods `toString(): String`, `hash(): Number` and
  `equals(value: Object): Boolean`, although the specification says it has no
  public members (L512). They can be overridden with the same signature.
- The builtin `Indexable` protocol (with `getIndex` and `setIndex`) backs
  vector indexing; it is not in the specification.

## Type checking

`A` conforms to `B` (`A <= B`) when `A` is `B`, inherits from it, or implements
it if `B` is a protocol. A protocol conforms to another if every type that
conforms to it would conform to the other, even without `extends` (L909).
`Number`, `String` and `Boolean` only conform to themselves and `Object`.
Every value conforms to `Object`, including protocols and functions.

The type of an `if` is the lowest common ancestor of its branches, ultimately
`Object` (L711). Values must conform to:

- the annotation of the variable, property or loop variable they initialize;
- the declared return type of their function or method;
- the parameter they are passed to (in calls, `new`, `inherits` and `base`);
- the type of the variable, property or vector element they are assigned to.

## Type inference

Inference runs before checking (L699):

- **Variables and properties** without annotation take the type of their
  initializer (L721). Assigning a value of another type later is an error; to
  allow it, annotate the variable (`let a: Object = 1 in a := "s"`).
- **Arguments** without annotation take the most specific type consistent with
  their use in the body of their function (L723), never from the calls. For
  example, in `function f(x) => x + 1`, `x` is a `Number`.
- **Constructor arguments** are inferred from their use in the property
  initializers and in the arguments passed to the parent (L724). If the methods
  fix the type of a property, its initializer is refined with it.
- **Return types** without annotation take the type of the body. With an
  annotation, a returned untyped value is used as that type: in
  `function f(x): Number => x`, `x` is a `Number` (also for lambdas).
- An untyped operand of `@` or `@@` is inferred as a `String` ("in principle,
  only `String`" supports it, L769).
- Functions can be recursive, and can depend on functions declared later.

If a symbol's type cannot be inferred, it is an error (L703); the symbol must
be annotated. For example, `function f(x) => x;` cannot infer `x`.

Inferring `Object` is not an error: it is a legitimate result when the usage
justifies it, such as an `if` with branches of unrelated types (L711), an
argument only passed to `print` (L840), or a loop over a value annotated as
`Iterable` (L965). Only symbols with no information at all fail.

## Semantic errors

The compiler reports, with their position:

- undefined variables, functions, types and protocols; duplicated types,
  functions, methods and arguments; inheritance cycles;
- wrong number or type of arguments; calling something that is not callable;
- values that do not conform to an annotation, a return type or an assigned
  variable;
- invalid operand types, non-`Boolean` conditions, iterating a non-iterable,
  indexing a non-indexable or with a non-`Number`;
- invalid assignment targets: `self`, `PI`, `E`, functions, methods and
  anything that is not a variable, a property through `self` or a vector
  element;
- missing methods and properties, private properties used from outside their
  type, methods used without calling them;
- protocols that are instantiated or have untyped methods, inheriting from
  `Number`, `String` or `Boolean`, overrides with another signature, protocol
  extensions that break variance, `base` without an inherited implementation;
- symbols whose type cannot be inferred. They are usually a consequence of
  other errors, so they are not reported in a function, type or main
  expression that has other errors or depends, even transitively, on one that
  has them.

## Checked program

`hulk_semantic_check::check` returns a `CheckedProgram`
(`src/hulk_semantic_check/checked_program.rs`), which is what a backend
receives. Besides the AST, it has:

- the static type of every expression, keyed by the address of the `Expr`;
- how every call is resolved: a global function, a builtin, a method
  dispatched on the static type of the receiver, a `base` call to a known
  implementation, or a call to a value (`invoke`);
- the layout of every type and protocol: attributes with the inherited ones
  first, so an attribute has the same position in every descendant; methods
  with the inherited slots first, where an override only changes the
  implementation; constructor arguments; and the types it conforms to;
- the signatures of the global functions.

Types are referred to by name, as in the error messages.

## CIL

The compiler lowers programs to CIL, a three-address code after the BANNER IR
of the HULK book (`pages/appendix-banner.qmd`), with `.TYPES`, `.DATA` and
`.CODE` sections. `hulk cil file.hulk` prints it.

```
type Dog inherits Animal {
    attribute Animal.name ;
    method speak : Dog.speak ;
    conforms Animal, Dog, Object ;
}

function Dog.speak {
    PARAM self ;
    LOCAL t0 ;
    t0 = LOAD s1 ;
    RETURN t0 ;
}
```

**Values.** Every value is a 64-bit word, with NaN-boxing: a `Number` is an
`f64` as is, and Booleans, pointers and the null value are encoded in the NaN
space. The dynamic type of any word is known, so values never need to be
boxed, and protocols and functors work with any variance.

**Conventions.** Operands are locals; constants are loaded first
(`t0 = 1`). Generated names start with `$` and members have a `.`, which HULK
identifiers cannot contain, so they never clash with the program's names:

- `T.m` is the method `m` of `T`, with `self` as its first parameter, and
  `T.$init(self, args)` its constructor, which initializes the parent first.
  `T.a` is the attribute `a` declared in `T`; inherited attributes come first,
  so they keep their position.
- `$entry` is the main expression and global functions keep their names.
- A lambda is an object of a type `$LambdaN` with the variables it captures as
  attributes and an `invoke` method. Captured variables that are assigned
  somewhere live in a `$Cell`, shared by the lambda and its scope; the others
  are copied. A function used as a value is a `$Function_f` object.
- The runtime implements the builtins (`$sqrt`, `$concat`, `$push`...) and the
  methods of `Object` and vectors (`Object.toString`, `Vector.size`...).

**Instructions.** Besides the ones of BANNER (`ALLOCATE`, `GETATTR`,
`SETATTR`, `PARAM`, `CALL`, `VCALL`, `IF ... GOTO`, `LABEL`, `RETURN`,
`PRINT`, `LOAD`), the CIL has `ARRAY T[] n`, `GETINDEX`, `SETINDEX` and
`LENGTH` for vectors, `ISTYPE` and `CAST` for `is` and `as`, `SAME` for
identity, and `NULL`. `VCALL` dispatches on the dynamic type of its first
parameter, by method name.

## MIPS

`hulk mips file.hulk` prints the MIPS32 assembly of a program, for the SPIM
simulator (`brew install spim`); `hulk run --backend mips` runs it. It is
generated from the [CIL](#cil), and `src/hulk_mips/runtime.s` is its runtime,
written by hand.

**Values.** The 64-bit words of the CIL take 8 bytes, little-endian: the
low half at `+0` and the high half, with the NaN-boxing tag, at `+4`. Numbers
use the FPU in double precision.

**Memory.** Objects are `[type descriptor | padding | attributes]`; an
attribute is at the position it has in the layout of its owner, the same in
every descendant, so `GETATTR` and `SETATTR` use fixed offsets. Strings are
`[descriptor | length | bytes]` and vectors `[descriptor | length | capacity |
cursor | items]`. They live in an arena reserved with `sbrk` (64 MB by
default) and managed by the [garbage collector](#memory): every block has an
8-byte header `[size | flags]` before the object, and a bitmap records where
blocks start.

**Types.** Every type has a descriptor with its name, its kind (object,
function, string or vector), its attribute count, the ids of the types it
conforms to and a vtable indexed by a global method id. `VCALL` finds the
method in the vtable of the dynamic type of the receiver.

**Calls.** Arguments are pushed, 8 bytes each, and argument `i` of `n` is at
`8 + 8 (n - 1 - i)($fp)`. Locals have fixed positions below `$fp`. The
result is returned in `$v0` (low) and `$v1` (high).

**Names.** CIL labels are made valid for SPIM with an injective mangling:
`_` becomes `__`, `.` `_d`, `$` `_S`, and so on, with an `h_` prefix
(`Dog.speak` is `h_Dog_dspeak`). The runtime uses the `rt_` prefix.

**Errors.** Before an instruction that can fail, the code stores its span;
the runtime prints `@@HULK_ERROR@@ <start> <end> <message>` and the backend
turns it into the usual runtime error.

## Native code

`hulk build file.hulk` compiles a program into a native executable, and
`hulk asm file.hulk` prints its assembly. There are two targets, both
generated from the optimized [CIL](#cil): **ARM64** (Apple Silicon, Mach-O)
and **x86-64** (Linux with ELF, and macOS with Mach-O, which Apple Silicon
runs through Rosetta). `hulk run --backend arm64` or `--backend x86-64` builds
and runs a program. `hulk run` keeps the executable in the temporary
directory, named by the hash of its assembly, and reuses it while the program
does not change: macOS checks every new executable the first time it runs,
which takes about half a second.

**Runtime in C.** The code of the program is linked with `runtime.c`
(`src/hulk_native/`), the same for both architectures: memory and the garbage
collector, strings, the format of numbers, the math, the dispatch and the
errors. It is compiled with `-ffp-contract=off`, so the C compiler never fuses
a multiplication and an addition: with the algorithms of
`src/hulk_backend/math.rs`, the numbers are the same bits as in every other
backend.

**Values.** A 64-bit word in one register, with the NaN-boxing of the CIL:
Numbers in the floating point registers, and the tags in the high 16 bits.
Objects are `[descriptor | attributes]`, with an attribute at a fixed offset.

**Calls.** HULK functions use their own convention: every argument is pushed
in 16 bytes (the word and zero padding), so the stack stays 16-aligned as both
architectures require; argument `i` of `n` is at `fp + 16 + 16 (n - 1 - i)`;
locals have fixed offsets below the frame pointer and are zeroed when the
function starts; the result is in `x0` or `rax`. The runtime is called with
the C ABI of the platform. The natives of the CIL get **thunks** that move
their arguments from the stack to registers, and the runtime calls HULK code
(`toString`) through a trampoline. The generated code only uses registers the
caller saves, so C can call it.

**Errors.** Before an instruction that can fail, the code stores its span. In
a built executable, the runtime reports the error with its line and column on
stderr and exits with 1; run by a backend, it marks it for the backend, like
the MIPS runtime.

## Memory

The interpreter uses Rust's reference counting (`Rc`): a value is freed as
soon as nothing refers to it, but values that refer to each other in a cycle
(a lambda stored in the scope it captures, two objects that point to each
other) are never freed.

The CIL virtual machine, the MIPS runtime and the C runtime of native code
have a **mark-sweep** garbage collector:

- **Roots.** In the virtual machine, the locals and pending arguments of
  every call in progress, kept in a stack of frames, and the string
  literals. In MIPS, the stack: every 8-aligned word whose high half is the
  pointer tag (`0xFFFA0000`) and whose low half is the start of a block in
  use. NaN-boxing makes pointers unambiguous: a number is never taken for a
  pointer.
- **Safepoints.** Allocating never collects: past a threshold it asks for a
  collection, which happens at the next safepoint, where every live value is
  in a root. In the virtual machine that is between two instructions; in
  MIPS, the entry of a function and every label (where loops start).
- **Mark** follows attributes and vector elements from the roots with a work
  list; **sweep** frees what was not marked. In MIPS it also joins adjacent
  free blocks, and allocation takes the first free block that fits.
- **Threshold.** The next collection comes after allocating as much as is
  still in use, with a minimum (10000 objects in the virtual machine,
  min(1 MB, heap / 4) in MIPS, where it is also at most half of the free
  space). Running out of the MIPS heap is the runtime error `Out of memory`.
- **Stress mode** (`gc_stress` in `CilBackend` and `MipsBackend`) collects at
  every safepoint after an allocation, and MIPS poisons the memory it frees,
  so a value the collector misses fails at once. The program suite runs in
  this mode too.

## Execution

`hulk run` checks a program and then executes it with the backend chosen in
`src/hulk_cli.rs`. The backends implement the `Backend` trait
(`src/hulk_backend`):

- `CilBackend` (`src/hulk_cil`) compiles the program to [CIL](#cil) and runs
  it in a virtual machine.
- `MipsBackend` (`src/hulk_mips`) compiles the CIL to [MIPS](#mips) assembly
  and runs it with SPIM.
- `NativeBackend` (`src/hulk_native`) compiles the CIL to
  [native code](#native-code) for ARM64 or x86-64 and runs it. It is the
  default of `hulk run` (`--backend native`), for the architecture of the
  machine; on a machine without a native target or without `cc`, `hulk run`
  uses the `CilBackend` instead.
- `Interpreter` (`src/hulk_interpreter`) walks the AST. It is the reference
  of the tests: every program in `tests/programs` must behave the same with
  every backend.

Runtime behavior:

- `print(x)` writes `x.toString()` (dynamic dispatch, so overrides are used)
  followed by a newline, and returns `x`.
- `&` and `|` short-circuit. `@` and `@@` convert numbers with `toString()`.
- `new T(args)` evaluates the arguments passed to the parent and initializes
  it first, then the properties of `T` in declaration order.
- `base(args)` starts the lookup at the parent of the type that declares the
  running method, not at the parent of the dynamic type.
- The builtin `Range` is interpreted from its definition in the specification
  (L925), so it can be inherited.
- `for` walks vectors directly, and any other value through `next()` and
  `current()`.

**Decisions:**

- Integers below 1e15 are printed without decimals (`3`, not `3.0`). Other
  numbers have up to 15 significant digits without trailing zeros, in
  scientific notation outside [1e-5, 1e15), like C's `%.15g`: `0.1 + 0.2` is
  `0.3`, `1 / 3` is `0.333333333333333`, `1.5 * 10 ^ 20` is `1.5e+20`.
- `sin`, `cos`, `exp`, `log`, `^` and `%` are computed with the same series
  and operations in every backend (`src/hulk_backend/math.rs`, mirrored by
  the MIPS runtime), and the digits are rounded by scaling in floating point,
  so every backend prints exactly the same.
- The default `toString()` of an object is its type name; vectors are printed
  as `[1, 2, 3]`.
- The default `equals` compares references (values, for `Number`, `String` and
  `Boolean`) and the default `hash` is the number itself, an FNV-1a hash for
  strings and the address for objects.
- A `while` or `for` with no iterations is `null`. It works like any other
  value: `print` shows `null`, and `==`, `equals`, `hash`, `toString` and `is`
  work with it (`null` is no type, not even `Object`). Using it in arithmetic,
  in a condition, as an index or calling a method other than `Object`'s is a
  runtime error.
- `is` and `as` use the conformance computed by the semantic check. Objects
  are tested with their dynamic type; vectors and functions, which carry no
  type of their own, with the static type of the expression that created them
  (`[1, 2]` is a `Number[]`, `(x: Number) => x` a `(Number) -> Number`).
- Calls nest at most 10000 levels deep.
- Vectors can also be iterated explicitly with `next()` and `current()`, which
  keep a position in the vector.

Runtime errors are reported with their position and stop the program:

- `Cannot cast Dog to Cat`, when `as` fails;
- `Index 3 out of range for vector of size 3` and `Index must be an integer, got 1.5`;
- `Stack overflow`;
- `Cannot use the value of a loop with no iterations`, when `null` is used in
  arithmetic, a condition, an index or a method call.
