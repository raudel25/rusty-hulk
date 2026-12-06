//! Runs every program in `tests/programs` with every backend and compares the
//! result with the expected files next to it:
//!
//! - `name.out`: what the program prints (empty if missing);
//! - `name.err`: the runtime error, as the CLI shows it (the program must not
//!   fail if missing).
//!
//! `HULK_BLESS=1 cargo test --test programs_test` writes the expected files
//! from the output of the first backend; review them before committing.
//! `HULK_PROGRAM=name` runs only the programs whose name contains `name`.

use rusty_hulk::hulk_backend::Backend;
use rusty_hulk::hulk_cil::CilBackend;
use rusty_hulk::hulk_cli::display_error;
use rusty_hulk::hulk_interpreter::Interpreter;
use rusty_hulk::hulk_mips::{spim_available, MipsBackend};
use rusty_hulk::hulk_native::{NativeBackend, Target};
use rusty_hulk::{hulk_parser, hulk_semantic_check};
use std::fs;
use std::path::{Path, PathBuf};

/// The interpreter, the reference, goes first. MIPS needs the `spim`
/// simulator (`brew install spim`), and the native backends a `cc` and a
/// machine that runs their code; the ones that are not available are
/// skipped.
fn backends() -> Vec<(&'static str, Box<dyn Backend>)> {
    let mut backends: Vec<(&'static str, Box<dyn Backend>)> =
        vec![
            ("interpreter", Box::new(Interpreter)),
            ("cil", Box::new(CilBackend::default())),
            ("cil-gc-stress", Box::new(CilBackend { gc_stress: true })),
        ];

    if spim_available() {
        backends.push(("mips", Box::new(MipsBackend::default())));
        backends.push((
            "mips-gc-stress",
            Box::new(MipsBackend {
                heap_size: 4 << 20,
                gc_stress: true,
            }),
        ));
    } else {
        eprintln!("spim is not installed: skipping the MIPS backend");
    }

    // Native code for the targets this machine can build and run.
    for (name, stress_name, target) in [
        ("arm64", "arm64-gc-stress", Some(Target::Arm64MacOs)),
        ("x86-64", "x86-64-gc-stress", Target::x86_64()),
    ] {
        let Some(target) = target.filter(|t| t.available()) else {
            eprintln!("cannot build and run {}: skipping it", name);
            continue;
        };
        backends.push((name, Box::new(NativeBackend::new(target))));
        backends.push((
            stress_name,
            Box::new(NativeBackend {
                target,
                heap_size: 4 << 20,
                gc_stress: true,
            }),
        ));
    }
    backends
}

struct Outcome {
    out: String,
    err: String,
}

fn execute(backend: &dyn Backend, path: &Path) -> Result<Outcome, String> {
    let source = fs::read_to_string(path).map_err(|e| e.to_string())?;

    let program = hulk_parser::parse_input(&source).map_err(|errors| {
        let messages: Vec<String> = errors
            .iter()
            .map(|e| display_error("Parser", &e.message, &e.span, &source))
            .collect();
        messages.join("\n")
    })?;
    let checked = hulk_semantic_check::check(&program).map_err(|errors| {
        let messages: Vec<String> = errors
            .iter()
            .map(|e| display_error("Semantic", &e.message, &e.span, &source))
            .collect();
        messages.join("\n")
    })?;

    let mut out: Vec<u8> = vec![];
    let err = match backend.execute(&checked, &mut out) {
        Ok(()) => String::new(),
        Err(e) => display_error("Runtime", &e.message, &e.span, &source) + "\n",
    };

    Ok(Outcome {
        out: String::from_utf8_lossy(&out).into_owned(),
        err,
    })
}

fn programs() -> Vec<PathBuf> {
    let filter = std::env::var("HULK_PROGRAM").unwrap_or_default();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/programs");

    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .expect("tests/programs must exist")
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "hulk"))
        .filter(|path| path.file_stem().unwrap().to_string_lossy().contains(&filter))
        .collect();
    paths.sort();
    paths
}

fn expected(path: &Path, extension: &str) -> String {
    fs::read_to_string(path.with_extension(extension)).unwrap_or_default()
}

/// Writes `content` to the expected file, or removes it if empty.
fn bless(path: &Path, extension: &str, content: &str) {
    let file = path.with_extension(extension);

    if content.is_empty() {
        let _ = fs::remove_file(file);
    } else {
        fs::write(file, content).unwrap();
    }
}

/// The failures of one program in every backend.
fn check_program(path: &Path, blessing: bool) -> Vec<String> {
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    let mut failures = vec![];

    for (i, (backend_name, backend)) in backends().iter().enumerate() {
        let outcome = match execute(backend.as_ref(), path) {
            Ok(outcome) => outcome,
            Err(errors) => {
                failures.push(format!("{} does not compile:\n{}", name, errors));
                break;
            }
        };

        if blessing && i == 0 {
            bless(path, "out", &outcome.out);
            bless(path, "err", &outcome.err);
            continue;
        }

        for (what, extension, actual) in [
            ("output", "out", &outcome.out),
            ("error", "err", &outcome.err),
        ] {
            let expected = expected(path, extension);
            if *actual != expected {
                failures.push(format!(
                    "{} ({}): unexpected {}\n--- expected\n{}--- got\n{}",
                    name, backend_name, what, expected, actual
                ));
            }
        }
    }
    failures
}

/// The programs run in parallel: the native backends spend most of their
/// time in `cc`.
#[test]
fn programs_produce_the_expected_output() {
    let blessing = std::env::var("HULK_BLESS").is_ok_and(|v| v == "1");
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let programs = programs();

    let mut failures = vec![];
    for chunk in programs.chunks(threads) {
        let results: Vec<Vec<String>> = std::thread::scope(|s| {
            let handles: Vec<_> = chunk
                .iter()
                .map(|path| s.spawn(move || check_program(path, blessing)))
                .collect();
            handles.into_iter().map(|h| h.join().unwrap()).collect()
        });
        failures.extend(results.into_iter().flatten());
    }

    assert!(failures.is_empty(), "\n{}", failures.join("\n\n"));
}
