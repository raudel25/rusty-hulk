//! Compilation to CIL, a three-address code after the BANNER IR of the HULK
//! book, and a virtual machine that executes it.

pub mod ir;
mod lower;
mod printer;
mod vm;

use crate::hulk_ast::Span;
use crate::hulk_backend::{Backend, RuntimeError};
use crate::hulk_semantic_check::CheckedProgram;
pub use lower::lower;
use std::io::Write;

/// Deep recursion needs a bigger stack than the main thread's.
const STACK_SIZE: usize = 1 << 30;

/// Compiles programs to CIL and runs them in the CIL virtual machine.
pub struct CilBackend;

impl Backend for CilBackend {
    fn execute(&self, program: &CheckedProgram, out: &mut (dyn Write + Send)) -> Result<(), RuntimeError> {
        let cil = lower(program);

        std::thread::scope(|s| {
            std::thread::Builder::new()
                .stack_size(STACK_SIZE)
                .spawn_scoped(s, || vm::run(&cil, out))
                .map_err(|e| {
                    RuntimeError::new(format!("Cannot start the virtual machine: {}", e), Span::default())
                })?
                .join()
                .unwrap_or_else(|_| {
                    Err(RuntimeError::new("The virtual machine crashed".to_string(), Span::default()))
                })
        })
    }
}
