//! Compilation to MIPS32 assembly, run with the SPIM simulator.

mod codegen;

use crate::hulk_ast::Span;
use crate::hulk_backend::{Backend, RuntimeError};
use crate::hulk_cil;
use crate::hulk_semantic_check::CheckedProgram;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// The line the runtime prints before a runtime error: the span of the
/// expression that failed and the message.
const ERROR_MARKER: &str = "@@HULK_ERROR@@ ";

/// What the runtime prints before running the program; anything before it is
/// SPIM's (SPIM 8.0 prints a banner even with -quiet).
const START_MARKER: &str = "@@HULK_START@@";

/// How long a program can run in SPIM.
const TIME_LIMIT: Duration = Duration::from_secs(60);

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
            "rusty-hulk-{}-{}.s",
            std::process::id(),
            RUNS.fetch_add(1, Ordering::Relaxed)
        ));
        let failure = |message: String| RuntimeError::new(message, Span::default());

        std::fs::write(&path, self.generate(program))
            .map_err(|e| failure(format!("Cannot write the assembly: {}", e)))?;
        let output = run_spim(&path);
        let _ = std::fs::remove_file(&path);
        let output = output.map_err(failure)?;

        let stdout = String::from_utf8_lossy(&output.stdout);
        let stdout = match stdout.find(START_MARKER) {
            Some(i) => &stdout[i + START_MARKER.len()..],
            None => &stdout[..],
        };
        let (program_output, error) = match stdout.find(ERROR_MARKER) {
            Some(i) => (&stdout[..i], Some(&stdout[i + ERROR_MARKER.len()..])),
            None => (&stdout[..], None),
        };

        out.write_all(program_output.as_bytes())
            .and_then(|_| out.flush())
            .map_err(|e| failure(format!("Cannot write the output: {}", e)))?;

        if let Some(error) = error {
            return Err(parse_error(error.trim_end()));
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !stderr.trim().is_empty() {
            return Err(failure(format!("spim failed: {}", stderr.trim())));
        }
        Ok(())
    }
}

/// Runs SPIM, killing it after `TIME_LIMIT`.
fn run_spim(path: &std::path::Path) -> Result<std::process::Output, String> {
    let mut child = Command::new("spim")
        .arg("-quiet")
        .args(SPIM_LIMITS)
        .arg("-file")
        .arg(path)
        // Without input, SPIM can never wait for it.
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot run spim, is it installed? {}", e))?;

    // Read the pipes while it runs, so a large output cannot block it.
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out_reader = std::thread::spawn(move || {
        let mut buffer = vec![];
        let _ = stdout.read_to_end(&mut buffer);
        buffer
    });
    let err_reader = std::thread::spawn(move || {
        let mut buffer = vec![];
        let _ = stderr.read_to_end(&mut buffer);
        buffer
    });

    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if start.elapsed() > TIME_LIMIT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("spim did not finish in {} seconds", TIME_LIMIT.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(5));
    };

    Ok(std::process::Output {
        status,
        stdout: out_reader.join().unwrap_or_default(),
        stderr: err_reader.join().unwrap_or_default(),
    })
}

/// `<start> <end> <message>`, as the runtime prints it.
fn parse_error(text: &str) -> RuntimeError {
    let mut parts = text.splitn(3, ' ');
    let start = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let end = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let message = parts.next().unwrap_or("").to_string();

    RuntimeError::new(message, Span::new(start, end))
}
