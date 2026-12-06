use rusty_hulk::hulk_backend::Backend;
use rusty_hulk::hulk_interpreter::Interpreter;
use rusty_hulk::{hulk_parser, hulk_semantic_check};

fn execute(code: &str) -> (String, Option<String>) {
    let program = hulk_parser::parse_input(code).expect("parser errors");
    hulk_semantic_check::semantic_check(&program).expect("semantic errors");

    let mut out: Vec<u8> = vec![];
    let result = Interpreter.execute(&program, &mut out);

    (String::from_utf8(out).unwrap(), result.err().map(|e| e.message))
}

/// The output of a program that must run without errors.
fn run(code: &str) -> String {
    let (out, error) = execute(code);
    assert_eq!(error, None, "runtime error, output: {}", out);
    out
}

fn run_error(code: &str) -> String {
    execute(code).1.expect("expected a runtime error")
}

const ANIMALS: &str = "
    type Animal(name: String) {
        name = name;
        speak(): String => \"...\";
        describe(): String => self.name @@ \"says\" @@ self.speak();
    }
    type Dog inherits Animal { speak(): String => \"woof\"; }
    type Cat inherits Animal { speak(): String => \"meow\"; }
";

#[test]
fn arithmetic() {
    assert_eq!(run("print(1 + 2 * 3 - 4 / 2);"), "5\n");
    assert_eq!(run("print(2 ^ 10);"), "1024\n");
    assert_eq!(run("print(7 % 3);"), "1\n");
    assert_eq!(run("print(-(3 - 5));"), "2\n");
}

#[test]
fn numbers_without_needless_decimals() {
    assert_eq!(run("print(3 / 2);"), "1.5\n");
    assert_eq!(run("print(4 / 2);"), "2\n");
}

#[test]
fn comparisons_and_logic() {
    assert_eq!(run("print(1 < 2 & 2 <= 2 & !(3 == 4) & 3 != 4);"), "true\n");
    assert_eq!(run("print(1 > 2 | 2 >= 3);"), "false\n");
}

#[test]
fn logical_operators_short_circuit() {
    let code = "function f(): Boolean { print(\"called\"); true; } print(false & f());";

    assert_eq!(run(code), "false\n");
}

#[test]
fn concatenation() {
    assert_eq!(run("print(\"a\" @ 1 @@ \"b\");"), "a1 b\n");
}

#[test]
fn string_escapes() {
    assert_eq!(run("print(\"a\\tb\\n\\\"c\\\"\");"), "a\tb\n\"c\"\n");
}

#[test]
fn builtins() {
    assert_eq!(run("print(sqrt(16));"), "4\n");
    assert_eq!(run("print(log(2, 8));"), "3\n");
    assert_eq!(run("print(cos(0) + sin(0) + exp(0));"), "2\n");
    assert_eq!(run("print(rand() < 1);"), "true\n");
    assert_eq!(run("print(PI > 3 & E < 3);"), "true\n");
}

#[test]
fn print_returns_its_argument() {
    assert_eq!(run("print(print(\"x\"));"), "x\nx\n");
}

#[test]
fn let_hides_outer_variables() {
    assert_eq!(run("let a = 1, a = a + 1 in print(a);"), "2\n");
    assert_eq!(run("let a = 1 in { let a = 5 in print(a); print(a); };"), "5\n1\n");
}

#[test]
fn assignment_returns_the_value() {
    assert_eq!(run("let a = 1 in print(a := 7);"), "7\n");
}

#[test]
fn conditionals() {
    let code = "function sign(x: Number): String => if (x > 0) \"positive\" elif (x < 0) \"negative\" else \"zero\";
        { print(sign(5)); print(sign(-5)); print(sign(0)); };";

    assert_eq!(run(code), "positive\nnegative\nzero\n");
}

#[test]
fn while_loop() {
    assert_eq!(run("let i = 0 in print(while (i < 5) i := i + 1);"), "5\n");
}

#[test]
fn for_over_range() {
    assert_eq!(run("for (x in range(0, 3)) print(x);"), "0\n1\n2\n");
}

#[test]
fn for_over_vector() {
    assert_eq!(run("for (x in [\"a\", \"b\"]) print(x);"), "a\nb\n");
}

#[test]
fn generators() {
    assert_eq!(run("print([x ^ 2 | x in range(1, 5)]);"), "[1, 4, 9, 16]\n");
}

#[test]
fn vectors() {
    let code = "let v = [1, 2, 3] in { v[0] := 10; print(v[0] + v[2]); print(v.size()); print(v); };";

    assert_eq!(run(code), "13\n3\n[10, 2, 3]\n");
}

#[test]
fn recursive_functions_declared_later() {
    let code = "
        function even(n: Number): Boolean => if (n == 0) true else odd(n - 1);
        function odd(n: Number): Boolean => if (n == 0) false else even(n - 1);
        print(even(10));
    ";

    assert_eq!(run(code), "true\n");
}

#[test]
fn deep_recursion() {
    let code = "function sum(n: Number): Number => if (n == 0) 0 else n + sum(n - 1); print(sum(5000));";

    assert_eq!(run(code), "12502500\n");
}

#[test]
fn closures_share_captured_variables() {
    let code = "let count = 0, inc = () => count := count + 1 in { inc(); inc(); print(count); };";

    assert_eq!(run(code), "2\n");
}

#[test]
fn functions_as_values() {
    let code = "
        function twice(x: Number): Number => x * 2;
        function apply(f: (Number) -> Number, x: Number): Number => f(x);
        { print(apply(twice, 21)); print(apply((y: Number) => y + 1, 1)); };
    ";

    assert_eq!(run(code), "42\n2\n");
}

#[test]
fn objects_with_invoke_are_callable() {
    let code = "
        type Adder(n: Number) { n = n; invoke(x: Number): Number => x + self.n; }
        function apply(f: (Number) -> Number, x: Number): Number => f(x);
        print(apply(new Adder(10), 5));
    ";

    assert_eq!(run(code), "15\n");
}

#[test]
fn virtual_dispatch() {
    let code = format!(
        "{} for (a in [new Dog(\"Rex\") as Animal, new Cat(\"Tom\")]) print(a.describe());",
        ANIMALS
    );

    assert_eq!(run(&code), "Rex says woof\nTom says meow\n");
}

#[test]
fn constructor_arguments_are_passed_to_the_parent() {
    let code = "
        type Point(x: Number, y: Number) { x = x; y = y; sum(): Number => self.x + self.y; }
        type Point3(x: Number, y: Number, z: Number) inherits Point(x * 10, y) {
            z = z;
            sum(): Number => base() + self.z;
        }
        print(new Point3(1, 2, 3).sum());
    ";

    assert_eq!(run(code), "15\n");
}

#[test]
fn base_starts_at_the_parent_of_the_declaring_type() {
    let code = "
        type A { name(): String => \"A\"; }
        type B inherits A { name(): String => \"B\" @ base(); }
        type C inherits B { }
        print(new C().name());
    ";

    assert_eq!(run(code), "BA\n");
}

#[test]
fn properties_are_private_to_their_type() {
    let code = "
        type A { x = 1; getA(): Number => self.x; }
        type B inherits A { x = 2; getB(): Number => self.x; }
        let b = new B() in print(b.getA() @ b.getB());
    ";

    assert_eq!(run(code), "12\n");
}

#[test]
fn methods_assign_properties() {
    let code = "
        type Counter { n = 0; inc(): Number => self.n := self.n + 1; }
        let c = new Counter() in { c.inc(); print(c.inc()); };
    ";

    assert_eq!(run(code), "2\n");
}

#[test]
fn print_uses_overridden_to_string() {
    let code = "type P(x: Number) { x = x; toString(): String => \"P(\" @ self.x @ \")\"; } print(new P(1));";

    assert_eq!(run(code), "P(1)\n");
}

#[test]
fn default_to_string_is_the_type_name() {
    assert_eq!(run("type P { } print(new P());"), "P\n");
}

#[test]
fn equals_compares_identity() {
    let code = "type P { } let a = new P(), b = new P() in print([a.equals(a), a.equals(b)]);";

    assert_eq!(run(code), "[true, false]\n");
}

#[test]
fn user_defined_iterable() {
    let code = "
        type Countdown(n: Number) {
            n = n;
            next(): Boolean => (self.n := self.n - 1) >= 0;
            current(): Number => self.n;
        }
        for (x in new Countdown(3)) print(x);
    ";

    assert_eq!(run(code), "2\n1\n0\n");
}

#[test]
fn types_can_inherit_from_range() {
    let code = "
        type Evens(min: Number, max: Number) inherits Range(min, max) {
            current(): Number => base() * 2;
        }
        for (x in new Evens(0, 3)) print(x);
    ";

    assert_eq!(run(code), "0\n2\n4\n");
}

#[test]
fn is_tests_the_dynamic_type() {
    let code = format!(
        "{} let a: Animal = new Dog(\"Rex\") in print([a is Dog, a is Cat, a is Animal, a is Object]);",
        ANIMALS
    );

    assert_eq!(run(&code), "[true, false, true, true]\n");
}

#[test]
fn is_with_protocols_is_structural() {
    let code = "
        protocol Speaker { speak(): String; }
        type Duck { speak(): String => \"quack\"; }
        type Rock { }
        let d: Object = new Duck(), r: Object = new Rock() in print([d is Speaker, r is Speaker]);
    ";

    assert_eq!(run(code), "[true, false]\n");
}

#[test]
fn is_with_vectors_and_iterables() {
    let code = "let v: Object = [1, 2], r: Object = range(0, 2) in print([v is Number[], v is String[], r is Number*, r is Iterable]);";

    assert_eq!(run(code), "[true, false, true, true]\n");
}

#[test]
fn as_downcasts() {
    let code = format!(
        "{} let a: Animal = new Dog(\"Rex\") in print((a as Dog).speak());",
        ANIMALS
    );

    assert_eq!(run(&code), "woof\n");
}

#[test]
fn invalid_cast() {
    let code = format!("{} let a: Animal = new Dog(\"Rex\") in a as Cat;", ANIMALS);

    assert_eq!(run_error(&code), "Cannot cast Dog to Cat");
}

#[test]
fn index_out_of_range() {
    assert_eq!(
        run_error("let v = [1, 2, 3] in v[3];"),
        "Index 3 out of range for vector of size 3"
    );
    assert_eq!(
        run_error("let v = [1, 2, 3] in v[-1];"),
        "Index -1 out of range for vector of size 3"
    );
}

#[test]
fn index_must_be_an_integer() {
    assert_eq!(
        run_error("let v = [1, 2, 3] in v[1.5];"),
        "Index must be an integer, got 1.5"
    );
}

#[test]
fn stack_overflow() {
    assert_eq!(
        run_error("function f(n: Number): Number => f(n + 1) + 1; f(0);"),
        "Stack overflow"
    );
}

#[test]
fn value_of_a_loop_without_iterations() {
    assert_eq!(
        run_error("let i = 0 in print(while (i > 0) i);"),
        "Cannot use the value of a loop with no iterations"
    );
}

#[test]
fn output_before_a_runtime_error_is_kept() {
    let (out, error) = execute("let v = [1] in { print(v[0]); v[1]; };");

    assert_eq!(out, "1\n");
    assert!(error.is_some());
}
