//! Compilation to MIPS32 assembly, run with the SPIM simulator.

pub(crate) mod codegen;

use crate::hulk_ast::Span;
use crate::hulk_backend::{Backend, RuntimeError};
use crate::hulk_cil;
use crate::hulk_semantic_check::CheckedProgram;
use crate::hulk_backend::process::{forward_output, run_with_time_limit};
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};


/// SPIM's limits for the stack and the heap, large enough for 10000 nested
/// calls.
const SPIM_LIMITS: [&str; 4] = ["-lstack", "400000000", "-ldata", "400000000"];

/// The default size of the heap: 64 MB.
pub const HEAP_SIZE: usize = 64 << 20;

/// The MIPS assembly of a program, with the default options.
pub fn generate(program: &CheckedProgram) -> String {
    MipsBackend::default().generate(program)
}

/// Whether the `spim` simulator is installed.
pub fn spim_available() -> bool {
    Command::new("spim")
        .arg("-quiet")
        .arg("-file")
        .arg("/dev/null")
        .stdin(Stdio::null())
        .output()
        .is_ok()
}

/// Compiles programs to MIPS and runs them with SPIM.
pub struct MipsBackend {
    /// Bytes of the arena of the heap.
    pub heap_size: usize,
    /// Collect garbage at every safepoint after an allocation, to test that
    /// the collector sees every root.
    pub gc_stress: bool,
}

impl Default for MipsBackend {
    fn default() -> Self {
        MipsBackend {
            heap_size: HEAP_SIZE,
            gc_stress: false,
        }
    }
}

impl MipsBackend {
    pub fn generate(&self, program: &CheckedProgram) -> String {
        let options = codegen::Options {
            heap_size: self.heap_size,
            gc_stress: self.gc_stress,
        };
        codegen::generate(&hulk_cil::compile(program), &options)
    }
}

impl Backend for MipsBackend {
    fn execute(&self, program: &CheckedProgram, out: &mut (dyn Write + Send)) -> Result<(), RuntimeError> {
        static RUNS: AtomicUsize = AtomicUsize::new(0);

        let path = std::env::temp_dir().join(format!(
            "rusty-hulk-mips-{}-{}.s",
            std::process::id(),
            RUNS.fetch_add(1, Ordering::Relaxed)
        ));
        let failure = |message: String| RuntimeError::new(message, Span::default());

        std::fs::write(&path, self.generate(program))
            .map_err(|e| failure(format!("Cannot write the assembly: {}", e)))?;
        let mut command = Command::new("spim");
        command.arg("-quiet").args(SPIM_LIMITS).arg("-file").arg(&path);
        let output = run_with_time_limit(command, "spim");
        let _ = std::fs::remove_file(&path);

        // SPIM always exits with 0 and reports its own problems on stdout or
        // stderr; the program's errors come marked.
        let output = output.map_err(failure)?;
        forward_output(&output, "spim", out)
    }
}
