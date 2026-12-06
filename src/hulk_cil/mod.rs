//! Compilation to CIL, a three-address code after the BANNER IR of the HULK
//! book, and a virtual machine that executes it.

pub mod ir;
mod lower;
mod optimize;
mod printer;
mod vm;

use crate::hulk_ast::Span;
use crate::hulk_backend::{Backend, RuntimeError};
use crate::hulk_semantic_check::CheckedProgram;
pub use lower::lower;
pub use optimize::optimize;

/// The optimized CIL of a program.
pub fn compile(program: &CheckedProgram) -> ir::Program {
    let mut cil = lower(program);
    optimize(&mut cil);
    cil
}
use std::io::Write;

/// Deep recursion needs a bigger stack than the main thread's.
const STACK_SIZE: usize = 1 << 30;

/// Compiles programs to CIL and runs them in the CIL virtual machine.
#[derive(Default)]
pub struct CilBackend {
    /// Collect garbage at every safepoint after an allocation, to test that
    /// the collector sees every root.
    pub gc_stress: bool,
}

impl Backend for CilBackend {
    fn execute(&self, program: &CheckedProgram, out: &mut (dyn Write + Send)) -> Result<(), RuntimeError> {
        let cil = compile(program);

        std::thread::scope(|s| {
            std::thread::Builder::new()
                .stack_size(STACK_SIZE)
                .spawn_scoped(s, || vm::run(&cil, out, self.gc_stress))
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
