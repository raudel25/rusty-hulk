//! The text of the CIL, to keep its format stable. What the CIL does is tested
//! by running `tests/programs` with the CIL backend.

use rusty_hulk::hulk_cil::lower;
use rusty_hulk::{hulk_parser, hulk_semantic_check};

/// The text of the type or function `name` in the CIL of `code`.
fn cil_of(code: &str, name: &str) -> String {
    let program = hulk_parser::parse_input(code).expect("parser errors");
    let checked = hulk_semantic_check::check(&program).expect("semantic errors");
    let cil = lower(&checked);

    if let Some(t) = cil.types.iter().find(|t| t.name == name) {
        return t.to_string();
    }
    cil.functions
        .iter()
        .find(|f| f.name == name)
        .unwrap_or_else(|| panic!("no type or function {}", name))
        .to_string()
}

#[test]
fn function_with_a_conditional() {
    let code = "function sign(x: Number): Number => if (x < 0) -1 else 1; sign(2);";

    assert_eq!(
        cil_of(code, "sign"),
        "\
function sign {
    PARAM x_0 ;
    LOCAL t0 ;
    LOCAL t1 ;
    LOCAL t2 ;
    LOCAL t3 ;
    LOCAL t4 ;
    LOCAL t5 ;
    LOCAL t6 ;
    t0 = x_0 ;
    t1 = 0 ;
    t2 = t0 < t1 ;
    IF t2 GOTO L0 ;
    t4 = 1 ;
    t3 = t4 ;
    GOTO L1 ;
  LABEL L0 ;
    t5 = 1 ;
    t6 = NEG t5 ;
    t3 = t6 ;
  LABEL L1 ;
    RETURN t3 ;
}
"
    );
}

#[test]
fn type_with_inheritance() {
    let code = "
        type A(x: Number) { x = x; get(): Number => self.x; }
        type B inherits A { get(): Number => base() + 1; }
        new B(1).get();
    ";

    assert_eq!(
        cil_of(code, "B"),
        "\
type B inherits A {
    attribute A.x ;
    method equals : Object.equals ;
    method hash : Object.hash ;
    method toString : Object.toString ;
    method get : B.get ;
    conforms A, B, Object ;
}
"
    );
    assert_eq!(
        cil_of(code, "B.$init"),
        "\
function B.$init {
    PARAM self ;
    PARAM x_0 ;
    LOCAL t0 ;
    PARAM self ;
    PARAM x_0 ;
    t0 = CALL A.$init ;
    RETURN self ;
}
"
    );
    assert_eq!(
        cil_of(code, "B.get"),
        "\
function B.get {
    PARAM self ;
    LOCAL t0 ;
    LOCAL t1 ;
    LOCAL t2 ;
    LOCAL t3 ;
    t0 = self ;
    PARAM t0 ;
    t1 = CALL A.get ;
    t2 = 1 ;
    t3 = t1 + t2 ;
    RETURN t3 ;
}
"
    );
}
