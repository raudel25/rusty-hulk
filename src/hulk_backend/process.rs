//! Running a compiled program (in SPIM or natively) and reading its output.
//! The runtimes print `@@HULK_START@@` before the program runs, and a runtime
//! error as `@@HULK_ERROR@@ <start> <end> <message>`.

use crate::hulk_ast::Span;
use crate::hulk_backend::RuntimeError;
use std::io::{Read, Write};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

/// How long a compiled program can run.
pub const TIME_LIMIT: Duration = Duration::from_secs(60);

const START_MARKER: &str = "@@HULK_START@@";
const ERROR_MARKER: &str = "@@HULK_ERROR@@ ";

/// Runs a command without input, killing it after `TIME_LIMIT`.
pub fn run_with_time_limit(mut command: Command, what: &str) -> Result<Output, String> {
    let mut child = command
        // Without input, the program can never wait for it.
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot run {}: {}", what, e))?;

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
            return Err(format!("{} did not finish in {} seconds", what, TIME_LIMIT.as_secs()));
        }
        std::thread::sleep(Duration::from_millis(5));
    };

    Ok(Output {
        status,
        stdout: out_reader.join().unwrap_or_default(),
        stderr: err_reader.join().unwrap_or_default(),
    })
}

/// Writes the output of the program to `out` and returns its runtime error,
/// if it had one. Anything before the start marker is not the program's.
pub fn forward_output(output: &Output, what: &str, out: &mut (dyn Write + Send)) -> Result<(), RuntimeError> {
    let failure = |message: String| RuntimeError::new(message, Span::default());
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
    if !stderr.trim().is_empty() || !output.status.success() {
        return Err(failure(format!("{} failed: {}", what, stderr.trim())));
    }
    Ok(())
}

/// `<start> <end> <message>`, as the runtimes print it.
fn parse_error(text: &str) -> RuntimeError {
    let mut parts = text.splitn(3, ' ');
    let start = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let end = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let message = parts.next().unwrap_or("").to_string();

    RuntimeError::new(message, Span::new(start, end))
}
