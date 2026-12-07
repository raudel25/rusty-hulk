//! Native code: the CIL compiled to ARM64 or x86-64 assembly, linked with a
//! runtime written in C (`runtime.c`) into an executable.

mod arm64;
mod tables;
mod x86_64;

use crate::hulk_ast::Span;
use crate::hulk_backend::process::{forward_output, run_with_time_limit};
use crate::hulk_backend::{Backend, RuntimeError};
use crate::hulk_cil;
use crate::hulk_semantic_check::CheckedProgram;
use tables::Options;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The runtime, written in C.
const RUNTIME: &str = include_str!("runtime.c");

/// The default size of the heap: 64 MB.
pub const HEAP_SIZE: usize = 64 << 20;

/// What the native backends compile for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// Apple Silicon (Mach-O).
    Arm64MacOs,
    /// Intel macOS, or Apple Silicon through Rosetta (Mach-O).
    X86_64MacOs,
    /// Linux on x86-64 (ELF).
    X86_64Linux,
}

impl Target {
    /// The target the machine runs natively, if it has one.
    pub fn host() -> Option<Target> {
        match (std::env::consts::ARCH, std::env::consts::OS) {
            ("aarch64", "macos") => Some(Target::Arm64MacOs),
            ("x86_64", "macos") => Some(Target::X86_64MacOs),
            ("x86_64", "linux") => Some(Target::X86_64Linux),
            _ => None,
        }
    }

    /// The x86-64 target of the operating system of the machine.
    pub fn x86_64() -> Option<Target> {
        match std::env::consts::OS {
            "macos" => Some(Target::X86_64MacOs),
            "linux" => Some(Target::X86_64Linux),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Target::Arm64MacOs => "arm64-macos",
            Target::X86_64MacOs => "x86_64-macos",
            Target::X86_64Linux => "x86_64-linux",
        }
    }

    /// The flags of `cc` to compile for the target.
    fn cc_flags(self) -> Vec<&'static str> {
        match self {
            Target::Arm64MacOs => vec!["-arch", "arm64"],
            Target::X86_64MacOs => vec!["-arch", "x86_64"],
            Target::X86_64Linux => vec![],
        }
    }

    /// Whether this machine can build and run programs for the target.
    pub fn available(self) -> bool {
        let runs = match (self, std::env::consts::ARCH, std::env::consts::OS) {
            (Target::Arm64MacOs, "aarch64", "macos") => true,
            (Target::X86_64MacOs, "x86_64", "macos") => true,
            // Apple Silicon runs x86-64 through Rosetta, if it is installed.
            (Target::X86_64MacOs, "aarch64", "macos") => Command::new("arch")
                .args(["-x86_64", "/usr/bin/true"])
                .output()
                .is_ok_and(|o| o.status.success()),
            (Target::X86_64Linux, "x86_64", "linux") => true,
            _ => false,
        };
        runs && Command::new("cc").arg("--version").output().is_ok()
    }
}

/// Compiles programs to native code and runs them.
pub struct NativeBackend {
    pub target: Target,
    /// Bytes of the arena of the heap.
    pub heap_size: usize,
    /// Collect garbage at every safepoint after an allocation, to test that
    /// the collector sees every root.
    pub gc_stress: bool,
}

impl NativeBackend {
    pub fn new(target: Target) -> Self {
        NativeBackend {
            target,
            heap_size: HEAP_SIZE,
            gc_stress: false,
        }
    }

    /// The assembly of a program. With its source, its runtime errors are
    /// reported by line and column; without it, they are marked for the
    /// backend.
    pub fn generate(&self, program: &CheckedProgram, source: Option<&str>) -> String {
        let cil = hulk_cil::compile(program);
        let options = Options {
            heap_size: self.heap_size,
            gc_stress: self.gc_stress,
            source,
        };
        match self.target {
            Target::Arm64MacOs => arm64::generate(&cil, &options),
            Target::X86_64MacOs => x86_64::generate(&cil, &options, true),
            Target::X86_64Linux => x86_64::generate(&cil, &options, false),
        }
    }

    /// Compiles a program into an executable at `path`. With its source, the
    /// executable reports its runtime errors by line and column.
    pub fn build(&self, program: &CheckedProgram, source: Option<&str>, path: &Path) -> Result<(), String> {
        self.link(&self.generate(program, source), path)
    }

