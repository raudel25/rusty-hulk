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