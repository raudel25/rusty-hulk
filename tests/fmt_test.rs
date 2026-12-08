//! The formatter of `hulk fmt`: its style, the parentheses it keeps, the
//! comments and blank lines, and that formatting changes no program.

use rusty_hulk::hulk_fmt::{format, format_with, FormatError, Indent};
use std::process::Command;

fn fmt(source: &str) -> String {
    match format(source) {
        Ok(formatted) => formatted,
        Err(error) => panic!("cannot format: {:?}", error),
    }
}

/// The source is already formatted: formatting it gives it back.
fn assert_formatted(source: &str) {
    assert_eq!(fmt(source), source);
}

#[test]
fn every_program_of_the_suite_formats_to_the_same_program() {
    // `format` checks that the formatted program parses to the same AST and
    // keeps the comments; formatting it again must change nothing.
    for entry in std::fs::read_dir("tests/programs").unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "hulk") {
            let source = std::fs::read_to_string(&path).unwrap();
            let formatted = format(&source)
                .unwrap_or_else(|e| panic!("cannot format {}: {:?}", path.display(), e));
            assert_eq!(fmt(&formatted), formatted, "{} is not stable", path.display());
        }
    }
}

#[test]
fn types_functions_and_protocols() {
    let source = "protocol Shape{area():Number;}
type Point(x:Number,y:Number){x=x;y=y;norm():Number=>sqrt(self.x^2+self.y^2);}
type Circle(r: Number) inherits Point(0, 0) { r = r; area(): Number { PI * self.r ^ 2; } }
type Empty {}
function twice(x: Number): Number => 2 * x;
print(new Circle(1).area());";
    assert_eq!(
        fmt(source),
        "protocol Shape {
    area(): Number;
}
type Point(x: Number, y: Number) {
    x = x;
    y = y;
    norm(): Number => sqrt(self.x ^ 2 + self.y ^ 2);
}
type Circle(r: Number) inherits Point(0, 0) {
    r = r;
    area(): Number {
        PI * self.r ^ 2;
    }
}
type Empty {}
function twice(x: Number): Number => 2 * x;
print(new Circle(1).area());
"
    );
}

#[test]
fn blocks_loops_and_conditionals() {
    let source = "{ let x = 1, y = 2 in { print(x); print(y); }; while (x < 10) x := x + 1;
for (i in range(0, 3)) { print(i); };
if (x > 0) print(\"positive\") elif (x < 0) print(\"negative\") else print(\"zero\"); };";
    assert_eq!(
        fmt(source),
        "{
    let x = 1, y = 2 in {
        print(x);
        print(y);
    };
    while (x < 10) x := x + 1;
    for (i in range(0, 3)) {
        print(i);
    };
    if (x > 0) print(\"positive\")
    elif (x < 0) print(\"negative\")
    else print(\"zero\");
};
"
    );
}

#[test]
fn branches_that_are_blocks_keep_the_keywords_on_their_lines() {
    assert_formatted(
        "if (x > 0) {
    print(1);
} elif (x < 0) {
    print(2);
} else 0;
",
    );
}

#[test]
fn long_lines_break() {
    let source = "let total = a_function_with_a_long_name(first_argument, second_argument) in print(total);";
    assert_eq!(
        fmt(source),
        "let total = a_function_with_a_long_name(first_argument, second_argument) in
    print(total);
"
    );

    let source = "print(a_function_with_a_long_name(first_argument_of_it, second_argument_of_it, third));";
    assert_eq!(
        fmt(source),
        "print(
    a_function_with_a_long_name(
        first_argument_of_it,
        second_argument_of_it,
        third
    )
);
"
    );

    let source = "if (a_long_condition_name > another_long_name) \"the first branch\" else \"the second\";";
    assert_eq!(
        fmt(source),
        "if (a_long_condition_name > another_long_name) \"the first branch\"
else \"the second\";
"
    );
}

#[test]
fn a_list_hugs_a_last_argument_with_a_block() {
    assert_formatted(
        "let f = (x: Number) => {
    print(x);
} in f(1);
",
    );
    assert_formatted(
        "apply(1, x => {
    print(x);
});
",
    );
}

#[test]
fn only_the_parentheses_the_precedence_needs() {
    assert_eq!(fmt("print(((1 + 2)) * 3);"), "print((1 + 2) * 3);\n");
    assert_eq!(fmt("print(1 + (2 * 3));"), "print(1 + 2 * 3);\n");
    assert_formatted("print(1 - (2 - 3));\n");
    assert_eq!(fmt("print((1 - 2) - 3);"), "print(1 - 2 - 3);\n");
    assert_formatted("print(2 ^ (3 ^ 2));\n");
    assert_formatted("print((-2) ^ 2);\n");
    assert_formatted("print(-2 ^ 2);\n");
    assert_formatted("print(2 ^ -2);\n");
    assert_formatted("print(!(1 == 2));\n");
    assert_formatted("print(!(!true));\n");
    assert_formatted("print((x as Number) + 1);\n");
    assert_formatted("print((\"a\" @ \"b\") == \"ab\");\n");
    assert_formatted("print([x ^ 2 | x in range(0, 3)]);\n");
    assert_formatted("print([(\"a\" @ x) | x in xs]);\n");
    assert_formatted("print((x => x + 1)(2));\n");
    assert_formatted("print((let x = 1 in x).toString());\n");
}