    /// Assembles `assembly` and links it with the runtime into an executable
    /// at `path`.
    fn link(&self, assembly: &str, path: &Path) -> Result<(), String> {
        static BUILDS: AtomicUsize = AtomicUsize::new(0);
        let source = assembly;
        let assembly = std::env::temp_dir().join(format!(
            "rusty-hulk-native-{}-{}.s",
            std::process::id(),
            BUILDS.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&assembly, source).map_err(|e| format!("Cannot write the assembly: {}", e))?;

        let runtime = self.runtime()?;
        let output = Command::new("cc")
            .args(self.target.cc_flags())
            .arg(&assembly)
            .arg(&runtime)
            .arg("-lm")
            .arg("-o")
            .arg(path)
            .output();
        let _ = std::fs::remove_file(&assembly);

        let output = output.map_err(|e| format!("Cannot run cc: {}", e))?;
        if !output.status.success() {
            return Err(format!("cc failed: {}", String::from_utf8_lossy(&output.stderr)));
        }
        Ok(())
    }

    /// The runtime compiled for the target, once: it is kept in the temporary
    /// directory, named by the hash of its source and the target.
    fn runtime(&self) -> Result<PathBuf, String> {
        let mut hasher = DefaultHasher::new();
        RUNTIME.hash(&mut hasher);
        self.target.name().hash(&mut hasher);
        let dir = std::env::temp_dir();
        let object = dir.join(format!("rusty-hulk-runtime-{:x}.o", hasher.finish()));
        if object.exists() {
            return Ok(object);
        }

        // Compiled to a unique name and renamed, so concurrent builds never
        // see half a file.
        static COMPILES: AtomicUsize = AtomicUsize::new(0);
        let unique = format!("{}-{}", std::process::id(), COMPILES.fetch_add(1, Ordering::Relaxed));
        let source = dir.join(format!("rusty-hulk-runtime-{}.c", unique));
        let partial = dir.join(format!("rusty-hulk-runtime-{}.o", unique));
        std::fs::write(&source, RUNTIME).map_err(|e| format!("Cannot write the runtime: {}", e))?;
        // -ffp-contract=off: no fused multiply-add, so the numbers are the
        // same bits as in the other backends.
        let output = Command::new("cc")
            .args(self.target.cc_flags())
            .args(["-O2", "-ffp-contract=off", "-c"])
            .arg(&source)
            .arg("-o")
            .arg(&partial)
            .output()
            .map_err(|e| format!("Cannot run cc: {}", e))?;
        let _ = std::fs::remove_file(&source);
        if !output.status.success() {
            return Err(format!(
                "cc failed on the runtime: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        std::fs::rename(&partial, &object).map_err(|e| format!("Cannot save the runtime: {}", e))?;
        Ok(object)
    }
}

impl Backend for NativeBackend {
    fn execute(&self, program: &CheckedProgram, out: &mut (dyn Write + Send)) -> Result<(), RuntimeError> {
        static RUNS: AtomicUsize = AtomicUsize::new(0);
        let failure = |message: String| RuntimeError::new(message, Span::default());

        // The executable is kept in the temporary directory, named by the
        // hash of its assembly and runtime: macOS checks every new executable
        // the first time it runs, which takes about half a second, so running
        // the same program again reuses it.
        let assembly = self.generate(program, None);
        let mut hasher = DefaultHasher::new();
        assembly.hash(&mut hasher);
        RUNTIME.hash(&mut hasher);
        self.target.name().hash(&mut hasher);
        let dir = std::env::temp_dir();
        let executable = dir.join(format!("rusty-hulk-program-{:x}", hasher.finish()));
        if !executable.exists() {
            // Linked to a unique name and renamed, like the runtime.
            let partial = dir.join(format!(
                "rusty-hulk-native-{}-{}",
                std::process::id(),
                RUNS.fetch_add(1, Ordering::Relaxed)
            ));
            self.link(&assembly, &partial).map_err(failure)?;
            std::fs::rename(&partial, &executable)
                .map_err(|e| failure(format!("Cannot save the executable: {}", e)))?;
        }

        let output = run_with_time_limit(Command::new(&executable), "the program").map_err(failure)?;
        forward_output(&output, "the program", out)
    }
}
