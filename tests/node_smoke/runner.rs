//! Verifies `//node:node` runs hermetically with minimal PATH and no HOME across CLI, ESM, and WASI.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const PINNED_VERSION: &str = "v24.24.0";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("usage: runner <node_bin> <captured_version>");
        return ExitCode::from(2);
    }
    let node_abs = match fs::canonicalize(&args[0]) {
        Ok(path) => path,
        Err(err) => return fail_exit("resolve_node_bin", &format!("resolve failed: {err}")),
    };
    let mut failures = 0u8;
    failures += default_info_build_action_reports_pinned_version(&args[1]);
    failures += run_info_from_isolated_cwd_reports_pinned_version(&node_abs);
    failures += esm_eval_from_isolated_cwd_prints_expected_value(&node_abs);
    failures += wasi_builtin_from_isolated_cwd_prints_object(&node_abs);
    if failures > 0 {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn default_info_build_action_reports_pinned_version(version_path: &str) -> u8 {
    let version = match fs::read_to_string(version_path) {
        Ok(val) => val,
        Err(err) => {
            return fail_check(
                "default_info_build_action_reports_pinned_version",
                &err.to_string(),
            );
        }
    };
    if version.trim() != PINNED_VERSION {
        return fail_check(
            "default_info_build_action_reports_pinned_version",
            &format!("got '{}', want '{PINNED_VERSION}'", version.trim()),
        );
    }
    0
}

fn run_info_from_isolated_cwd_reports_pinned_version(node_abs: &Path) -> u8 {
    let out = match run_isolated_node(node_abs, &["--version"]) {
        Ok(val) => val,
        Err(msg) => return fail_check("run_info_from_isolated_cwd_reports_pinned_version", &msg),
    };
    if out != PINNED_VERSION {
        return fail_check(
            "run_info_from_isolated_cwd_reports_pinned_version",
            &format!("got '{out}', want '{PINNED_VERSION}'"),
        );
    }
    0
}

fn esm_eval_from_isolated_cwd_prints_expected_value(node_abs: &Path) -> u8 {
    let args = [
        "--input-type=module",
        "--eval",
        "console.log(process.versions.node)",
    ];
    let out = match run_isolated_node(node_abs, &args) {
        Ok(val) => val,
        Err(msg) => return fail_check("esm_eval_from_isolated_cwd_prints_expected_value", &msg),
    };
    if out != "24.24.0" {
        return fail_check(
            "esm_eval_from_isolated_cwd_prints_expected_value",
            &format!("got '{out}', want '24.24.0'"),
        );
    }
    0
}

fn wasi_builtin_from_isolated_cwd_prints_object(node_abs: &Path) -> u8 {
    let script = r#"import { WASI } from "node:wasi"; const w = new WASI({ version: "preview1" }); console.log(typeof w.wasiImport);"#;
    let args = ["--no-warnings", "--input-type=module", "--eval", script];
    let out = match run_isolated_node(node_abs, &args) {
        Ok(val) => val,
        Err(msg) => return fail_check("wasi_builtin_from_isolated_cwd_prints_object", &msg),
    };
    if out != "object" {
        return fail_check(
            "wasi_builtin_from_isolated_cwd_prints_object",
            &format!("got '{out}', want 'object'"),
        );
    }
    0
}

fn run_isolated_node(node_abs: &Path, args: &[&str]) -> Result<String, String> {
    let tmp = create_temp_dir("node-smoke")?;
    let result = Command::new(node_abs)
        .args(args)
        .current_dir(&tmp)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .output();
    let _ = fs::remove_dir_all(&tmp);
    let output = result.map_err(|err| format!("spawn node: {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(if stderr.trim().is_empty() {
            format!("node exited with {}", output.status)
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
