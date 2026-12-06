//! The garbage collector of the MIPS runtime frees memory: a program that
//! allocates much more than its heap still runs. Needs `spim`.

use rusty_hulk::hulk_backend::Backend;
use rusty_hulk::hulk_mips::{spim_available, MipsBackend};
use rusty_hulk::{hulk_parser, hulk_semantic_check};

#[test]
fn a_small_heap_is_enough_with_the_collector() {
    if !spim_available() {
        eprintln!("spim is not installed: skipping");
        return;
    }

    // About 60 bytes of garbage per iteration: 1.8 MB in a 1 MB heap.
    let code = "
        type Box(v: Number) { v = v; get(): Number => self.v; }
        let total = 0, i = 0 in {
            while (i < 30000) {
                let b = new Box(i), s = \"x\" @ i in total := total + b.get();
                i := i + 1;
            };
            print(total);
        };
    ";
    let program = hulk_parser::parse_input(code).expect("parser errors");
    let checked = hulk_semantic_check::check(&program).expect("semantic errors");
    let backend = MipsBackend {
        heap_size: 1 << 20,
        gc_stress: false,
    };

    let mut out = vec![];
    let result = backend.execute(&checked, &mut out);

    assert_eq!(result.err().map(|e| e.message), None);
    assert_eq!(String::from_utf8(out).unwrap(), "449985000\n");
}
