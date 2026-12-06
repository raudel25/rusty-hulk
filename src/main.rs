use rusty_hulk::hulk_cli::{hulk_cil, hulk_compile, hulk_help, hulk_help_command, hulk_run, MAIN_HELP};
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
            if args.len() < 3 {
                eprintln!("Error: Path is missing");
                eprintln!("Usage: {} run <file.hulk>", args[0]);
                process::exit(1);
            }

            match hulk_run(&args[2]) {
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