#[test]
fn a_keyword_expression_is_the_last_operand_without_parentheses() {
    assert_formatted("print(1 + if (c) 2 else 3);\n");
    assert_formatted("print(1 + (if (c) 2 else 3) + 4);\n");
    assert_formatted("print(\"x\" @ let y = 1 in y);\n");
}

#[test]
fn lambdas_and_types_of_functions() {
    assert_formatted("let f = x => x + 1, g = (x: Number, y: Number): Number => x * y in f(g(2, 3));\n");
    assert_formatted(
        "function apply(f: (Number) -> Number, xs: Number[], ys: Number*): Number =>\n    f(xs[0]);\nprint(1);\n",
    );
    assert_formatted("print(() => 1);\n");
}

#[test]
fn macros_and_match() {
    assert_formatted(
        "def repeat(n: Number, *expr: Object): Object =>
    let total = n in
        while (total > 0) {
            total := total - 1;
            expr;
        };

def swap(@a: Object, @b: Object) {
    let temp: Object = a in {
        a := b;
        b := temp;
    };
}

def simplify(expr: Number) {
    match (expr) {
        case (x + 0) => simplify(x);
        case (x1 * (x2 + x3)) => simplify(x1) * simplify(x2 + x3);
        case (-x: Number) => x;
        default => expr;
    };
}

repeat(3) {
    swap(@a, @b);
};
",
    );
}

#[test]
fn comments_stay_with_the_lines_around_them() {
    let source = "// The program.
/* A block
   comment */
type A { // the type
    x = 1; // a property

    // A method.
    get() => self.x;
    // At the end of the type.
}
{
    print(1);   // one
    /* two */ print(2);
    // last
};
// The end.";
    assert_eq!(
        fmt(source),
        "// The program.
/* A block
   comment */
type A {
    // the type
    x = 1; // a property

    // A method.
    get() => self.x;
    // At the end of the type.
}
{
    print(1); // one
    /* two */
    print(2);
    // last
};
// The end.
"
    );
}

#[test]
fn a_comment_inside_an_expression_moves_before_the_next_line() {
    assert_eq!(
        fmt("{ print(1 + /* two */ 2); print(3); };"),
        "{
    print(1 + 2);
    /* two */
    print(3);
};
"
    );
}

#[test]
fn strings_with_comment_markers_are_not_comments() {
    assert_formatted("print(\"// not a comment /* either */\" @ '\\'//\\'');\n");
}

#[test]
fn blank_lines_are_kept_but_not_repeated() {
    assert_eq!(
        fmt("function f() => 1;\n\n\n\nfunction g() => 2;\nprint(f() + g());"),
        "function f() => 1;\n\nfunction g() => 2;\nprint(f() + g());\n"
    );
}

#[test]
fn a_program_with_parser_errors_is_not_formatted() {
    assert!(matches!(format("print(1 +);"), Err(FormatError::Parse(_))));
}

#[test]
fn hulk_fmt_writes_the_files_and_check_reports_them() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fmt_test");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("program.hulk");
    std::fs::write(&path, "print( 1+2 );").unwrap();

    let hulk = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_hulk"))
            .arg("fmt")
            .args(args)
            .arg(&path)
            .output()
            .unwrap()
    };

    let check = hulk(&["--check"]);
    assert!(!check.status.success());
    assert!(String::from_utf8_lossy(&check.stdout).contains("is not formatted"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "print( 1+2 );");

    assert!(hulk(&[]).status.success());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "print(1 + 2);\n");
    assert!(hulk(&["--check"]).status.success());

    std::fs::write(&path, "print(1 +);").unwrap();
    let broken = hulk(&[]);
    assert!(!broken.status.success());
    assert!(String::from_utf8_lossy(&broken.stderr).contains("Expected right expression"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "print(1 +);");
}

#[test]
fn the_indentation_can_be_spaces_or_tabs() {
    let source = "{ while (true) { print(1); }; };";
    assert_eq!(
        format_with(source, &Indent::spaces(2)).unwrap(),
        "{\n  while (true) {\n    print(1);\n  };\n};\n"
    );
    assert_eq!(
        format_with(source, &Indent::tab(4)).unwrap(),
        "{\n\twhile (true) {\n\t\tprint(1);\n\t};\n};\n"
    );
}
