use rusty_hulk::hulk_ast::{BinaryOp, Expr, MacroParamKind, Node, Pattern, UnaryOp};
use rusty_hulk::hulk_parser;

#[test]
fn test_1() {
    let code = "
    3+3;
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_2() {
    let code = "
    let a=2, b=3, c= let c=0 in c*c in {
        2+2;
        a:= (for(i in range(1,10)) b:=b+1);
    }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_3() {
    let code = "
    if (true) print(\"true\")
    elif (false) print(\"true\")
    else {
    while(true) print(\"hello\");
    print(\"halting problem\");
    };
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_4() {
    let code = "
    function hola1(a,b)=>{4+{4.003+2; 3;};};
    function hola2(a,b){4+{4.003+2; 3;};}
    function hola3(a,b)=>4+{4.003+2; 3;};
    
    3+3;
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_5() {
    let code = "
    let a = \"hello\" @@ \"world\" in {
                print(a);
                print(\"hello\" @ \"world\");
            }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_6() {
    let code = "
              let a = true in {
                print(a);
                print(!a);
                print(a & false);
                print(a | false);
                1 != 2;
                if (1 != 2) {
                    print(3);
                }
                else {
                    print(5);
                };
                1 > 2;
                1 <= 2;
                1 >= 2;
            }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_7() {
    let code = "
    let a = 2 + 3 * 4 in {
                print(a);
                +3;
                -3;
                3+3;
                3 / 3;
            }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_8() {
    let code = "
            let a = 2, b = 4, c = 8 in {
                print(a * b - c);
                a := 5;
                print(a);
            }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_9() {
    let code = "
     let a = [2, 3, 4, 5] in {
                print(a);
                print(a[2]);
                a[2] := 9;
                print(a);
            }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_10() {
    let code = "
         let a=[e^2 || e in range(3)] in print(a);
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_11() {
    let code = "
        let a = [2, 3, 4, 5] in {
                let w = 2 in while (true) {
                    print(3);
                };
            }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_12() {
    let code = "
             /* klsdvmkm +/**-//9++ 
    //         lkdnkn;2333@@@334667; */
    //         hello := 34 + 4;
    2+2;
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_13() {
    let code = "
      let a = '2333' in {
                let s = let w = 9 in w * 2 in 23;
            }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_14() {
    let code = "
       for (i in [22, 33, 44]) {
                print(i);
            }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_15() {
    let code = "
    if (true) {
            hello := 3;
        } elif (false) {
            2 + 3;
        } else {
            3 + 3;
        }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_16() {
    let code = "
      type A inherits B {
            w = 1;
            hello():Object { print('hello'); }
            qwe(a: Number): Number => a + a;
        }

        let a: A = new A() in {
            a.hello();
            print(a.qwe(2));
        }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_17() {
    let code = "
            type B(w: Number) {
                w = w;
            }
            
            type E(w: Number) inherits B(w) {
                hello():Object => print(w);
            }
            
            let a = 2 in {
                let b = 3 in {
                    let c = a + b in {
                        let d: E = new E(c) in {
                            d.hello();
                        };
                    };
                };
            }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_18() {
    let code = "
       protocol A extends B{
            hash():Number;
        }

        print('hello');
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_19() {
    let code = "
    type Person {
        name = 'Alex';

        hello():Object => print('Hello'@@name);
    }

    let p = new Person() in {
        if (p is Person) p.hello()
        else {
            print('Isnt a person');
            let z = p as Person in {
                 z.hello();
            };
        };
    }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}

#[test]
fn test_20() {
    let code = "
    function count(vector: String[]): Number
        => let a = 0 in
            for (char in vector)
                let b = a in a := b + 1;

    let a = ['h', 'e', 'l', 'l', 'o'] in {
        let b: Number[][] = [[1, 2], [3, 4]] in print('hello');
        print(count(a));
    }
    ";

    assert!(hulk_parser::parse_input(code).is_ok())
}
fn main_expr(code: &str) -> Expr {
    let program = hulk_parser::parse_input(code).expect("parser errors");

    match program.into_iter().last() {
        Some(Node::Expression(expr)) => expr,
        _ => panic!("no main expression"),
    }
}

#[test]
fn keyword_expression_as_last_operand() {
    // 1 + (if (true) 2 else (3 + 4))
    match main_expr("1 + if (true) 2 else 3 + 4;") {
        Expr::BinaryOp {
            op: BinaryOp::Add,
            rhs,
            ..
        } => match *rhs {
            Expr::IfElse { else_branch, .. } => {
                assert!(matches!(*else_branch, Expr::BinaryOp { op: BinaryOp::Add, .. }))
            }
            other => panic!("expected if, got {:?}", other),
        },
        other => panic!("expected +, got {:?}", other),
    }
}

#[test]
fn keyword_expressions_after_every_operator() {
    for code in [
        "let t = 0 in t := t + if (true) 1 else 0;",
        "1 + let a = 2 in a;",
        "2 * while (false) 1;",
        "\"n: \" @ for (i in range(0, 3)) i;",
        "true & if (true) false else true;",
        "false | if (true) false else true;",
        "1 == if (true) 1 else 2;",
        "2 ^ if (true) 1 else 2;",
    ] {
        assert!(hulk_parser::parse_input(code).is_ok(), "{}", code);
    }
}

#[test]
fn unary_operators_before_keyword_expressions() {
    assert!(matches!(
        main_expr("-if (true) 1 else 2;"),
        Expr::UnaryOp { op: UnaryOp::Negate, .. }
    ));
    assert!(matches!(
        main_expr("!if (true) false else true;"),
        Expr::UnaryOp { op: UnaryOp::Not, .. }
    ));
}

#[test]
fn assignment_takes_a_whole_expression() {
    match main_expr("x := if (true) 1 else 2;") {
        Expr::Assign { expr, .. } => assert!(matches!(*expr, Expr::IfElse { .. })),
        other => panic!("expected :=, got {:?}", other),
    }
    match main_expr("x := \"a\" @ \"b\";") {
        Expr::Assign { expr, .. } => {
            assert!(matches!(*expr, Expr::BinaryOp { op: BinaryOp::Concat, .. }))
        }
        other => panic!("expected :=, got {:?}", other),
    }
}

#[test]
fn generator_with_single_bar() {
    assert!(matches!(main_expr("[x^2 | x in range(1, 10)];"), Expr::VecExpr { .. }));
    assert!(matches!(main_expr("[x || x in range(1, 10)];"), Expr::VecExpr { .. }));
}

#[test]
fn bar_in_vectors_is_still_or() {
    match main_expr("[a | b];") {
        Expr::Vector(elements, _) => {
            assert!(matches!(elements[0], Expr::BinaryOp { op: BinaryOp::Or, .. }))
        }
        other => panic!("expected a vector, got {:?}", other),
    }
    match main_expr("[a | b | x in xs];") {
        Expr::VecExpr { expr, .. } => {
            assert!(matches!(*expr, Expr::BinaryOp { op: BinaryOp::Or, .. }))
        }
        other => panic!("expected a generator, got {:?}", other),
    }
}

#[test]
fn lambdas_with_return_type() {
    for code in [
        "(x: Number): Boolean => x > 0;",
        "(x): Boolean => x > 0;",
        "(a, b): Number => a + b;",
        "(): Number => 1;",
    ] {
        match main_expr(code) {
            Expr::Lambda { return_type, .. } => assert!(return_type.is_some(), "{}", code),
            other => panic!("expected a lambda in {}, got {:?}", code, other),
        }
    }

    match main_expr("(x: Number) => x;") {
        Expr::Lambda { return_type, .. } => assert!(return_type.is_none()),
        other => panic!("expected a lambda, got {:?}", other),
    }
}

/// Parser errors as (line, message).
fn parse_errors(code: &str) -> Vec<(usize, String)> {
    match hulk_parser::parse_input(code) {
        Ok(_) => vec![],
        Err(errors) => errors
            .into_iter()
            .map(|e| (code[..e.span.start].matches('\n').count() + 1, e.message))
            .collect(),
    }
}

fn single_parse_error(code: &str, line: usize, message: &str) {
    assert_eq!(parse_errors(code), vec![(line, message.to_string())], "{}", code);
}

#[test]
fn let_without_in() {
    let message =
        "Expected 'in' and a body after the let variables: let is an expression, as in let x = 1 in x + 1";

    single_parse_error("{ 1;\n  let a = b;\n};", 2, message);
    single_parse_error("let a = b;", 1, message);
}

#[test]
fn if_without_else() {
    single_parse_error(
        "{ 1;\n  if (true) 1;\n};",
        2,
        "Expected 'else' branch: every if needs one",
    );
}

#[test]
fn missing_right_operand() {
    single_parse_error("{ 1;\n  1 + ;\n};", 2, "Expected right expression");
    single_parse_error("{ 1;\n  1 - ;\n};", 2, "Expected right expression");
}

#[test]
fn missing_expression_after_comma() {
    single_parse_error("{ 1;\n  f(1, );\n};", 2, "Expected an expression after ','");
    single_parse_error(
        "let a = 1, in a;",
        1,
        "Expected a variable declaration after ','",
    );
}

#[test]
fn unclosed_brackets() {
    single_parse_error("{ 1;\n  [1, 2;\n};", 2, "Expected ']' to close the vector");
    single_parse_error("{ 1;\n  (1 + 2;\n};", 2, "Expected ')'");
}

#[test]
fn type_members_keep_declaration_order() {
    let program =
        hulk_parser::parse_input("type A { a = 1; f() => 1; b = 2; g() => 2; c = 3; } 1;").unwrap();

    let Node::Type {
        properties,
        functions,
        ..
    } = &program[0]
    else {
        panic!("expected a type");
    };

    let properties: Vec<String> = properties.iter().map(|(p, _)| p.name()).collect();
    let functions: Vec<String> = functions
        .iter()
        .map(|f| match f {
            Node::Function { d, .. } => d.name(),
            _ => panic!("expected a method"),
        })
        .collect();

    assert_eq!(properties, vec!["a", "b", "c"]);
    assert_eq!(functions, vec!["f", "g"]);
}

/// The main expression of a program, written with the operators as
/// functions: `pow(2, neg(2))`.
fn shape(code: &str) -> String {
    fn show(e: &Expr) -> String {
        match e {
            Expr::Number(n, _) => n.clone(),
            Expr::Variable(name, _) => name.clone(),
            Expr::UnaryOp { op: UnaryOp::Negate, expr, .. } => format!("neg({})", show(expr)),
            Expr::BinaryOp { lhs, op, rhs, .. } => {
                let name = match op {
                    BinaryOp::Add => "add",
                    BinaryOp::Subtract => "sub",
                    BinaryOp::Multiply => "mul",
                    BinaryOp::Divide => "div",
                    BinaryOp::Power => "pow",
                    BinaryOp::Modulus => "mod",
                    _ => "op",
                };
                format!("{}({}, {})", name, show(lhs), show(rhs))
            }
            Expr::IfElse { .. } => "if".to_string(),
            other => format!("{:?}", other),
        }
    }

    let program = hulk_parser::parse_input(code).expect("parser errors");
    match program.last() {
        Some(Node::Expression(e)) => show(e),
        _ => panic!("no main expression"),
    }
}

#[test]
fn signs_after_operators() {
    assert_eq!(shape("2 ^ -2;"), "pow(2, neg(2))");
    assert_eq!(shape("7 % -3;"), "mod(7, neg(3))");
    assert_eq!(shape("1 - -2;"), "sub(1, neg(2))");
    assert_eq!(shape("2 * -3;"), "mul(2, neg(3))");
    assert_eq!(shape("- -4;"), "neg(neg(4))");
    assert_eq!(shape("2 * +3;"), "mul(2, 3)");
}

#[test]
fn signs_bind_looser_than_power() {
    assert_eq!(shape("-2 ^ 2;"), "neg(pow(2, 2))");
    assert_eq!(shape("-3 * 2 + 1;"), "add(mul(neg(3), 2), 1)");
}

#[test]
fn signs_before_keyword_expressions() {
    assert_eq!(shape("2 * -if (true) 1 else 2;"), "mul(2, neg(if))");
    assert_eq!(shape("2 ^ -if (true) 1 else 2;"), "pow(2, neg(if))");
}

// Macros (L1224)

fn macro_params(code: &str) -> Vec<(MacroParamKind, String)> {
    let program = hulk_parser::parse_input(code).expect("parser errors");
    match &program[0] {
        Node::Macro { params, .. } => params.iter().map(|p| (p.kind.clone(), p.name.clone())).collect(),
        other => panic!("expected a macro, got {:?}", other),
    }
}

#[test]
fn macro_declarations() {
    use MacroParamKind::*;

    let repeat = "def repeat(n: Number, *expr: Object): Object =>
        let total = n in while (total >= 0) { total := total - 1; expr; }; 1;";
    assert_eq!(
        macro_params(repeat),
        vec![(Value, "n".to_string()), (Body, "expr".to_string())]
    );

    let swap = "def swap(@a: Object, @b: Object) {
        let temp: Object = a in { a := b; b := temp; };
    } 1;";
    assert_eq!(
        macro_params(swap),
        vec![(Symbol, "a".to_string()), (Symbol, "b".to_string())]
    );

    let placeholder = "def repeat($iter: Number, n: Number, *expr: Object) { expr; } 1;";
    assert_eq!(macro_params(placeholder)[0], (Placeholder, "iter".to_string()));
}

#[test]
fn macro_invocations() {
    let program =
        hulk_parser::parse_input("let x = 1, y = 2 in { swap(@x, @y); repeat(10) { print(x); }; };").unwrap();
    let Some(Node::Expression(Expr::Let { expr, .. })) = program.last() else {
        panic!("expected a let");
    };
    let Expr::Block { exprs, .. } = expr.as_ref() else { panic!("expected a block") };

    assert!(matches!(
        &exprs[0],
        Expr::FunctionCall { args, .. } if matches!(args.as_slice(), [Expr::Symbol(a, _), Expr::Symbol(b, _)] if a == "x" && b == "y")
    ));
    assert!(matches!(&exprs[1], Expr::BlockCall { args, .. } if args.len() == 1));
}

#[test]
fn match_with_patterns() {
    let code = "def simplify(expr: Number) {
        match (expr) {
            case (x1: Number + 0) => simplify(x1);
            case (x1: Number * x2: Number) => simplify(x1) * simplify(x2);
            case (-x) => x;
            default => expr;
        };
    } 1;";
    let program = hulk_parser::parse_input(code).expect("parser errors");
    let Node::Macro { body, .. } = &program[0] else { panic!("expected a macro") };
    let Expr::Block { exprs, .. } = body.as_ref() else { panic!("expected a block") };
    let Expr::Match { cases, .. } = &exprs[0] else { panic!("expected a match") };

    assert_eq!(cases.len(), 4);
    assert!(matches!(&cases[0].pattern, Some(Pattern::Binary { op: BinaryOp::Add, rhs, .. }) if matches!(rhs.as_ref(), Pattern::Literal(_))));
    assert!(matches!(&cases[1].pattern, Some(Pattern::Binary { op: BinaryOp::Multiply, .. })));
    assert!(matches!(&cases[2].pattern, Some(Pattern::Unary { op: UnaryOp::Negate, .. })));
    assert!(cases[3].pattern.is_none());
}

#[test]
fn identifiers_start_with_a_letter() {
    // L327: a letter, then letters, digits and `_`.
    single_parse_error(
        "let _x = 1 in 2;",
        1,
        "Identifier _x must start with a letter",
    );
    single_parse_error(
        "function f(a) => a;\nprint(_);",
        2,
        "Identifier _ must start with a letter",
    );
}

#[test]
fn identifiers_can_have_underscores_after_the_first_letter() {
    assert!(hulk_parser::parse_input("let x_1 = 1, a__b_ = 2 in print(x_1 + a__b_);").is_ok());
}
