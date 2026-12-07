//! The native backends: the collector frees memory, and `hulk build` makes
//! executables. Skipped when this machine has no native target or no `cc`.

use rusty_hulk::hulk_backend::Backend;
use rusty_hulk::hulk_native::{NativeBackend, Target};
use rusty_hulk::{hulk_parser, hulk_semantic_check};
use std::process::Command;

fn host() -> Option<Target> {
    let target = Target::host().filter(|t| t.available());
    if target.is_none() {
        eprintln!("no native target on this machine: skipping");
    }
    target
}

#[test]
fn a_small_heap_is_enough_with_the_collector() {
    let Some(target) = host() else { return };

    // About 60 bytes of garbage per iteration: 6 MB in a 1 MB heap.
    let code = "
        type Box(v: Number) { v = v; get(): Number => self.v; }
        let total = 0, i = 0 in {
            while (i < 100000) {
                let b = new Box(i), s = \"x\" @ i in total := total + b.get();
                i := i + 1;
            };
            print(total);
        };
    ";
    let program = hulk_parser::parse_input(code).expect("parser errors");
    let checked = hulk_semantic_check::check(&program).expect("semantic errors");
    let backend = NativeBackend {
        target,
        heap_size: 1 << 20,
        gc_stress: false,
    };

    let mut out = vec![];
    let result = backend.execute(&checked, &mut out);

    assert_eq!(result.err().map(|e| e.message), None);
    assert_eq!(String::from_utf8(out).unwrap(), "4999950000\n");
}

#[test]
fn built_executables_report_errors_by_line() {
    let Some(target) = host() else { return };

    let code = "{\n    print(\"before\");\n    let v = [1, 2] in print(v[5]);\n};\n";
    let program = hulk_parser::parse_input(code).expect("parser errors");
    let checked = hulk_semantic_check::check(&program).expect("semantic errors");
    let executable = std::env::temp_dir().join(format!("rusty-hulk-native-test-{}", std::process::id()));

    NativeBackend::new(target)
        .build(&checked, Some(code), &executable)
        .expect("build");
    let output = Command::new(&executable).output().expect("run");
    let _ = std::fs::remove_file(&executable);

    assert_eq!(String::from_utf8_lossy(&output.stdout), "before\n");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Runtime error at line 3, column 29: Index 5 out of range for vector of size 2\n"
    );
    assert_eq!(output.status.code(), Some(1));
}
