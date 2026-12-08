use rusty_hulk::hulk_cli::{
    hulk_asm, hulk_build, hulk_cil, hulk_compile, hulk_fmt, hulk_help, hulk_help_command, hulk_mips, hulk_run,
    BACKENDS,
    MAIN_HELP,
};
use rusty_hulk::hulk_fmt::Indent;
use rusty_hulk::hulk_lsp::hulk_lsp;
use std::{env, process};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const NAME: &str = env!("CARGO_PKG_NAME");
const AUTHORS: &str = env!("CARGO_PKG_AUTHORS");
const DESCRIPTION: &str = env!("CARGO_PKG_DESCRIPTION");

fn main() {
    let args = env::args().collect::<Vec<String>>();

    if args.len() < 2 {
        eprint!("{}", MAIN_HELP);
        process::exit(1);
    }

    match args[1].as_str() {
        "compile" => {
            if args.len() < 3 {
                eprintln!("Error: Path is missing");
                eprintln!("Usage: {} compile <file.hulk>", args[0]);
                process::exit(1);
            }

            match hulk_compile(&args[2]) {
                true => {
                    process::exit(0);
                }
                false => {
                    process::exit(1);
                }
            }
        }

        "run" => {
            let mut backend = BACKENDS[0];
            let mut path = None;
            let mut rest = args[2..].iter();

            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "--backend" => match rest.next() {
                        Some(name) => backend = name,
                        None => {
                            eprintln!("Error: Missing backend name after --backend");
                            eprintln!("Available backends: {}", BACKENDS.join(", "));
                            process::exit(1);
                        }
                    },
                    _ => path = Some(arg),
                }
            }

            let Some(path) = path else {
                eprintln!("Error: Path is missing");
                eprintln!("Usage: {} run [--backend <name>] <file.hulk>", args[0]);
                process::exit(1);
            };

            match hulk_run(path, backend) {
                true => {
                    process::exit(0);
                }
                false => {
                    process::exit(1);
                }
            }
        }

        "cil" => {
            if args.len() < 3 {
                eprintln!("Error: Path is missing");
                eprintln!("Usage: {} cil <file.hulk>", args[0]);
                process::exit(1);
            }

            match hulk_cil(&args[2]) {
                true => process::exit(0),
                false => process::exit(1),
            }
        }

        "mips" => {
            if args.len() < 3 {
                eprintln!("Error: Path is missing");
                eprintln!("Usage: {} mips <file.hulk>", args[0]);
                process::exit(1);
            }

            match hulk_mips(&args[2]) {
                true => process::exit(0),
                false => process::exit(1),
            }
        }

        "build" => {
            let mut output = None;
            let mut path = None;
            let mut rest = args[2..].iter();
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "-o" => output = rest.next().map(String::as_str),
                    _ => path = Some(arg.as_str()),
                }
            }
            let Some(path) = path else {
                eprintln!("Error: Path is missing");
                eprintln!("Usage: {} build <file.hulk> [-o <executable>]", args[0]);
                process::exit(1);
            };
            process::exit(if hulk_build(path, output) { 0 } else { 1 });
        }

        "asm" => {
            let mut target = None;
            let mut path = None;
            let mut rest = args[2..].iter();
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "--target" => target = rest.next().map(String::as_str),
                    _ => path = Some(arg.as_str()),
                }
            }
            let Some(path) = path else {
                eprintln!("Error: Path is missing");
                eprintln!("Usage: {} asm [--target arm64|x86-64] <file.hulk>", args[0]);
                process::exit(1);
            };
            process::exit(if hulk_asm(path, target) { 0 } else { 1 });
        }

        "fmt" => {
            let mut check = false;
            let mut indent = Indent::default();
            let mut paths = Vec::new();
            let mut rest = args[2..].iter();
            while let Some(arg) = rest.next() {
                match arg.as_str() {
                    "--check" => check = true,
                    "--indent" => {
                        indent = match rest.next().map(String::as_str) {
                            Some("tab") => Indent::tab(4),
                            Some(n) => match n.parse::<usize>() {
                                Ok(n) if (1..=16).contains(&n) => Indent::spaces(n),
                                _ => {
                                    eprintln!("Error: --indent takes a number of spaces (1 to 16) or tab");
                                    process::exit(1);
                                }
                            },
                            None => {
                                eprintln!("Error: Missing value after --indent");
                                process::exit(1);
                            }
                        }
                    }
                    _ => paths.push(arg.as_str()),
                }
            }
            if paths.is_empty() {
                eprintln!("Error: Path is missing");
                eprintln!("Usage: {} fmt [--check] [--indent <n|tab>] <file.hulk>...", args[0]);
                process::exit(1);
            }
            process::exit(if hulk_fmt(&paths, check, &indent) { 0 } else { 1 });
        }

        "lsp" => process::exit(if hulk_lsp() { 0 } else { 1 }),

        "--version" | "-v" => {
            show_version();
            process::exit(0);
        }

        "--help" | "-h" => {
            if args.len() < 3 {
                hulk_help();
                process::exit(0);
            }

            match hulk_help_command(&args[2]) {
                true => process::exit(0),
                false => process::exit(1)
            }
        }

        unknown_command => {
            eprintln!("Error: Unknown command '{}'", unknown_command);
            eprintln!("Use --help for more information");
            process::exit(1);
        }
    }
}

fn show_version() {
    println!("{} {}", NAME, VERSION);

    if !AUTHORS.is_empty() {
        println!("Developed by: {}", AUTHORS);
    }
    
    if !DESCRIPTION.is_empty() {
        println!("Description: {}", DESCRIPTION);
    }

    if cfg!(debug_assertions) {
        println!("Mode: Debug");
    } else {
        println!("Mode: Release");
    }
}