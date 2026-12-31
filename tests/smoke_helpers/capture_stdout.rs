//! Runs a binary with arguments and writes its stdout to an output file.

use std::env;
use std::fs;
use std::path::Path;
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: capture_stdout <bin> <out> [args...]");
        return ExitCode::from(2);
    }
    run_capture(&args[0], Path::new(&args[1]), &args[2..])
}

/// Runs `bin` with a minimal environment and writes its stdout atomically to `out_path`.
fn run_capture(bin: &str, out_path: &Path, cmd_args: &[String]) -> ExitCode {
    let output = match Command::new(bin)
        .args(cmd_args)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .output()
    {
        Ok(out) => out,
        Err(err) => {
            eprintln!("failed to run {bin}: {err}");
            return ExitCode::from(1);
        }
    };
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.trim().is_empty() {
            eprintln!("{bin} failed ({})", output.status);
        } else {
            eprintln!("{stderr}");
        }
        return ExitCode::from(1);
    }
    if let Err(err) = write_atomic(out_path, &output.stdout) {
        eprintln!("failed to write {}: {err}", out_path.display());
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temp = path.with_extension(format!("tmp-{}", std::process::id()));
    fs::write(&temp, bytes)?;
    fs::rename(&temp, path)
}
