//! Verifies `//zig:zig` and `//zig:wasm_ld` run hermetically from any working directory.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const PINNED_ZIG_VERSION: &str = "0.17.1";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("usage: runner <zig_bin> <captured_version> <wasm_ld_cmd...>");
        return ExitCode::from(2);
    }
    let wasm_ld_abs = match fs::canonicalize(&args[2]) {
        Ok(path) => path,
        Err(err) => return fail_exit("resolve_wasm_ld_bin", &format!("resolve failed: {err}")),
    };
    let mut wasm_ld_args: Vec<String> = args[3..].to_vec();
    wasm_ld_args.push("--version".to_string());
    let mut failures = 0u8;
    failures += zig_version_reports_pinned_release(&args[0]);
    failures += wasm_ld_in_build_action_prints_lld_version(&args[1]);
    failures += wasm_ld_from_project_root_prints_lld_version(&args[2], &wasm_ld_args);
    failures += wasm_ld_from_isolated_cwd_prints_lld_version(&wasm_ld_abs, &wasm_ld_args);
    if failures > 0 {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn zig_version_reports_pinned_release(zig_bin: &str) -> u8 {
    let args = ["version".to_string()];
    let out = match run_tool(Path::new(zig_bin), &args, None) {
        Ok(val) => val,
        Err(msg) => return fail_check("zig_version_reports_pinned_release", &msg),
    };
    if out != PINNED_ZIG_VERSION {
        return fail_check(
            "zig_version_reports_pinned_release",
            &format!("got '{out}', want '{PINNED_ZIG_VERSION}'"),
        );
    }
    0
}

fn wasm_ld_in_build_action_prints_lld_version(version_path: &str) -> u8 {
    let output = match fs::read_to_string(version_path) {
        Ok(val) => val,
        Err(err) => {
            return fail_check(
                "wasm_ld_in_build_action_prints_lld_version",
                &err.to_string(),
            );
        }
    };
    if !output.contains("LLD ") {
        return fail_check(
            "wasm_ld_in_build_action_prints_lld_version",
            &format!("missing 'LLD ' in '{output}'"),
        );
    }
    0
}

fn wasm_ld_from_project_root_prints_lld_version(wasm_ld_bin: &str, args: &[String]) -> u8 {
    let out = match run_tool(Path::new(wasm_ld_bin), args, None) {
        Ok(val) => val,
        Err(msg) => return fail_check("wasm_ld_from_project_root_prints_lld_version", &msg),
    };
    if !out.contains("LLD ") {
        return fail_check(
            "wasm_ld_from_project_root_prints_lld_version",
            &format!("missing 'LLD ' in '{out}'"),
        );
    }
    0
}

fn wasm_ld_from_isolated_cwd_prints_lld_version(wasm_ld_abs: &Path, args: &[String]) -> u8 {
    let tmp = match create_temp_dir("zig-wasm-ld-cwd") {
        Ok(dir) => dir,
        Err(msg) => return fail_check("wasm_ld_from_isolated_cwd_prints_lld_version", &msg),
    };
    let result = run_tool(wasm_ld_abs, args, Some(&tmp));
    let _ = fs::remove_dir_all(&tmp);
    let out = match result {
        Ok(val) => val,
        Err(msg) => return fail_check("wasm_ld_from_isolated_cwd_prints_lld_version", &msg),
    };
    if !out.contains("LLD ") {
        return fail_check(
            "wasm_ld_from_isolated_cwd_prints_lld_version",
            &format!("missing 'LLD ' in '{out}'"),
        );
    }
    0
}

fn run_tool(bin: &Path, args: &[String], cwd: Option<&Path>) -> Result<String, String> {
    let mut cmd = Command::new(bin);
    cmd.args(args).env_clear().env("PATH", "/usr/bin:/bin");
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let output = cmd.output().map_err(|err| format!("spawn failed: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(if stderr.trim().is_empty() {
            format!("command exited with {}", output.status)
        } else {
            stderr.into_owned()
        });
    }
    String::from_utf8(output.stdout)
        .map(|text| text.trim().to_string())
        .map_err(|_| "invalid utf-8 stdout".to_string())
}

fn create_temp_dir(prefix: &str) -> Result<PathBuf, String> {
    let dir = env::temp_dir().join(format!("{prefix}-{}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|err| format!("create temp dir: {err}"))?;
    Ok(dir)
}

fn fail_check(name: &str, detail: &str) -> u8 {
    eprintln!("FAIL {name}: {detail}");
    1
}

fn fail_exit(name: &str, detail: &str) -> ExitCode {
    fail_check(name, detail);
    ExitCode::from(1)
}
