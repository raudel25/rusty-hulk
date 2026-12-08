use rusty_hulk::hulk_ast::{Expr, Node};
use rusty_hulk::hulk_semantic_check::checked_program::{Call, TypeLayout};
use rusty_hulk::{hulk_parser, hulk_semantic_check};

const ANIMALS: &str = "
    type Animal { speak(): String => \"...\"; }
    type Dog inherits Animal { speak(): String => \"woof\"; }
    type Cat inherits Animal { speak(): String => \"meow\"; }
";

fn main_type(code: &str) -> Option<String> {
    let program = hulk_parser::parse_input(code).expect("parser errors");

    hulk_semantic_check::main_type(&program).expect("semantic errors")
}

fn semantic_errors(code: &str) -> Vec<String> {
    let program = hulk_parser::parse_input(code).expect("parser errors");

    match hulk_semantic_check::main_type(&program) {
        Ok(_) => vec![],
        Err(errors) => errors.into_iter().map(|e| e.message).collect(),
    }
}

#[test]
fn if_else_same_type() {
    assert_eq!(main_type("if (true) 1 else 2;"), Some("Number".to_string()));
}

#[test]
fn if_else_sibling_types() {
    let code = format!("{} if (true) new Dog() else new Cat();", ANIMALS);

    assert_eq!(main_type(&code), Some("Animal".to_string()));
}

#[test]
fn if_else_subtype() {
    let code = format!("{} if (true) new Dog() else new Animal();", ANIMALS);

    assert_eq!(main_type(&code), Some("Animal".to_string()));
}

#[test]
fn if_else_unrelated_types() {
    let code = format!("{} if (true) new Dog() else 1;", ANIMALS);

    assert_eq!(main_type(&code), Some("Object".to_string()));
}

#[test]
fn vector_of_numbers() {
    assert_eq!(main_type("[1, 2, 3];"), Some("Number[]".to_string()));
}

#[test]
fn vector_of_sibling_types() {
    let code = format!("{} [new Dog(), new Cat()];", ANIMALS);

    assert_eq!(main_type(&code), Some("Animal[]".to_string()));
}

#[test]
fn if_else_unrelated_vectors() {
    let code = format!("{} if (true) [1, 2] else [new Dog()];", ANIMALS);

    assert_eq!(main_type(&code), Some("Object".to_string()));
}

#[test]
fn if_else_lambdas_same_signature() {
    let code = "if (true) (x: Number) => x else (y: Number) => y + 1;";

    assert_eq!(main_type(code), Some("(Number) -> Number".to_string()));
}

#[test]
fn if_else_lambdas_different_signature() {
    let code = "if (true) (x: Number) => x else (s: String) => s;";

    assert_eq!(main_type(code), Some("Object".to_string()));
}

#[test]
fn protocol_with_several_functions() {
    let code = "
    protocol Hashable { hash(): Number; equals(other: Object): Boolean; }
    protocol Named extends Hashable { name(): String; }
    function f(x: Number): Number => x + 1;
    f(1);
    ";

    assert!(semantic_errors(code).is_empty());
}

#[test]
fn protocol_function_without_types() {
    let code = "
    protocol Bad { foo(x); bar(): Number; }
    1;
    ";

    let errors = semantic_errors(code);

    assert_eq!(errors.len(), 2);
    assert!(errors[0].contains("must declare its return type"));
    assert!(errors[1].contains("Argument x"));
}

#[test]
fn every_type_function_is_collected() {
    let code = "
    type A { f(): Number => 1; g(): Number => 2; g(): Number => 3; }
    1;
    ";

    let errors = semantic_errors(code);

    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("Function with name g already declared in type A"));
}

#[test]
fn protocol_arguments_are_contravariant() {
    let code = "
    type Animal { }
    type Dog inherits Animal { }
    protocol Feeder { feed(a: Dog): Object; }
    type Zoo { feed(a: Animal): Object => 1; }
    function g(f: Feeder): Feeder => f;
    if (true) new Zoo() else g(new Zoo());
    ";

    assert_eq!(main_type(code), Some("Feeder".to_string()));
}

#[test]
fn protocol_arguments_are_not_covariant() {
    let code = "
    type Animal { }
    type Dog inherits Animal { }
    protocol AnyFeeder { feed(a: Animal): Object; }
    type Picky { feed(a: Dog): Object => 1; }
    function g(f: AnyFeeder): AnyFeeder => f;
    g(new Picky());
    ";

    assert_eq!(
        semantic_errors(code),
        vec!["Argument f of function g must be AnyFeeder, got Picky".to_string()]
    );
}

#[test]
fn function_arguments_keep_their_order() {
    let code = "
    protocol P { f(a: Number, b: String, c: Boolean): Object; }
    type T { f(x: Number, y: String, z: Boolean): Object => 1; }
    function g(p: P): P => p;
    if (true) new T() else g(new T());
    ";

    // The argument order used to depend on a HashMap, so repeat to catch it.
    for _ in 0..20 {
        assert_eq!(main_type(code), Some("P".to_string()));
    }
}

#[test]
fn constructor_arguments() {
    let code = "
    type Point(x: Number, y: String) { a = x; b = y; }
    new Point(1, \"a\");
    ";

    assert_eq!(main_type(code), Some("Point".to_string()));
}

#[test]
fn duplicate_function_arguments() {
    let errors = semantic_errors("function f(x: Number, x: String) => 1; 1;");

    assert_eq!(errors, vec!["Argument x is already declared in f".to_string()]);
}

#[test]
fn duplicate_constructor_arguments() {
    let errors = semantic_errors("type Point(x: Number, x: Number) { } 1;");

    assert_eq!(errors, vec!["Argument x is already declared in Point".to_string()]);
}

#[test]
fn predefined_math_functions() {
    for code in ["sqrt(4);", "sin(PI);", "cos(0);", "exp(1);", "log(2, 8);", "rand();"] {
        assert_eq!(main_type(code), Some("Number".to_string()), "{}", code);
    }
}

#[test]
fn predefined_constants() {
    assert_eq!(main_type("PI;"), Some("Number".to_string()));
    assert_eq!(main_type("E;"), Some("Number".to_string()));
}

#[test]
fn predefined_print() {
    assert_eq!(main_type("print(\"hello\");"), Some("Object".to_string()));
}

#[test]
fn predefined_range() {
    assert_eq!(main_type("range(0, 10);"), Some("Range".to_string()));
    assert_eq!(
        main_type("for (i in range(0, 10)) i;"),
        Some("Number".to_string())
    );
}

#[test]
fn predefined_functions_cannot_be_redefined() {
    let errors = semantic_errors("function print(x) => x; 1;");

    assert_eq!(errors, vec!["Function with name print already declared".to_string()]);
}

#[test]
fn predefined_names_can_be_shadowed() {
    assert_eq!(
        main_type("let sqrt = \"no\" in sqrt;"),
        Some("String".to_string())
    );
}

#[test]
fn method_call() {
    let code = "type A { x = 1; get(): Number => self.x; } new A().get();";

    assert_eq!(main_type(code), Some("Number".to_string()));
}

#[test]
fn method_call_on_variable() {
    let code = "type A { x = 1; get(): Number => self.x; } let a = new A() in a.get();";

    assert_eq!(main_type(code), Some("Number".to_string()));
}

#[test]
fn inherited_method_call() {
    let code = "type A { get(): Number => 1; } type B inherits A { } new B().get();";

    assert_eq!(main_type(code), Some("Number".to_string()));
}

#[test]
fn self_has_the_type_of_the_method_owner() {
    let code = "type A { me(): A => self; } new A().me();";

    assert_eq!(main_type(code), Some("A".to_string()));
}

#[test]
fn return_type_is_inferred() {
    assert_eq!(
        main_type("function f(x: Number) => x + 1; f(2);"),
        Some("Number".to_string())
    );
    assert_eq!(
        main_type("function g() => 1; let y = g() in y;"),
        Some("Number".to_string())
    );
}

#[test]
fn method_return_type_is_inferred() {
    let code = "type A { x = 1; get() => self.x; } new A().get();";

    assert_eq!(main_type(code), Some("Number".to_string()));
}

#[test]
fn recursive_return_type_is_inferred() {
    let code = "function fib(n) => if (n <= 1) n else fib(n - 1) + fib(n - 2); fib(5);";

    assert_eq!(main_type(code), Some("Number".to_string()));
}

#[test]
fn inferred_functions_implement_their_signature() {
    let code = "
    function f(x: Number) => x;
    function g(y: Number) => y + 1;
    if (true) f else g;
    ";

    assert_eq!(main_type(code), Some("(Number) -> Number".to_string()));
}

#[test]
fn callee_declared_later() {
    let code = "function f() => let y = g() in y; function g() => 1; f();";

    assert_eq!(main_type(code), Some("Number".to_string()));
}

#[test]
fn mutual_recursion() {
    let code = "
    function even(n) => if (n == 0) true else odd(n - 1);
    function odd(n) => if (n == 0) false else even(n - 1);
    even(4);
    ";

    assert_eq!(main_type(code), Some("Boolean".to_string()));
}

#[test]
fn late_refinement_inside_a_function() {
    let code = "function f(x) => let y = x in { x + 1; y; }; f(1);";

    assert_eq!(main_type(code), Some("Number".to_string()));
}

#[test]
fn caller_arguments_inferred_from_a_callee_declared_later() {
    let code = "function f(y) => g(y); function g(x: Number) => x; f(1);";

    assert_eq!(main_type(code), Some("Number".to_string()));
}

#[test]
fn method_of_a_type_declared_later() {
    let code = "
    type A { get() => new B().value(); }
    type B { value() => 42; }
    new A().get();
    ";

    assert_eq!(main_type(code), Some("Number".to_string()));
}

#[test]
fn growing_types_stabilize() {
    let code = "function f(n) => if (n == 0) 1 else [f(n - 1)]; f(3);";

    assert_eq!(main_type(code), Some("Object".to_string()));
}

#[test]
fn invalid_annotations_inside_bodies() {
    let not_defined = vec!["Hulk Type Nope is not defined".to_string()];

    for code in [
        "let x: Nope = 1 in x;",
        "type A { x: Nope = 1; } 1;",
        "for (i: Nope in range(0, 3)) i;",
        "(x: Nope) => x;",
        "1 as Nope;",
        "1 is Nope;",
    ] {
        assert_eq!(semantic_errors(code), not_defined, "{}", code);
    }
}

#[test]
fn errors_are_reported_once() {
    // f is visited several times while its signature is inferred.
    let code = "function f(y) => let x: Nope = y in x + 1; f(1);";

    assert_eq!(semantic_errors(code).len(), 1);
}

#[test]
fn declaration_errors_skip_inference() {
    let errors = semantic_errors("type A inherits Nope(1) { } 1;");

    assert_eq!(errors, vec!["Type with name 'Nope' does not exist".to_string()]);
}

#[test]
fn undefined_variable() {
    assert_eq!(
        semantic_errors("x + 1;"),
        vec!["Variable x is not defined".to_string()]
    );
}

#[test]
fn variable_out_of_scope() {
    assert_eq!(
        semantic_errors("{ let x = 1 in x; x; };"),
        vec!["Variable x is not defined".to_string()]
    );
}

#[test]
fn self_outside_a_method() {
    assert_eq!(
        semantic_errors("self;"),
        vec!["Variable self is not defined".to_string()]
    );
}

#[test]
fn constructor_arguments_are_not_visible_in_methods() {
    let code = "type A(w: Number) { w = w; get() => w; } 1;";

    assert_eq!(
        semantic_errors(code),
        vec!["Variable w is not defined".to_string()]
    );
}

#[test]
fn undefined_function() {
    assert_eq!(
        semantic_errors("f(1);"),
        vec!["Function f is not defined".to_string()]
    );
}

#[test]
fn undefined_type_in_new() {
    assert_eq!(
        semantic_errors("new Nope();"),
        vec!["Type Nope is not defined".to_string()]
    );
}

#[test]
fn protocols_cannot_be_instantiated() {
    assert_eq!(
        semantic_errors("new Iterable();"),
        vec!["Protocol Iterable cannot be instantiated".to_string()]
    );
}

#[test]
fn predefined_function_with_unknown_argument() {
    // Used to panic: predefined functions did not declare their arguments.
    let code = "type A(w: Number) { get() => print(w); } 1;";

    assert_eq!(
        semantic_errors(code),
        vec!["Variable w is not defined".to_string()]
    );
}

fn single_error(code: &str, message: &str) {
    assert_eq!(semantic_errors(code), vec![message.to_string()], "{}", code);
}

#[test]
fn wrong_number_of_arguments() {
    single_error(
        "function f(x: Number) => x; f(1, 2);",
        "Function f expects 1 arguments, got 2",
    );
    single_error("print(1, 2);", "Function print expects 1 arguments, got 2");
    single_error(
        "type A { m(x: Number) => x; } new A().m();",
        "Method m expects 1 arguments, got 0",
    );
    single_error(
        "type P(x: Number) { } new P();",
        "Type P expects 1 arguments, got 0",
    );
}

#[test]
fn wrong_argument_type() {
    single_error(
        "function f(x: Number) => x; f(\"a\");",
        "Argument x of function f must be Number, got String",
    );
    single_error(
        "sqrt(\"a\");",
        "Argument x of function sqrt must be Number, got String",
    );
    single_error(
        "type A { m(x: Number) => x; } new A().m(\"a\");",
        "Argument x of method m must be Number, got String",
    );
    single_error(
        "type P(x: Number) { } new P(\"a\");",
        "Argument x of type P must be Number, got String",
    );
    single_error(
        "let h = (x: Number) => x in h(\"a\");",
        "Argument x of function h must be Number, got String",
    );
}

#[test]
fn argument_type_inferred_from_the_body() {
    single_error(
        "function f(x) => x + 1; f(\"a\");",
        "Argument x of function f must be Number, got String",
    );
}

#[test]
fn argument_type_inferred_from_the_declared_return_type() {
    // The value of a block is its last expression, of an if its branches, and
    // of a let its body.
    for body in [
        "=> x",
        "{ x; }",
        "{ print(1); { x; }; }",
        "=> if (true) x else 0",
        "=> let y = 1 in x",
    ] {
        let code = format!("function f(x): Number {}{} f(\"a\");", body, if body.starts_with('{') { "" } else { ";" });
        assert_eq!(
            semantic_errors(&code),
            vec!["Argument x of function f must be Number, got String".to_string()],
            "{}",
            code
        );
    }
}

#[test]
fn argument_returned_from_a_block_is_accepted() {
    assert!(semantic_errors("function f(x): Number { print(x); x; } f(1);").is_empty());
}

#[test]
fn a_variable_of_a_let_is_not_the_argument_it_hides() {
    // The x returned is the String of the let, not the argument.
    assert_eq!(
        semantic_errors("function f(x): Object => let x = \"a\" in x; f(1);"),
        vec!["Cannot infer the type of argument x of function f".to_string()]
    );
}

#[test]
fn argument_used_as_object_accepts_different_calls() {
    assert!(semantic_errors("function g(x) => print(x); { g(1); g(\"a\"); };").is_empty());
}

#[test]
fn subtype_arguments_are_accepted() {
    let code = "
    type Animal { }
    type Dog inherits Animal { }
    function f(a: Animal) => a;
    f(new Dog());
    ";

    assert!(semantic_errors(code).is_empty());
}

#[test]
fn inherits_arguments_are_checked() {
    single_error(
        "type A(x: Number) { } type B inherits A(\"a\") { } 1;",
        "Argument x of type A must be Number, got String",
    );
    single_error(
        "type A(x: Number) { } type B(y: Number) inherits A { } 1;",
        "Type A expects 1 arguments, got 0",
    );
    assert!(semantic_errors("type A(x: Number) { } type B inherits A { } new B(1);").is_empty());
}

#[test]
fn not_callable() {
    single_error("let x = 1 in x(2);", "Expression of type Number is not callable");
}

#[test]
fn predefined_types_cannot_be_instantiated() {
    single_error("new Number();", "Type Number cannot be instantiated");
    assert!(semantic_errors("new Object();").is_empty());
}

#[test]
fn let_value_must_match_annotation() {
    single_error(
        "let x: Number = \"a\" in x;",
        "Variable x is declared as Number but its value is String",
    );
    assert!(semantic_errors("let x: Object = 1 in x;").is_empty());
}

#[test]
fn let_variables_see_the_previous_ones() {
    assert_eq!(main_type("let a = 1, b = a + 1 in b;"), Some("Number".to_string()));
    assert_eq!(
        main_type("let x = 1 in let x = x @ \"!\" in x;"),
        Some("String".to_string())
    );
}

#[test]
fn property_value_must_match_annotation() {
    single_error(
        "type A { x: Number = \"a\"; } 1;",
        "Property x is declared as Number but its value is String",
    );
}

#[test]
fn return_must_match_annotation() {
    single_error(
        "function f(): Number => \"a\"; 1;",
        "Function f is declared to return Number but returns String",
    );
    single_error(
        "type A { m(): Number => \"a\"; } 1;",
        "Method m is declared to return Number but returns String",
    );
}

#[test]
fn subtype_return_is_accepted() {
    let code = "
    type Animal { }
    type Dog inherits Animal { }
    function f(): Animal => new Dog();
    1;
    ";

    assert!(semantic_errors(code).is_empty());
}

#[test]
fn loop_variable_must_match_annotation() {
    single_error(
        "for (i: String in range(0, 3)) i;",
        "Variable i is declared as String but its value is Number",
    );
    single_error(
        "[x || x: String in range(0, 3)];",
        "Variable x is declared as String but its value is Number",
    );
}

#[test]
fn operand_types() {
    single_error("\"a\" + 1;", "Operator + expects Number, got String");
    single_error("1 & true;", "Operator & expects Boolean, got Number");
    single_error("\"a\" < 1;", "Operator < expects Number, got String");
    single_error("true @ \"a\";", "Operator @ expects String or Number, got Boolean");
    single_error("-\"a\";", "Operator - expects Number, got String");
    single_error("!1;", "Operator ! expects Boolean, got Number");
    single_error("1 == \"a\";", "Operator == expects Number, got String");
    single_error("true != 1;", "Operator != expects Number, got Boolean");
}

#[test]
fn valid_operands() {
    for code in [
        "\"a\" @ 1;",
        "1 @@ \"a\";",
        "1 == 2 & 3 != 4;",
        "1 + 2 * 3 ^ 2 % 4;",
        "1 < 2 & !(2 >= 3) | true;",
    ] {
        assert!(semantic_errors(code).is_empty(), "{}", code);
    }
}

#[test]
fn conditions_must_be_boolean() {
    single_error("if (1) 2 else 3;", "Condition must be Boolean, got Number");
    single_error(
        "if (true) 1 elif (\"a\") 2 else 3;",
        "Condition must be Boolean, got String",
    );
    single_error("while (1) 2;", "Condition must be Boolean, got Number");
}

#[test]
fn for_needs_an_iterable() {
    single_error("for (i in 5) i;", "Expression of type Number is not iterable");
    single_error("[i || i in 5];", "Expression of type Number is not iterable");
}

#[test]
fn user_iterable() {
    let code = "
    type MyRange(min: Number, max: Number) {
        min = min;
        max = max;
        value = min - 1;
        next(): Boolean => (self.value := self.value + 1) < self.max;
        current(): Number => self.value;
        reset(): Object => self.value := self.min - 1;
    }
    for (x in new MyRange(0, 3)) x + 1;
    ";

    assert!(semantic_errors(code).is_empty());
}

#[test]
fn indexing() {
    single_error("5[0];", "Expression of type Number is not indexable");
    single_error("[1, 2][\"a\"];", "Index must be Number, got String");
    assert_eq!(main_type("[1, 2][0];"), Some("Number".to_string()));
}

#[test]
fn variables_take_the_type_of_their_initial_value() {
    single_error(
        "let a = 1 in a := \"s\";",
        "Cannot assign String to variable a of type Number",
    );
    assert!(semantic_errors("let a = 1 in a := 2;").is_empty());
    assert!(semantic_errors("let a: Object = 1 in a := \"s\";").is_empty());
}

#[test]
fn assignment_targets() {
    single_error("self := 1;", "Variable self is not defined");
    single_error(
        "type A { m() => self := new A(); } 1;",
        "Cannot assign to self",
    );
    single_error("PI := 3;", "Cannot assign to constant PI");
    single_error("print := 3;", "Cannot assign to function print");
    single_error("1 := 2;", "Invalid assignment target");
}

#[test]
fn property_assignment() {
    assert!(semantic_errors("type A { x = 1; set() => self.x := 2; } 1;").is_empty());
    single_error(
        "type A { x = 1; set() => self.x := \"a\"; } 1;",
        "Cannot assign String to property x of type Number",
    );
    single_error(
        "type A { m() => 1; set() => self.m := 2; } 1;",
        "Cannot assign to method m",
    );
}

#[test]
fn vector_element_assignment() {
    assert!(semantic_errors("let v = [1, 2] in v[0] := 3;").is_empty());
    single_error(
        "let v = [1, 2] in v[0] := \"a\";",
        "Cannot assign String to vector element of type Number",
    );
}

#[test]
fn missing_method() {
    single_error("type A { } new A().m();", "Type A has no method m");
}

#[test]
fn properties_are_private() {
    single_error(
        "type A { x = 1; } let a = new A() in a.x;",
        "Property x of type A is private",
    );
    single_error(
        "type A { get() => self.y; } 1;",
        "Type A has no property y",
    );
}

#[test]
fn uninferred_arguments() {
    single_error(
        "function f(x) => 1; 1;",
        "Cannot infer the type of argument x of function f",
    );
    single_error(
        "type A { m(x) => 1; } 1;",
        "Cannot infer the type of argument x of method m",
    );
    single_error("(x) => 1;", "Cannot infer the type of lambda argument x");
}

#[test]
fn uninferred_constructor_and_properties() {
    assert_eq!(
        semantic_errors("type A(v) { x = v; } 1;"),
        vec![
            "Cannot infer the type of property x".to_string(),
            "Cannot infer the type of argument v of type A".to_string(),
        ]
    );
}

#[test]
fn uninferred_return_and_variable() {
    assert_eq!(
        semantic_errors("function f() => f(); let x = f() in 1;"),
        vec![
            "Cannot infer the return type of function f".to_string(),
            "Cannot infer the type of variable x".to_string(),
        ]
    );
}

#[test]
fn arguments_are_not_inferred_from_calls() {
    // Spec: arguments are inferred from their use in the body only.
    assert_eq!(
        semantic_errors("function f(x) => x; f(1);"),
        vec![
            "Cannot infer the type of argument x of function f".to_string(),
            "Cannot infer the return type of function f".to_string(),
        ]
    );
}

#[test]
fn uninferred_types_do_not_cascade() {
    single_error("let x = y in x;", "Variable y is not defined");
}

#[test]
fn uninferred_types_independent_of_errors_are_reported() {
    assert_eq!(
        semantic_errors("function g() => let a = b in a; function f(x) => x; 1;"),
        vec![
            "Variable b is not defined".to_string(),
            "Cannot infer the type of argument x of function f".to_string(),
            "Cannot infer the return type of function f".to_string(),
        ]
    );
}

#[test]
fn uninferred_types_that_depend_on_errors_are_not_reported() {
    // h depends on g, which depends on f, which has an error.
    single_error(
        "function f() => b; function g() => f(); function h(x) => g(); 1;",
        "Variable b is not defined",
    );
}

#[test]
fn override_with_the_same_signature() {
    let code = "
    type A { m(x: Number): Number => x; }
    type B inherits A { m(y: Number): Number => y + 1; }
    type C inherits A { m(z) => z * 2; }
    type D { toString(): String => \"D\"; }
    1;
    ";

    assert!(semantic_errors(code).is_empty());
}

#[test]
fn override_with_a_different_signature() {
    single_error(
        "type A { m(x: Number): Number => x; } type B inherits A { m(x: String): Number => 1; } 1;",
        "Method m of type B must have the signature (Number) -> Number of the method it overrides, got (String) -> Number",
    );
    single_error(
        "type A { m(): Number => 1; } type B inherits A { m(): String => \"a\"; } 1;",
        "Method m of type B must have the signature () -> Number of the method it overrides, got () -> String",
    );
    single_error(
        "type D { toString(): Number => 1; } 1;",
        "Method toString of type D must have the signature () -> String of the method it overrides, got () -> Number",
    );
}

#[test]
fn override_in_a_grandchild() {
    single_error(
        "type A { m(): Number => 1; } type B inherits A { } type C inherits B { m(): Boolean => true; } 1;",
        "Method m of type C must have the signature () -> Number of the method it overrides, got () -> Boolean",
    );
}

#[test]
fn iterable_without_reset() {
    let code = "
    type Countdown(n: Number) {
        n = n;
        next(): Boolean => (self.n := self.n - 1) >= 0;
        current(): Number => self.n;
    }
    for (x in new Countdown(3)) x;
    ";

    assert!(semantic_errors(code).is_empty());
}

#[test]
fn cannot_inherit_from_builtin_types() {
    single_error(
        "type A inherits Number { } 1;",
        "Type A cannot inherit from Number",
    );
}

#[test]
fn properties_are_private_to_inheritors() {
    single_error(
        "type A { x = 1; } type B inherits A { get() => self.x; } 1;",
        "Property x is private to type A",
    );
}

#[test]
fn hidden_self_is_a_normal_variable() {
    let code = "type A { x = 1; m() => let self = 2 in self := 3; } 1;";

    assert!(semantic_errors(code).is_empty());
    single_error(
        "type A { x = 1; m() => let self = new A() in self.x; } 1;",
        "Property x of type A is private",
    );
}

#[test]
fn vector_size() {
    assert_eq!(main_type("[1, 2, 3].size();"), Some("Number".to_string()));
}

#[test]
fn property_and_method_with_the_same_name() {
    let code = "
    type Counter {
        current = 0;
        current(): Number => self.current;
        next(): Boolean => (self.current := self.current + 1) < 10;
    }
    new Counter().current();
    ";

    assert_eq!(main_type(code), Some("Number".to_string()));
}

#[test]
fn methods_must_be_called() {
    single_error(
        "type A { m() => 1; get() => self.m; } 1;",
        "Method m of type A must be called",
    );
}

#[test]
fn range_is_a_builtin_type() {
    assert!(semantic_errors("function f(xs: Number*) => xs; f(range(0, 3));").is_empty());
    assert_eq!(main_type("new Range(0, 3).current();"), Some("Number".to_string()));
    single_error("type Range { } 1;", "Type with name 'Range' already exists");
}

#[test]
fn base_calls_the_parent_implementation() {
    // Example from the specification, with the arguments annotated.
    let code = "
    type Person(firstname: String, lastname: String) {
        firstname = firstname;
        lastname = lastname;
        name() => self.firstname @@ self.lastname;
    }
    type Knight inherits Person {
        name() => \"Sir\" @@ base();
    }
    let p = new Knight(\"Phil\", \"Collins\") in p.name();
    ";

    assert_eq!(main_type(code), Some("String".to_string()));
}

#[test]
fn base_with_arguments() {
    let code = "
    type A { f(x: Number): Number => x; }
    type B inherits A { f(x: Number): Number => base(x) + 1; }
    new B().f(1);
    ";

    assert_eq!(main_type(code), Some("Number".to_string()));
    single_error(
        "type A { f(x: Number): Number => x; } type B inherits A { f(x: Number): Number => base(\"a\"); } 1;",
        "Argument x of method f must be Number, got String",
    );
}

#[test]
fn base_from_a_grandparent() {
    let code = "
    type A { f(): Number => 1; }
    type B inherits A { }
    type C inherits B { f(): Number => base() * 2; }
    new C().f();
    ";

    assert_eq!(main_type(code), Some("Number".to_string()));
}

#[test]
fn base_without_inherited_implementation() {
    single_error(
        "type A { f(): Number => base(); } 1;",
        "Method f of type A has no inherited implementation to call with base",
    );
}

#[test]
fn base_outside_a_method() {
    single_error("base();", "Function base is not defined");
}

#[test]
fn base_example_from_the_specification() {
    let code = "
    type Person(firstname, lastname) {
        firstname = firstname;
        lastname = lastname;

        name() => self.firstname @@ self.lastname;
    }

    type Knight inherits Person {
        name() => \"Sir\" @@ base();
    }

    let p = new Knight(\"Phil\", \"Collins\") in
        print(p.name());
    ";

    assert!(semantic_errors(code).is_empty());
}

#[test]
fn concat_operands_are_inferred_as_strings() {
    let code = "function greet(name) => \"Hello \" @ name; greet(\"you\");";

    assert_eq!(main_type(code), Some("String".to_string()));
    single_error(
        "function greet(name) => \"Hello \" @ name; greet(1);",
        "Argument name of function greet must be String, got Number",
    );
}

#[test]
fn keyword_expression_operands() {
    assert_eq!(
        main_type("let t = 0 in t := t + if (true) 1 else 0;"),
        Some("Number".to_string())
    );
    assert_eq!(
        main_type("[x^2 | x in range(1, 10)];"),
        Some("Number[]".to_string())
    );
}

#[test]
fn lambda_return_type() {
    assert_eq!(
        main_type("let f = (x: Number): Boolean => x > 0 in f(1);"),
        Some("Boolean".to_string())
    );
    single_error(
        "(x: Number): String => x;",
        "Lambda is declared to return String but returns Number",
    );
    single_error("(x: Number): Nope => x;", "Hulk Type Nope is not defined");
}

#[test]
fn returned_arguments_take_the_declared_type() {
    assert_eq!(
        main_type("let f = (x): Number => x in f(1);"),
        Some("Number".to_string())
    );
    assert!(semantic_errors("function f(x): Number => x; f(1);").is_empty());
}

const PROTOCOL_BASE: &str = "
    type Animal { }
    type Dog inherits Animal { }
    protocol Feeder { feed(x: Dog): Animal; }
";

fn variance_error(protocol: &str) -> String {
    format!(
        "Method feed of protocol {} must keep the variance of the method it redefines: arguments of the same type or higher and a return of the same type or lower",
        protocol
    )
}

#[test]
fn protocol_extension_respecting_variance() {
    for extension in [
        "protocol Same extends Feeder { feed(x: Dog): Animal; }",
        "protocol Wider extends Feeder { feed(x: Animal): Dog; }",
        "protocol More extends Feeder { other(): Number; }",
    ] {
        let code = format!("{} {} 1;", PROTOCOL_BASE, extension);
        assert!(semantic_errors(&code).is_empty(), "{}", extension);
    }
}

#[test]
fn protocol_extension_breaking_variance() {
    for (name, extension) in [
        // The return is wider than Animal.
        ("WiderReturn", "protocol WiderReturn extends Feeder { feed(x: Object): Object; }"),
        // The argument is narrower than Animal; the parent is declared later.
        ("NarrowerArgument", "protocol NarrowerArgument extends Wide { feed(x: Dog): Animal; } protocol Wide { feed(x: Animal): Animal; }"),
        ("Count", "protocol Count extends Feeder { feed(x: Dog, y: Dog): Animal; }"),
        ("Unrelated", "protocol Unrelated extends Feeder { feed(x: String): Animal; }"),
    ] {
        let code = format!("{} {} 1;", PROTOCOL_BASE, extension);
        assert_eq!(semantic_errors(&code), vec![variance_error(name)], "{}", extension);
    }
}

#[test]
fn function_values_are_named_after_their_signature() {
    single_error(
        "function f(x: Number): Boolean => x > 0; let y: Number = f in y;",
        "Variable y is declared as Number but its value is (Number) -> Boolean",
    );
}

const COUNT_WHEN: &str = "
    protocol NumberFilter { invoke(x: Number): Boolean; }
    function count_when(numbers: Number*, filter: NumberFilter): Number {
        let total = 0 in {
            for (x in numbers) total := total + if (filter(x)) 1 else 0;
            total;
        };
    }
";

#[test]
fn functor_object() {
    let code = format!(
        "{} type IsOdd {{ invoke(x: Number): Boolean => x % 2 == 1; }} count_when(range(0, 10), new IsOdd());",
        COUNT_WHEN
    );

    assert!(semantic_errors(&code).is_empty());
}

#[test]
fn function_as_functor() {
    let code = format!(
        "{} function is_odd(x: Number): Boolean => x % 2 == 1; count_when(range(0, 10), is_odd);",
        COUNT_WHEN
    );

    assert!(semantic_errors(&code).is_empty());
}

#[test]
fn annotated_lambda_as_functor() {
    let code = format!(
        "{} count_when(range(0, 10), (x: Number): Boolean => x % 2 == 0);",
        COUNT_WHEN
    );

    assert!(semantic_errors(&code).is_empty());
}

#[test]
fn function_with_another_signature_is_not_a_functor() {
    let code = format!(
        "{} function twice(x: Number): Number => x * 2; count_when(range(0, 10), twice);",
        COUNT_WHEN
    );

    single_error(
        &code,
        "Argument filter of function count_when must be NumberFilter, got (Number) -> Number",
    );
}

#[test]
fn protocols_conform_structurally() {
    // A and B conform to each other; checking it must not loop.
    let code = "
    protocol A { f(): Number; }
    protocol B { f(): Number; }
    function to_b(x: A): B => x;
    function to_a(x: B): A => x;
    1;
    ";

    assert!(semantic_errors(code).is_empty());
}

#[test]
fn untyped_lambda_as_functor() {
    // The body says nothing about x: its type comes from NumberFilter.
    let code = format!("{} count_when(range(0, 10), (x) => true);", COUNT_WHEN);

    assert!(semantic_errors(&code).is_empty());
}

#[test]
fn untyped_lambda_in_an_annotated_variable() {
    let code = format!(
        "{} let filter: NumberFilter = (x) => true in count_when(range(0, 10), filter);",
        COUNT_WHEN
    );

    assert!(semantic_errors(&code).is_empty());
}

#[test]
fn untyped_lambda_for_a_function_type() {
    let code = "function apply(f: (Number) -> Number, x: Number) => f(x); apply((y) => y, 21);";

    assert_eq!(main_type(code), Some("Number".to_string()));
}

#[test]
fn untyped_lambda_with_a_wrong_body() {
    // x is a Number, so x @ "!" is a String, not the Boolean a filter returns.
    let code = format!("{} count_when(range(0, 10), (x) => x @ \"!\");", COUNT_WHEN);

    single_error(
        &code,
        "Argument filter of function count_when must be NumberFilter, got (Number) -> String",
    );
}

// Checked program

/// Every expression of the program with its source text, outermost first.
fn expressions<'a>(program: &'a Vec<Node>, code: &str) -> Vec<(String, &'a Expr)> {
    struct Collector<'a, 'c> {
        code: &'c str,
        found: Vec<(String, &'a Expr)>,
    }

    impl<'a, 'c> Collector<'a, 'c> {
        fn expr(&mut self, e: &'a Expr) {
            let span = e.span();
            self.found
                .push((self.code[span.start..span.end].to_string(), e));

            match e {
                Expr::Vector(items, _) | Expr::Block { exprs: items, .. } => {
                    items.iter().for_each(|i| self.expr(i))
                }
                Expr::BinaryOp { lhs, rhs, .. } => {
                    self.expr(lhs);
                    self.expr(rhs);
                }
                Expr::UnaryOp { expr, .. }
                | Expr::Property { expr, .. }
                | Expr::As { expr, .. }
                | Expr::Is { expr, .. }
                | Expr::Lambda { expr, .. } => self.expr(expr),
                Expr::FunctionCall { invoke, args, .. } => {
                    self.expr(invoke);
                    args.iter().for_each(|a| self.expr(a));
                }
                Expr::NewType { args, .. } => args.iter().for_each(|a| self.expr(a)),
                Expr::IfElse {
                    condition,
                    then_branch,
                    else_branch,
                    ..
                } => {
                    self.expr(condition);
                    self.expr(then_branch);
                    self.expr(else_branch);
                }
                Expr::Let { variables, expr, .. } => {
                    variables.iter().for_each(|(_, v)| self.expr(v));
                    self.expr(expr);
                }
                Expr::Assign { expr_set, expr, .. } => {
                    self.expr(expr_set);
                    self.expr(expr);
                }
                Expr::Index { expr_arr, expr, .. } => {
                    self.expr(expr_arr);
                    self.expr(expr);
                }
                Expr::For { iterable, expr, .. } | Expr::VecExpr { iterable, expr, .. } => {
                    self.expr(iterable);
                    self.expr(expr);
                }
                Expr::While { condition, expr, .. } => {
                    self.expr(condition);
                    self.expr(expr);
                }
                _ => {}
            }
        }
    }

    let mut collector = Collector { code, found: vec![] };
    for node in program {
        match node {
            Node::Expression(e) => collector.expr(e),
            Node::Function { body, .. } => collector.expr(body),
            Node::Type { functions, .. } => {
                for f in functions {
                    if let Node::Function { body, .. } = f {
                        collector.expr(body);
                    }
                }
            }
            _ => {}
        }
    }
    collector.found
}

fn expression_type(code: &str, source: &str) -> String {
    let program = hulk_parser::parse_input(code).expect("parser errors");
    let checked = hulk_semantic_check::check(&program).expect("semantic errors");

    let (_, expr) = expressions(&checked.program, code)
        .into_iter()
        .find(|(text, _)| text == source)
        .unwrap_or_else(|| panic!("no expression {}", source));

    checked.expr_type(expr).cloned().expect("expression without type")
}

fn call_of(code: &str, source: &str) -> Call {
    let program = hulk_parser::parse_input(code).expect("parser errors");
    let checked = hulk_semantic_check::check(&program).expect("semantic errors");

    let (_, expr) = expressions(&checked.program, code)
        .into_iter()
        .find(|(text, e)| text == source && matches!(e, Expr::FunctionCall { .. }))
        .unwrap_or_else(|| panic!("no call {}", source));

    checked.call(expr).cloned().expect("call without resolution")
}

fn layout_of(code: &str, name: &str) -> TypeLayout {
    let program = hulk_parser::parse_input(code).expect("parser errors");
    let checked = hulk_semantic_check::check(&program).expect("semantic errors");

    checked.layout(name).cloned().expect("type without layout")
}

#[test]
fn checked_expression_types() {
    let code = format!(
        "{} let x = 1 in if (x > 0) new Dog() else new Cat();",
        ANIMALS
    );

    assert_eq!(expression_type(&code, "1"), "Number");
    assert_eq!(expression_type(&code, "x > 0"), "Boolean");
    assert_eq!(expression_type(&code, "new Dog()"), "Dog");
    assert_eq!(
        expression_type(&code, "if (x > 0) new Dog() else new Cat()"),
        "Animal"
    );
    assert_eq!(expression_type("[1, 2];", "[1, 2]"), "Number[]");
    assert_eq!(
        expression_type("(x: Number) => x > 0;", "(x: Number) => x > 0"),
        "(Number) -> Boolean"
    );
}

#[test]
fn checked_calls() {
    let code = "
        type A { m(): Number => 1; }
        type B inherits A { m(): Number => base() + 1; }
        function f(x: Number): Number => x;
        let g = (y: Number) => y, b = new B() in print(f(g(b.m())));
    ";

    assert_eq!(call_of(code, "f(g(b.m()))"), Call::Function("f".to_string()));
    assert_eq!(call_of(code, "print(f(g(b.m())))"), Call::Builtin("print".to_string()));
    assert_eq!(call_of(code, "g(b.m())"), Call::Value);
    assert_eq!(
        call_of(code, "b.m()"),
        Call::Method {
            receiver_type: "B".to_string(),
            method: "m".to_string()
        }
    );
    assert_eq!(
        call_of(code, "base()"),
        Call::Base {
            implementation: "A".to_string(),
            method: "m".to_string()
        }
    );
}

#[test]
fn hidden_functions_are_called_as_values() {
    let code = "function f(x: Number): Number => x; let f = (y: Number) => y * 2 in f(1);";

    assert_eq!(call_of(code, "f(1)"), Call::Value);
}

#[test]
fn layouts_keep_inherited_positions() {
    let code = "
        type A(x: Number) { a = x; b = \"s\"; f(): Number => 1; g(): Number => 2; }
        type B inherits A { c = true; g(): Number => 3; h(): Number => 4; }
        1;
    ";
    let b = layout_of(code, "B");

    let attributes: Vec<(&str, &str, &str)> = b
        .attributes
        .iter()
        .map(|a| (a.owner.as_str(), a.name.as_str(), a.type_name.as_str()))
        .collect();
    assert_eq!(
        attributes,
        vec![("A", "a", "Number"), ("A", "b", "String"), ("B", "c", "Boolean")]
    );

    let methods: Vec<(&str, &str)> = b
        .methods
        .iter()
        .map(|m| (m.name.as_str(), m.implementation.as_str()))
        .collect();
    assert_eq!(
        methods,
        vec![
            ("equals", "Object"),
            ("hash", "Object"),
            ("toString", "Object"),
            ("f", "A"),
            ("g", "B"),
            ("h", "B"),
        ]
    );

    assert_eq!(b.parent, Some("A".to_string()));
    assert_eq!(b.constructor, vec![("x".to_string(), "Number".to_string())]);
}

#[test]
fn layouts_record_conformance() {
    let code = format!(
        "{} protocol Speaker {{ speak(): String; }} 1;",
        ANIMALS
    );
    let dog = layout_of(&code, "Dog");

    for t in ["Dog", "Animal", "Object", "Speaker"] {
        assert!(dog.conforms_to.contains(&t.to_string()), "Dog should conform to {}", t);
    }
    assert!(!dog.conforms_to.contains(&"Cat".to_string()));

    let range = layout_of(&code, "Range");
    assert!(range.conforms_to.contains(&"Number*".to_string()));
    assert!(range.conforms_to.contains(&"Iterable".to_string()));
}

#[test]
fn every_value_conforms_to_object() {
    let code = "
        protocol P { f(): Number; }
        type A { f(): Number => 1; }
        function g(x: Number): Number => x;
        let p: P = new A() in let o: Object = p, h: Object = g, l: Object = (y: Number) => y in 1;
    ";

    assert!(semantic_errors(code).is_empty());
}

#[test]
fn inheritance_cycles() {
    assert_eq!(
        semantic_errors(
            "
            type D inherits A { }
            type A inherits B { }
            type B inherits A { }
            type C inherits C { }
            protocol P extends Q { f(): Number; }
            protocol Q extends P { g(): Number; }
            1;
            "
        ),
        vec![
            "Inheritance cycle: A -> B -> A".to_string(),
            "Inheritance cycle: C -> C".to_string(),
            "Protocol extension cycle: P -> Q -> P".to_string(),
        ]
    );
}

#[test]
fn deep_inheritance_is_not_a_cycle() {
    let code = "
        type C inherits B { }
        type B inherits A { }
        type A { }
        protocol R extends Q { h(): Number; }
        protocol Q extends P { g(): Number; }
        protocol P { f(): Number; }
        1;
    ";

    assert!(semantic_errors(code).is_empty());
}

#[test]
fn strings_have_size() {
    assert_eq!(main_type("\"abc\".size();"), Some("Number".to_string()));
    assert_eq!(main_type("let s = \"a\" @ 1 in s.size() + 1;"), Some("Number".to_string()));
}

#[test]
fn only_strings_and_vectors_have_size() {
    single_error("let b = true in b.size();", "Type Boolean has no method size");
}

const BAG: &str = "
    type Countdown(n: Number) {
        n = n;
        next(): Boolean => (self.n := self.n - 1) >= 0;
        current(): Number => self.n;
    }
    type Bag(size: Number) {
        size = size;
        iter(): Countdown => new Countdown(self.size);
    }
";

#[test]
fn for_over_an_enumerable() {
    // The element is the current() of the iterable that iter() returns.
    let code = format!("{} for (x in new Bag(3)) x + 1;", BAG);
    assert_eq!(main_type(&code), Some("Number".to_string()));

    let code = format!("{} [x | x in new Bag(3)];", BAG);
    assert_eq!(main_type(&code), Some("Number[]".to_string()));
}

#[test]
fn enumerables_conform_to_enumerable() {
    let code = format!("{} let e: Enumerable = new Bag(3) in e;", BAG);

    assert!(semantic_errors(&code).is_empty());
}

#[test]
fn iterating_something_that_is_not_enumerable() {
    single_error(
        "type Box { iter(): Number => 1; } for (x in new Box()) x;",
        "Expression of type Box is not iterable",
    );
}

// Macros

const MACROS: &str = "
    def repeat(n: Number, *expr: Object) {
        let total = n in while (total > 0) { total := total - 1; expr; };
    }
    def swap(@a: Object, @b: Object) {
        let temp: Object = a in { a := b; b := temp; };
    }
    def count($iter: Number, n: Number, *expr: Object) {
        let iter: Number = 0, total: Number = n in
            while (total > 0) { total := total - 1; expr; iter := iter + 1; };
    }
";

#[test]
fn valid_macros() {
    let code = format!(
        "{} let x: Object = 1, y: Object = 2, total = 5 in {{
            repeat(2) {{ print(total); }};
            swap(@x, @y);
            count(i, 3) {{ print(i + total); }};
        }};",
        MACROS
    );

    assert!(semantic_errors(&code).is_empty(), "{:?}", semantic_errors(&code));
}

#[test]
fn macro_arguments_are_counted() {
    single_error(
        &format!("{} repeat(1, 2) {{ 3; }};", MACROS),
        "Macro repeat expects 1 arguments, got 2",
    );
}

#[test]
fn macro_body_blocks() {
    single_error(&format!("{} repeat(2);", MACROS), "Macro repeat needs a body block");
    single_error(
        &format!("{} let x: Object = 1, y: Object = 2 in swap(@x, @y) {{ 1; }};", MACROS),
        "Macro swap does not take a body block",
    );
    single_error("print(1) { 2; };", "Only macros take a body block");
}

#[test]
fn symbolic_and_placeholder_arguments() {
    single_error(
        &format!("{} let x: Object = 1 in swap(x, @x);", MACROS),
        "Argument a of macro swap must be a symbol, like @a",
    );
    single_error(
        &format!("{} count(1 + 1, 3) {{ 1; }};", MACROS),
        "Argument iter of macro count must be a name for its placeholder",
    );
    single_error("let x = 1 in print(@x);", "@x can only be an argument of a macro");
}

#[test]
fn symbols_must_have_the_right_type() {
    // The expanded code assigns a String to a Number variable.
    let code = format!("{} let x = 1, y = \"s\" in swap(@x, @y);", MACROS);

    assert!(!semantic_errors(&code).is_empty());
}

#[test]
fn match_outside_of_macros_and_without_cases() {
    single_error(
        "match (1) { default => 2; };",
        "match can only be used in a macro",
    );
    single_error(
        "def only_sums(e: Number) { match (e) { case (a + b) => a; }; } only_sums(3);",
        "No case of the match fits and there is no default",
    );
}

#[test]
fn macros_that_never_end() {
    single_error("def forever(x) => forever(x); forever(1);", "Expansion of macro forever is too deep");
}

#[test]
fn macro_names() {
    single_error("def m() => 1; def m() => 2; m();", "Macro m is already defined");
    single_error("function m() => 1; def m() => 2; m();", "Macro m has the same name as a function");
}
