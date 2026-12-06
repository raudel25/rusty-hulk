mod builtins;
mod environment;
mod evaluator;
mod runtime_types;
mod value;

use crate::hulk_ast::{Node, Span};
use crate::hulk_backend::{Backend, RuntimeError};
use crate::hulk_parser;
use crate::hulk_semantic_check::CheckedProgram;
use builtins::RANGE_PRELUDE;
use evaluator::Evaluator;
use runtime_types::RuntimeTypes;
use std::io::Write;

/// Deep recursion needs a bigger stack than the main thread's.
const STACK_SIZE: usize = 1 << 30;

/// Executes programs by walking their AST.
pub struct Interpreter;

impl Backend for Interpreter {
    fn execute(&self, program: &CheckedProgram, out: &mut (dyn Write + Send)) -> Result<(), RuntimeError> {
        std::thread::scope(|s| {
            std::thread::Builder::new()
                .stack_size(STACK_SIZE)
                .spawn_scoped(s, || run(program, out))
                .map_err(|e| {
                    RuntimeError::new(format!("Cannot start the interpreter: {}", e), Span::default())
                })?
                .join()
                .unwrap_or_else(|_| {
                    Err(RuntimeError::new("The interpreter crashed".to_string(), Span::default()))
                })
        })
    }
}

fn run(checked: &CheckedProgram, out: &mut dyn Write) -> Result<(), RuntimeError> {
    let prelude = hulk_parser::parse_input(RANGE_PRELUDE).expect("the prelude must parse");

    let mut types = RuntimeTypes::new();
    types.collect(&prelude);
    types.collect(&checked.program);

    let mut evaluator = Evaluator::new(&types, checked, &mut *out);
    for node in &checked.program {
        if let Node::Expression(main) = node {
            evaluator.eval(main)?;
        }
    }
    drop(evaluator);

    out.flush()
        .map_err(|e| RuntimeError::new(format!("Cannot write the output: {}", e), Span::default()))
}
