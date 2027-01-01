use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::collections::HashSet;
use std::env;
use std::fs;
use std::io;
use std::io::ErrorKind;
use std::mem;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
#[cfg(unix)]
use std::os::unix::fs::symlink as unix_symlink;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::ExitCode;
use std::process::Stdio;
use std::process::id as process_id;
use std::thread::sleep;
use std::time::Duration;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

const OUT_DIR_PLACEHOLDER: &str = "${WELD_OUT_DIR}";
const EXEC_ROOT_PLACEHOLDER: &str = "${WELD_EXEC_ROOT}";
const MAX_DIRECT_ARG_BYTES: usize = 8 * 1024;
const LINK_SEARCH_KINDS: &[&str] = &["dependency=", "crate=", "native=", "framework=", "all="];
const COMPILE_SCALARS: &str = "RUSTC SYSROOT OUT_DIR OUT_FILE MANIFEST_DIR METADATA LINKER";
const COMPILE_LISTS: &str =
    "FLAG LINK_FLAG ENV BUILD_ENV_FILE BUILD_FLAGS_FILE BUILD_LINK_ARGS_FILE DEP_RLIB_FILE";
const BUILDSCRIPT_SCALARS: &str = "SCRIPT OUT_DIR MANIFEST_DIR CFG_FILE RUSTC SYSROOT CC CXX AR HOST TARGET LINKS OPT_LEVEL DEBUG PROFILE NUM_JOBS ALLOW_LINK_LIB ALLOW_LINK_SEARCH RUSTC_FLAGS_OUT RUSTC_ENV_OUT LINK_FLAGS_OUT LINK_ARGS_OUT METADATA_OUT";
const BUILDSCRIPT_LISTS: &str = "FEATURE ENV DEP_METADATA_FILE";

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("rust_driver error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some((subcommand, rest)) = args.split_first() else {
        return Err("expected subcommand: probe-cfg, compile, or buildscript".into());
    };
    match subcommand.as_str() {
        "probe-cfg" => run_probe_cfg(rest).map(|()| ExitCode::SUCCESS),
        "compile" => run_compile(rest),
        "buildscript" => run_buildscript(rest),
        other => Err(format!("unknown subcommand '{other}'")),
    }
}

fn run_probe_cfg(args: &[String]) -> Result<(), String> {
    let cli = parse_cli_flags(args, &["--rustc", "--sysroot", "--out", "--target"])?;
    let exec_root = current_exec_root()?;
    let rustc = resolve_executable(require_key(&cli, "--rustc")?, &exec_root)?;
    let sysroot = resolve_path(require_key(&cli, "--sysroot")?, &exec_root);
    let out_file = resolve_path(require_key(&cli, "--out")?, &exec_root);
    let sysroot_str = path_str(&sysroot)?;
    let version = run_capture(&rustc, &["--sysroot", sysroot_str, "-vV"])?;
    let host = version
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .ok_or_else(|| "rustc -vV output did not contain 'host:'".to_string())?;
    let mut cfg_args = vec!["--sysroot", sysroot_str, "--print", "cfg"];
    if let Some(target) = cli.get("--target") {
        cfg_args.extend(["--target", target.as_str()]);
    }
    let cfg_output = run_capture(&rustc, &cfg_args)?;
    let mut entries: Vec<String> = cfg_output.lines().filter_map(format_cfg_entry).collect();
    entries.sort();
    entries.dedup();
    let mut lines = vec![format!("HOST={host}")];
    lines.extend(entries);
    write_lines(&out_file, &lines)
}

fn run_compile(args: &[String]) -> Result<ExitCode, String> {
    let cli = parse_cli_flags(args, &["--spec", "--out"])?;
    let exec_root = current_exec_root()?;
    let mut spec = parse_spec(
        &resolve_path(require_key(&cli, "--spec")?, &exec_root),
        COMPILE_SCALARS,
        COMPILE_LISTS,
    )?;
    if let Some(out) = cli.get("--out") {
        spec.scalars.insert("OUT_FILE".into(), out.clone());
    }
    let rustc = resolve_executable(spec.req("RUSTC")?, &exec_root)?;
    let out_dir = spec.opt("OUT_DIR").map(|raw| resolve_path(raw, &exec_root));
    let rewriter = PathRewriter::from_roots(out_dir.as_deref(), &exec_root)?;
    #[cfg(windows)]
    let win_staging = prepare_windows_out_staging(&mut spec, &exec_root, &rewriter)?;
    let mut cmd = Command::new(&rustc);
    cmd.current_dir(&exec_root)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    configure_compile_env(&mut cmd, &spec, out_dir.as_deref(), &exec_root, &rewriter)?;
    let mut compile_args = Vec::new();
    configure_compile_args(
        &mut compile_args,
        &spec,
        out_dir.as_deref(),
        &exec_root,
        &rewriter,
    )?;
    let _response_file = apply_compile_args(&mut cmd, &compile_args)?;
    let status = retry_busy(|| cmd.status())
        .map_err(|err| format!("failed to spawn rustc '{}': {err}", rustc.display()))?;
    #[cfg(windows)]
    if status.success()
        && let Some(staging) = win_staging
    {
        staging.commit()?;
    }
    Ok(status_to_exit_code(status.code()))
}

#[cfg(windows)]
struct WindowsOutStaging {
    temp_dir: PathBuf,
    staged_file: PathBuf,
    final_file: PathBuf,
}

#[cfg(windows)]
impl WindowsOutStaging {
    fn commit(self) -> Result<(), String> {
        if let Some(parent) = self.final_file.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("failed to create '{}': {err}", parent.display()))?;
        }
        if fs::rename(&self.staged_file, &self.final_file).is_err() {
            fs::copy(&self.staged_file, &self.final_file).map_err(|err| {
                format!(
                    "failed to copy '{}' to '{}': {err}",
                    self.staged_file.display(),
                    self.final_file.display()
                )
            })?;
        }
        Ok(())
    }
}

#[cfg(windows)]
impl Drop for WindowsOutStaging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.temp_dir);
    }
}

#[cfg(windows)]
fn prepare_windows_out_staging(
    spec: &mut Spec,
    exec_root: &Path,
    rewriter: &PathRewriter,
) -> Result<Option<WindowsOutStaging>, String> {
    let Some(raw_out) = spec.opt("OUT_FILE").map(str::to_string) else {
        return Ok(None);
    };
    let final_file = resolve_path(&rewriter.expand(&raw_out)?, exec_root);
    let Some(file_name) = final_file.file_name() else {
        return Ok(None);
    };
    // Stage rustc -o in a short temp directory so MSVC link.exe CGU paths stay well under MAX_PATH.
    let temp_dir = env::temp_dir().join(format!("wrc-{}", process_id()));
    let _ = fs::remove_dir_all(&temp_dir);
    fs::create_dir_all(&temp_dir)
        .map_err(|err| format!("failed to create '{}': {err}", temp_dir.display()))?;
    let staged_file = temp_dir.join(file_name);
    spec.scalars
        .insert("OUT_FILE".into(), path_str(&staged_file)?.to_string());
    Ok(Some(WindowsOutStaging {
        temp_dir,
        staged_file,
        final_file,
    }))
}

fn apply_compile_args(
    cmd: &mut Command,
    args: &[String],
) -> Result<Option<TempResponseFile>, String> {
    let total_bytes: usize = args.iter().map(|arg| arg.len() + 1).sum();
    if total_bytes <= MAX_DIRECT_ARG_BYTES || args.iter().any(|arg| arg.contains(['\n', '\r'])) {
        cmd.args(args);
        return Ok(None);
    }
    let response_file = TempResponseFile::write(args)?;
    cmd.arg(format!("@{}", path_str(&response_file.0)?));
    Ok(Some(response_file))
}

fn configure_compile_env(
    cmd: &mut Command,
    spec: &Spec,
    out_dir: Option<&Path>,
    exec_root: &Path,
    rewriter: &PathRewriter,
) -> Result<(), String> {
    for row in spec.list("ENV") {
        let (key, value) = parse_key_value(&row[0], "ENV")?;
        if (key == "OUT_DIR" && out_dir.is_some())
            || (key == "CARGO_MANIFEST_DIR" && spec.opt("MANIFEST_DIR").is_some())
        {
            continue;
        }
        cmd.env(key, rewriter.expand(&value)?);
    }
    if let Some(abs_out) = out_dir {
        cmd.env("OUT_DIR", abs_out);
    }
    if let Some(manifest_dir) = spec.opt("MANIFEST_DIR") {
        cmd.env("CARGO_MANIFEST_DIR", resolve_path(manifest_dir, exec_root));
    }
    for row in spec.list("BUILD_ENV_FILE") {
        for (key, value) in read_env_file(&resolve_path(&row[0], exec_root), rewriter)? {
            cmd.env(key, value);
        }
    }
    Ok(())
}

fn configure_compile_args(
    args: &mut Vec<String>,
    spec: &Spec,
    out_dir: Option<&Path>,
    exec_root: &Path,
    rewriter: &PathRewriter,
) -> Result<(), String> {
    for prefix in &rewriter.exec_needles {
        args.push(format!("--remap-path-prefix={prefix}=."));
    }
    if let Some(sysroot) = spec.opt("SYSROOT") {
        args.push("--sysroot".into());
        args.push(path_str(&resolve_path(sysroot, exec_root))?.into());
    }
    if out_dir.is_some_and(|abs_out| !abs_out.starts_with(exec_root)) {
        for prefix in &rewriter.out_needles {
            args.push(format!("--remap-path-prefix={prefix}=weld-out-dir"));
        }
    }
    let mut seen_search = HashSet::new();
    for row in spec.list("BUILD_FLAGS_FILE") {
        let file_rewriter = match row.get(1) {
            Some(raw) => PathRewriter::from_roots(Some(&resolve_path(raw, exec_root)), exec_root)?,
            None => rewriter.clone(),
        };
        append_dedup_flags(
            args,
            read_flags_file(&resolve_path(&row[0], exec_root), &file_rewriter)?,
            &mut seen_search,
        );
    }
    for row in spec.list("DEP_RLIB_FILE") {
        for line in read_nonempty_lines(&resolve_path(&row[0], exec_root))? {
            if let Some(parent) = resolve_path(&line, exec_root).parent() {
                let entry = format!("dependency={}", path_str(parent)?);
                if seen_search.insert(entry.clone()) {
                    args.push("-L".into());
                    args.push(entry);
                }
            }
        }
    }
    let flags: Vec<&str> = spec.list("FLAG").iter().map(|r| r[0].as_str()).collect();
    for flag in &flags {
        if let Some(raw_argfile) = flag.strip_prefix('@') {
            let expanded = rewriter.expand(raw_argfile)?;
            append_dedup_flags(
                args,
                read_flags_file(&resolve_path(&expanded, exec_root), rewriter)?,
                &mut seen_search,
            );
            continue;
        }
        args.push(rewriter.expand(flag)?);
    }
    append_scoped_link_args(
        args,
        spec.list("BUILD_LINK_ARGS_FILE"),
        &flags,
        exec_root,
        rewriter,
    )?;
    if let Some(out_file) = spec.opt("OUT_FILE") {
        let expanded = rewriter.expand(out_file)?;
        if let Some(parent) = resolve_path(&expanded, exec_root).parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("failed to create '{}': {err}", parent.display()))?;
        }
        args.push("-o".into());
        args.push(expanded);
    }
    if let Some(metadata) = spec.opt("METADATA") {
        args.push("-C".into());
        args.push(format!("metadata={metadata}"));
    }
    if let Some(linker) = spec.opt("LINKER") {
        let resolved = resolve_executable(linker, exec_root)?;
        args.push("-C".into());
        args.push(format!("linker={}", path_str(&resolved)?));
    }
    for row in spec.list("LINK_FLAG") {
        args.push("-C".into());
        args.push(format!("link-arg={}", rewriter.expand(&row[0])?));
    }
    Ok(())
}

fn append_dedup_flags(
    args: &mut Vec<String>,
    flags: Vec<String>,
    seen_search: &mut HashSet<String>,
) {
    let mut iter = flags.into_iter();
    while let Some(flag) = iter.next() {
        if flag == "-L"
            && let Some(val) = iter.next()
        {
            if seen_search.insert(val.clone()) {
                args.push("-L".into());
                args.push(val);
            }
            continue;
        }
        args.push(flag);
    }
}

fn append_scoped_link_args(
    args: &mut Vec<String>,
    rows: &[Vec<String>],
    flags: &[&str],
    exec_root: &Path,
    rewriter: &PathRewriter,
) -> Result<(), String> {
    if rows.is_empty() {
        return Ok(());
    }
    let (crate_type, crate_name, is_test) = detect_crate_target(flags);
    for row in rows {
        let path = resolve_path(&row[0], exec_root);
        for line in read_nonempty_lines(&path)? {
            let (scope, raw_arg) = line
                .split_once('\t')
                .ok_or_else(|| format!("expected SCOPE\\tARG in '{}'", path.display()))?;
            if scope_matches(scope, crate_type, crate_name, is_test) {
                args.push("-C".into());
                args.push(format!("link-arg={}", rewriter.expand(raw_arg)?));
            }
        }
    }
    Ok(())
}

fn run_buildscript(args: &[String]) -> Result<ExitCode, String> {
    let overrides = [
        ("--out-dir", "OUT_DIR"),
        ("--rustc-flags-out", "RUSTC_FLAGS_OUT"),
        ("--rustc-env-out", "RUSTC_ENV_OUT"),
        ("--link-flags-out", "LINK_FLAGS_OUT"),
        ("--link-args-out", "LINK_ARGS_OUT"),
        ("--metadata-out", "METADATA_OUT"),
    ];
    let allowed = [
        "--spec",
        "--out-dir",
        "--rustc-flags-out",
        "--rustc-env-out",
        "--link-flags-out",
        "--link-args-out",
        "--metadata-out",
    ];
    let cli = parse_cli_flags(args, &allowed)?;
    let exec_root = current_exec_root()?;
    let mut spec = parse_spec(
        &resolve_path(require_key(&cli, "--spec")?, &exec_root),
        BUILDSCRIPT_SCALARS,
        BUILDSCRIPT_LISTS,
    )?;
    for (flag, key) in overrides {
        if let Some(val) = cli.get(flag) {
            spec.scalars.insert(key.into(), val.clone());
        }
    }
    let script = resolve_executable(spec.req("SCRIPT")?, &exec_root)?;
    let out_dir = resolve_path(spec.req("OUT_DIR")?, &exec_root);
    let manifest_dir = resolve_path(spec.req("MANIFEST_DIR")?, &exec_root);
    let allow_link_lib = parse_opt_bool(&spec, "ALLOW_LINK_LIB", true)?;
    let allow_link_search = parse_opt_bool(&spec, "ALLOW_LINK_SEARCH", true)?;
    fs::create_dir_all(&out_dir)
        .map_err(|err| format!("failed to create OUT_DIR '{}': {err}", out_dir.display()))?;
    let mut cmd = configure_buildscript_cmd(&script, &spec, &out_dir, &manifest_dir, &exec_root)?;
    let output = retry_busy(|| cmd.output()).map_err(|err| {
        format!(
            "failed to execute buildscript '{}': {err}",
            script.display()
        )
    })?;
    if !output.status.success() {
        return Ok(status_to_exit_code(output.status.code()));
    }
    let stdout = String::from_utf8(output.stdout)
        .map_err(|err| format!("buildscript stdout is not UTF-8: {err}"))?;
    let mut parsed = ParsedDirectives::default();
    for line in stdout.lines() {
        process_directive(line, allow_link_lib, allow_link_search, &mut parsed)?;
    }
    relocate_manifest_link_search(&mut parsed, &manifest_dir, &out_dir)?;
    let rewriter = PathRewriter::from_roots(Some(&out_dir), &exec_root)?;
    for (key, required, lines) in [
        ("RUSTC_FLAGS_OUT", true, &parsed.rustc_flags),
        ("RUSTC_ENV_OUT", true, &parsed.rustc_env),
        ("LINK_FLAGS_OUT", true, &parsed.link_flags),
        ("METADATA_OUT", true, &parsed.metadata),
        ("LINK_ARGS_OUT", false, &parsed.link_args),
    ] {
        let Some(out_path) = (if required {
            Some(spec.req(key)?)
        } else {
            spec.opt(key)
        }) else {
            continue;
        };
        let rewritten: Vec<String> = lines.iter().map(|line| rewriter.rewrite(line)).collect();
        write_lines(&resolve_path(out_path, &exec_root), &rewritten)?;
    }
    Ok(ExitCode::SUCCESS)
}

fn configure_buildscript_cmd(
    script: &Path,
    spec: &Spec,
    out_dir: &Path,
    manifest_dir: &Path,
    exec_root: &Path,
) -> Result<Command, String> {
    let (cfg_host, cfg_vars) = read_cfg_file(&resolve_path(spec.req("CFG_FILE")?, exec_root))?;
    let host = spec
        .opt("HOST")
        .or(cfg_host.as_deref())
        .ok_or_else(|| "missing HOST in spec and cfg file".to_string())?;
    let target = spec.opt("TARGET").unwrap_or(host);
    let mut cmd = Command::new(script);
    cmd.current_dir(manifest_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .env("OUT_DIR", out_dir)
        .env("CARGO_MANIFEST_DIR", manifest_dir)
        .env("CARGO_MANIFEST_PATH", manifest_dir.join("Cargo.toml"))
        .env("HOST", host)
        .env("TARGET", target)
        .env("ZERO_AR_DATE", "1");
    for (key, default_val) in [
        ("OPT_LEVEL", "0"),
        ("DEBUG", "false"),
        ("PROFILE", "debug"),
        ("NUM_JOBS", "1"),
    ] {
        cmd.env(key, spec.opt(key).unwrap_or(default_val));
    }
    if let Some(links) = spec.opt("LINKS") {
        cmd.env("CARGO_MANIFEST_LINKS", links);
    }
    for tool in ["RUSTC", "CC", "CXX", "AR"] {
        if let Some(path) = spec.opt(tool) {
            cmd.env(tool, resolve_executable(path, exec_root)?);
        }
    }
    for (k, v) in cfg_vars {
        cmd.env(format!("CARGO_CFG_{}", sanitize_cargo_ident(&k)), v);
    }
    for row in spec.list("FEATURE") {
        cmd.env(
            format!("CARGO_FEATURE_{}", sanitize_cargo_ident(&row[0])),
            "1",
        );
    }
    for row in spec.list("DEP_METADATA_FILE") {
        let meta_path = row
            .get(1)
            .ok_or_else(|| "DEP_METADATA_FILE requires LINKS\\tPATH[\\tOUT_DIR]".to_string())?;
        let resolved_dep_out = row.get(2).map(|raw| resolve_path(raw, exec_root));
        let dep_rewriter = PathRewriter::from_roots(resolved_dep_out.as_deref(), exec_root)?;
        let links_ident = sanitize_cargo_ident(&row[0]);
        for (k, v) in read_env_file(&resolve_path(meta_path, exec_root), &dep_rewriter)? {
            cmd.env(format!("DEP_{links_ident}_{}", sanitize_cargo_ident(&k)), v);
        }
    }
    let mut spec_env = BTreeMap::new();
    for row in spec.list("ENV") {
        let (key, value) = parse_key_value(&row[0], "ENV")?;
        if key != "OUT_DIR" && key != "CARGO_MANIFEST_DIR" {
            cmd.env(&key, &value);
            spec_env.insert(key, value);
        }
    }
    if let Some(sysroot) = spec.opt("SYSROOT") {
        let flag = format!(
            "--sysroot\x1f{}",
            path_str(&resolve_path(sysroot, exec_root))?
        );
        append_env_joined(
            &mut cmd,
            &spec_env,
            "CARGO_ENCODED_RUSTFLAGS",
            "\x1f",
            &flag,
        );
    }
    let prefix_maps = build_prefix_map_flags(exec_root, out_dir, target)?;
    if !prefix_maps.is_empty() {
        append_env_joined(&mut cmd, &spec_env, "CFLAGS", " ", &prefix_maps);
        append_env_joined(&mut cmd, &spec_env, "CXXFLAGS", " ", &prefix_maps);
    }
    Ok(cmd)
}

struct TempResponseFile(PathBuf);

impl TempResponseFile {
    fn write(args: &[String]) -> Result<Self, String> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|err| format!("system clock error: {err}"))?
            .as_nanos();
        let file =
            Self(env::temp_dir().join(format!("weld_rustc_args_{}_{nanos}.rsp", process_id())));
        write_lines(&file.0, args)?;
        Ok(file)
    }
}

impl Drop for TempResponseFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[derive(Default)]
struct Spec {
    scalars: BTreeMap<String, String>,
    lists: BTreeMap<String, Vec<Vec<String>>>,
}

impl Spec {
    fn opt(&self, key: &str) -> Option<&str> {
        self.scalars.get(key).map(String::as_str)
    }

    fn req(&self, key: &str) -> Result<&str, String> {
        self.opt(key)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("spec missing required {key}"))
    }

    fn list(&self, key: &str) -> &[Vec<String>] {
        self.lists.get(key).map_or(&[], Vec::as_slice)
    }
}

#[derive(Default)]
pub(crate) struct ParsedDirectives {
    pub(crate) rustc_flags: Vec<String>,
    rustc_env: Vec<String>,
    pub(crate) link_flags: Vec<String>,
    link_args: Vec<String>,
    metadata: Vec<String>,
}

#[derive(Clone)]
struct PathRewriter {
    out_dir: Option<String>,
    exec_root: String,
    out_needles: Vec<String>,
    exec_needles: Vec<String>,
}

impl PathRewriter {
    fn from_roots(out_dir: Option<&Path>, exec_root: &Path) -> Result<Self, String> {
        Ok(Self {
            out_needles: out_dir
                .map(collect_root_needles)
                .transpose()?
                .unwrap_or_default(),
            exec_needles: collect_root_needles(exec_root)?,
            out_dir: out_dir.map(path_str).transpose()?.map(trim_root),
            exec_root: trim_root(path_str(exec_root)?),
        })
    }

    fn rewrite(&self, text: &str) -> String {
        let mut current = text.to_string();
        for needle in &self.out_needles {
            current = replace_bounded(&current, needle, OUT_DIR_PLACEHOLDER);
        }
        for needle in &self.exec_needles {
            current = replace_bounded(&current, needle, EXEC_ROOT_PLACEHOLDER);
        }
        current
    }

    fn expand(&self, input: &str) -> Result<String, String> {
        let mut result = if input.contains(OUT_DIR_PLACEHOLDER) {
            let abs_out = self.out_dir.as_deref().ok_or_else(|| {
                format!("'{input}' references {OUT_DIR_PLACEHOLDER} without OUT_DIR")
            })?;
            input.replace(OUT_DIR_PLACEHOLDER, abs_out)
        } else {
            input.to_string()
        };
        if result.contains(EXEC_ROOT_PLACEHOLDER) {
            result = result.replace(EXEC_ROOT_PLACEHOLDER, &self.exec_root);
        }
        Ok(result)
    }
}

fn collect_root_needles(root: &Path) -> Result<Vec<String>, String> {
    let mut needles = Vec::new();
    for candidate in [Some(root.to_path_buf()), fs::canonicalize(root).ok()]
        .into_iter()
        .flatten()
    {
        if let Ok(raw) = path_str(&candidate) {
            push_unique_needle(&mut needles, raw);
            if let Some(stripped) = raw.strip_prefix(r"\\?\") {
                push_unique_needle(&mut needles, stripped);
            }
        }
    }
    needles.sort_by_key(|s| Reverse(s.len()));
    Ok(needles)
}

fn push_unique_needle(needles: &mut Vec<String>, raw: &str) {
    let norm = trim_root(raw);
    if norm.is_empty() || norm == "/" || norm == "\\" {
        return;
    }
    if !needles.contains(&norm) {
        needles.push(norm.clone());
    }
    #[cfg(windows)]
    if norm.contains('\\') {
        let forward = norm.replace('\\', "/");
        if !needles.contains(&forward) {
            needles.push(forward);
        }
    }
}

fn trim_root(raw: &str) -> String {
    let trimmed = raw.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() && raw.starts_with('/') {
        "/".into()
    } else if trimmed.is_empty() && raw.starts_with('\\') {
        "\\".into()
    } else {
        trimmed.into()
    }
}

fn parse_cli_flags(args: &[String], allowed: &[&str]) -> Result<BTreeMap<String, String>, String> {
    let mut parsed = BTreeMap::new();
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        if !allowed.contains(&flag.as_str()) {
            return Err(format!("unknown flag '{flag}'"));
        }
        let value = iter
            .next()
            .ok_or_else(|| format!("flag '{flag}' requires a value"))?;
        parsed.insert(flag.clone(), value.clone());
    }
    Ok(parsed)
}

fn require_key<'a>(map: &'a BTreeMap<String, String>, name: &str) -> Result<&'a str, String> {
    map.get(name)
        .map(String::as_str)
        .ok_or_else(|| format!("missing required flag '{name}'"))
}

fn parse_spec(path: &Path, scalars: &str, lists: &str) -> Result<Spec, String> {
    let contents = fs::read_to_string(path)
        .map_err(|err| format!("failed to read spec '{}': {err}", path.display()))?;
    let mut spec = Spec::default();
    for (idx, line) in contents.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<String> = line.split('\t').map(str::to_string).collect();
        if fields.len() < 2 {
            return Err(format!(
                "{}:{}: expected KEY\\tVALUE",
                path.display(),
                idx + 1
            ));
        }
        let key = fields[0].as_str();
        if scalars.split_whitespace().any(|k| k == key) {
            spec.scalars.insert(fields[0].clone(), fields[1].clone());
        } else if lists.split_whitespace().any(|k| k == key) {
            let values = if key == "ENV" {
                fields[1..]
                    .iter()
                    .map(|f| unescape_tsv(f))
                    .collect::<Result<Vec<_>, _>>()?
            } else {
                fields[1..].to_vec()
            };
            spec.lists
                .entry(fields[0].clone())
                .or_default()
                .push(values);
        } else {
            return Err(format!("unknown spec key '{key}'"));
        }
    }
    Ok(spec)
}

fn unescape_tsv(raw: &str) -> Result<String, String> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(other) => return Err(format!("unsupported escape '\\{other}' in spec")),
            None => return Err("trailing backslash in spec value".into()),
        }
    }
    Ok(out)
}

fn process_directive(
    line: &str,
    allow_link_lib: bool,
    allow_link_search: bool,
    out: &mut ParsedDirectives,
) -> Result<(), String> {
    let (is_modern, body) = if let Some(rest) = line.strip_prefix("cargo::") {
        (true, rest)
    } else if let Some(rest) = line.strip_prefix("cargo:") {
        (false, rest)
    } else {
        return Ok(());
    };
    let Some((key, value)) = body.split_once('=') else {
        return Ok(());
    };
    match key {
        "rustc-cfg" => out.rustc_flags.extend(["--cfg".into(), value.into()]),
        "rustc-check-cfg" => out.rustc_flags.extend(["--check-cfg".into(), value.into()]),
        "rustc-env" => {
            parse_key_value(value, "rustc-env")?;
            out.rustc_env.push(value.into());
        }
        "rustc-flags" => process_rustc_flags(value, allow_link_lib, allow_link_search, out)?,
        "rustc-link-lib" if allow_link_lib => out.rustc_flags.extend(["-l".into(), value.into()]),
        "rustc-link-search" if allow_link_search => push_link_search(value, out),
        "rustc-link-lib" | "rustc-link-search" | "rustc-link-arg-examples" => {}
        "rustc-link-arg" => out.link_args.push(format!("all\t{value}")),
        "rustc-link-arg-bins" => out.link_args.push(format!("bin\t{value}")),
        "rustc-link-arg-bin" => {
            let (bin, flag) = parse_key_value(value, "rustc-link-arg-bin")?;
            out.link_args.push(format!("bin:{bin}\t{flag}"));
        }
        "rustc-link-arg-tests" => out.link_args.push(format!("test\t{value}")),
        "rustc-link-arg-cdylib" | "rustc-cdylib-link-arg" => {
            out.link_args.push(format!("cdylib\t{value}"));
        }
        "error" if is_modern => return Err(format!("build script error: {value}")),
        "metadata" => {
            parse_key_value(value, "metadata")?;
            out.metadata.push(value.into());
        }
        "warning" | "rerun-if-changed" | "rerun-if-env-changed" => {}
        other if !is_modern => out.metadata.push(format!("{other}={value}")),
        _ => {}
    }
    Ok(())
}

fn process_rustc_flags(
    value: &str,
    allow_link_lib: bool,
    allow_link_search: bool,
    out: &mut ParsedDirectives,
) -> Result<(), String> {
    process_rustc_flags_with_escapes(
        value,
        allow_link_lib,
        allow_link_search,
        !cfg!(windows),
        out,
    )
}

pub(crate) fn process_rustc_flags_with_escapes(
    value: &str,
    allow_link_lib: bool,
    allow_link_search: bool,
    posix_escapes: bool,
    out: &mut ParsedDirectives,
) -> Result<(), String> {
    let mut iter = split_shell_words(value, posix_escapes)?.into_iter();
    while let Some(token) = iter.next() {
        if let Some(lib) = take_short_flag(&token, "-l", &mut iter)? {
            if allow_link_lib {
                out.rustc_flags.extend(["-l".into(), lib]);
            }
        } else if let Some(dir) = take_short_flag(&token, "-L", &mut iter)? {
            if allow_link_search {
                push_link_search(&dir, out);
            }
        } else {
            out.rustc_flags.push(token);
        }
    }
    Ok(())
}

fn push_link_search(raw: &str, out: &mut ParsedDirectives) {
    let normalized = if LINK_SEARCH_KINDS
        .iter()
        .any(|prefix| raw.starts_with(prefix))
    {
        raw.to_string()
    } else {
        format!("native={raw}")
    };
    out.rustc_flags.extend(["-L".into(), normalized.clone()]);
    out.link_flags.extend(["-L".into(), normalized]);
}

fn split_link_search_kind(value: &str) -> (&str, &str) {
    for kind in LINK_SEARCH_KINDS {
        if let Some(dir) = value.strip_prefix(kind) {
            return (kind, dir);
        }
    }
    ("", value)
}

fn relocate_manifest_link_search(
    parsed: &mut ParsedDirectives,
    manifest_dir: &Path,
    out_dir: &Path,
) -> Result<(), String> {
    let manifest_canon = fs::canonicalize(manifest_dir)
        .map_err(|err| format!("failed to canonicalize '{}': {err}", manifest_dir.display()))?;
    let out_canon = fs::canonicalize(out_dir)
        .map_err(|err| format!("failed to canonicalize '{}': {err}", out_dir.display()))?;
    let mut relocated = BTreeMap::new();
    relocate_flag_list(
        &mut parsed.rustc_flags,
        manifest_dir,
        &manifest_canon,
        out_dir,
        &out_canon,
        &mut relocated,
    )?;
    relocate_flag_list(
        &mut parsed.link_flags,
        manifest_dir,
        &manifest_canon,
        out_dir,
        &out_canon,
        &mut relocated,
    )
}

fn relocate_flag_list(
    flags: &mut [String],
    manifest_dir: &Path,
    manifest_canon: &Path,
    out_dir: &Path,
    out_canon: &Path,
    relocated: &mut BTreeMap<PathBuf, PathBuf>,
) -> Result<(), String> {
    let mut index = 0;
    while index + 1 < flags.len() {
        if flags[index] == "-L" {
            let (kind, raw_dir) = split_link_search_kind(&flags[index + 1]);
            if let Some(dest) = maybe_relocate_search_dir(
                raw_dir,
                manifest_dir,
                manifest_canon,
                out_dir,
                out_canon,
                relocated,
            )? {
                flags[index + 1] = format!("{kind}{}", path_str(&dest)?);
            }
            index += 2;
            continue;
        }
        index += 1;
    }
    Ok(())
}

pub(crate) fn maybe_relocate_search_dir(
    raw_dir: &str,
    manifest_dir: &Path,
    manifest_canon: &Path,
    out_dir: &Path,
    out_canon: &Path,
    relocated: &mut BTreeMap<PathBuf, PathBuf>,
) -> Result<Option<PathBuf>, String> {
    let candidate = resolve_path(raw_dir, manifest_dir);
    if !candidate.is_dir() {
        return Ok(None);
    }
    let candidate_canon = fs::canonicalize(&candidate)
        .map_err(|err| format!("failed to canonicalize '{}': {err}", candidate.display()))?;
    let in_manifest = candidate_canon.starts_with(manifest_canon)
        || normalize_lexical(&candidate).starts_with(normalize_lexical(manifest_dir));
    if !in_manifest || candidate_canon.starts_with(out_canon) {
        return Ok(None);
    }
    if let Some(existing) = relocated.get(&candidate_canon) {
        return Ok(Some(existing.clone()));
    }
    let dest = out_dir
        .join("_weld_link_search")
        .join(relocated.len().to_string());
    copy_search_dir_entries(&candidate, &dest, out_canon)?;
    relocated.insert(candidate_canon, dest.clone());
    Ok(Some(dest))
}

pub(crate) fn copy_search_dir_entries(
    src: &Path,
    dest: &Path,
    out_canon: &Path,
) -> Result<(), String> {
    fs::create_dir_all(dest)
        .map_err(|err| format!("failed to create '{}': {err}", dest.display()))?;
    let entries =
        fs::read_dir(src).map_err(|err| format!("failed to read '{}': {err}", src.display()))?;
    for entry in entries {
        let entry =
            entry.map_err(|err| format!("failed to read entry in '{}': {err}", src.display()))?;
        let entry_path = entry.path();
        let meta = fs::metadata(&entry_path)
            .map_err(|err| format!("failed to stat '{}': {err}", entry_path.display()))?;
        let dest_entry = dest.join(entry.file_name());
        if meta.is_file() {
            copy_file(&entry_path, &dest_entry)?;
        } else if meta.is_dir() && is_framework_bundle(&entry_path) {
            copy_dir_recursive(&entry_path, &dest_entry, out_canon)?;
        }
    }
    Ok(())
}

fn copy_dir_recursive(src: &Path, dest: &Path, out_canon: &Path) -> Result<(), String> {
    let src_canon = fs::canonicalize(src)
        .map_err(|err| format!("failed to canonicalize '{}': {err}", src.display()))?;
    if src_canon.starts_with(out_canon) {
        return Ok(());
    }
    fs::create_dir_all(dest)
        .map_err(|err| format!("failed to create '{}': {err}", dest.display()))?;
    let entries =
        fs::read_dir(src).map_err(|err| format!("failed to read '{}': {err}", src.display()))?;
    for entry in entries {
        let entry =
            entry.map_err(|err| format!("failed to read entry in '{}': {err}", src.display()))?;
        let entry_path = entry.path();
        let dest_entry = dest.join(entry.file_name());
        let link_meta = fs::symlink_metadata(&entry_path)
            .map_err(|err| format!("failed to stat '{}': {err}", entry_path.display()))?;
        if link_meta.file_type().is_symlink() {
            copy_symlink_entry(&entry_path, &dest_entry, out_canon)?;
        } else if link_meta.is_dir() {
            copy_dir_recursive(&entry_path, &dest_entry, out_canon)?;
        } else if link_meta.is_file() {
            copy_file(&entry_path, &dest_entry)?;
        }
    }
    Ok(())
}

fn copy_symlink_entry(src: &Path, dest: &Path, out_canon: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        let target = fs::read_link(src)
            .map_err(|err| format!("failed to read link '{}': {err}", src.display()))?;
        if target.is_relative() {
            return unix_symlink(&target, dest).map_err(|err| {
                format!(
                    "failed to create symlink '{}' -> '{}': {err}",
                    dest.display(),
                    target.display()
                )
            });
        }
    }
    let meta =
        fs::metadata(src).map_err(|err| format!("failed to stat '{}': {err}", src.display()))?;
    if meta.is_file() {
        return copy_file(src, dest);
    }
    if meta.is_dir() {
        return copy_dir_recursive(src, dest, out_canon);
    }
    Ok(())
}

fn copy_file(src: &Path, dest: &Path) -> Result<(), String> {
    fs::copy(src, dest).map(|_| ()).map_err(|err| {
        format!(
            "failed to copy '{}' to '{}': {err}",
            src.display(),
            dest.display()
        )
    })
}

fn is_framework_bundle(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("framework"))
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => match normalized.components().next_back() {
                Some(Component::Normal(_)) => {
                    normalized.pop();
                }
                Some(Component::RootDir) => {}
                _ => normalized.push(component),
            },
            other => normalized.push(other),
        }
    }
    normalized
}

fn take_short_flag(
    token: &str,
    flag: &str,
    iter: &mut impl Iterator<Item = String>,
) -> Result<Option<String>, String> {
    if token == flag {
        return iter
            .next()
            .map(Some)
            .ok_or_else(|| format!("dangling '{flag}' in rustc-flags"));
    }
    Ok(token
        .strip_prefix(flag)
        .filter(|v| !v.is_empty())
        .map(str::to_string))
}

fn split_shell_words(input: &str, posix_escapes: bool) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut chars = input.chars();
    let mut in_word = false;
    while let Some(ch) = chars.next() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some('"') if posix_escapes && ch == '\\' => {
                let next = chars.next().ok_or("unterminated escape")?;
                if !matches!(next, '"' | '\\' | '$' | '`' | '\n') {
                    current.push('\\');
                }
                current.push(next);
            }
            Some(_) => current.push(ch),
            None if ch == '\'' || ch == '"' => {
                quote = Some(ch);
                in_word = true;
            }
            None if posix_escapes && ch == '\\' => {
                current.push(chars.next().ok_or("unterminated escape")?);
                in_word = true;
            }
            None if ch.is_whitespace() => {
                if mem::take(&mut in_word) {
                    words.push(mem::take(&mut current));
                }
            }
            None => {
                current.push(ch);
                in_word = true;
            }
        }
    }
    if quote.is_some() {
        return Err(format!("unterminated quote in rustc-flags '{input}'"));
    }
    if in_word {
        words.push(current);
    }
    Ok(words)
}

fn format_cfg_entry(line: &str) -> Option<String> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let Some((key, raw_value)) = trimmed.split_once('=') else {
        return Some(trimmed.into());
    };
    let value = raw_value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(raw_value);
    Some(format!("{key}={value}"))
}

fn read_cfg_file(path: &Path) -> Result<(Option<String>, BTreeMap<String, String>), String> {
    let mut host = None;
    let mut grouped: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in read_nonempty_lines(path)? {
        if let Some(value) = line.strip_prefix("HOST=") {
            host = Some(value.into());
            continue;
        }
        match line.split_once('=') {
            Some((key, value)) => grouped.entry(key.into()).or_default().push(value.into()),
            None => {
                grouped.entry(line).or_default();
            }
        }
    }
    Ok((
        host,
        grouped
            .into_iter()
            .map(|(k, vals)| (k, vals.join(",")))
            .collect(),
    ))
}

fn append_env_joined(
    cmd: &mut Command,
    spec_env: &BTreeMap<String, String>,
    var_name: &str,
    sep: &str,
    extra: &str,
) {
    let existing = spec_env
        .get(var_name)
        .cloned()
        .or_else(|| env::var(var_name).ok())
        .unwrap_or_default();
    cmd.env(
        var_name,
        if existing.is_empty() {
            extra.to_string()
        } else {
            format!("{existing}{sep}{extra}")
        },
    );
}

fn build_prefix_map_flags(
    exec_root: &Path,
    out_dir: &Path,
    target: &str,
) -> Result<String, String> {
    if target.contains("msvc") {
        return Ok(String::new());
    }
    let mut parts = Vec::new();
    let exec_str = path_str(exec_root)?;
    if !exec_str.chars().any(char::is_whitespace) {
        parts.push(format!(
            "-ffile-prefix-map={exec_str}=. -fdebug-prefix-map={exec_str}=."
        ));
    }
    let out_str = path_str(out_dir)?;
    if !out_dir.starts_with(exec_root) && !out_str.chars().any(char::is_whitespace) {
        parts.push(format!(
            "-ffile-prefix-map={out_str}=weld-out-dir -fdebug-prefix-map={out_str}=weld-out-dir"
        ));
    }
    Ok(parts.join(" "))
}

fn read_nonempty_lines(path: &Path) -> Result<Vec<String>, String> {
    let contents = fs::read_to_string(path)
        .map_err(|err| format!("failed to read '{}': {err}", path.display()))?;
    Ok(contents
        .lines()
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect())
}

fn read_env_file(path: &Path, rewriter: &PathRewriter) -> Result<Vec<(String, String)>, String> {
    read_nonempty_lines(path)?
        .iter()
        .map(|line| {
            let (key, value) = parse_key_value(line, "env file")?;
            Ok((key, rewriter.expand(&value)?))
        })
        .collect()
}

fn read_flags_file(path: &Path, rewriter: &PathRewriter) -> Result<Vec<String>, String> {
    read_nonempty_lines(path)?
        .iter()
        .map(|line| rewriter.expand(line))
        .collect()
}

pub(crate) fn replace_bounded(text: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return text.into();
    }
    let is_boundary = |ch: char| {
        matches!(
            ch,
            '/' | '\\' | ';' | ':' | ',' | '=' | '"' | '\'' | '(' | ')' | ' ' | '\t'
        )
    };
    let mut result = String::with_capacity(text.len());
    let mut offset = 0;
    while let Some(rel_pos) = text[offset..].find(needle) {
        let start = offset + rel_pos;
        let end = start + needle.len();
        let before_ok = text[..start].chars().next_back().is_none_or(is_boundary);
        let after_ok = text[end..].chars().next().is_none_or(is_boundary);
        result.push_str(&text[offset..start]);
        result.push_str(if before_ok && after_ok {
            replacement
        } else {
            &text[start..end]
        });
        offset = end;
    }
    result.push_str(&text[offset..]);
    result
}

fn detect_crate_target<'a>(flags: &[&'a str]) -> (Option<&'a str>, Option<&'a str>, bool) {
    let (mut crate_type, mut crate_name, mut is_test) = (None, None, false);
    let mut iter = flags.iter().copied();
    while let Some(flag) = iter.next() {
        match flag {
            "--test" => is_test = true,
            "--crate-type" => crate_type = iter.next(),
            "--crate-name" => crate_name = iter.next(),
            other => {
                if let Some(val) = other.strip_prefix("--crate-type=") {
                    crate_type = Some(val);
                } else if let Some(val) = other.strip_prefix("--crate-name=") {
                    crate_name = Some(val);
                }
            }
        }
    }
    (crate_type, crate_name, is_test)
}

fn scope_matches(
    scope: &str,
    crate_type: Option<&str>,
    crate_name: Option<&str>,
    is_test: bool,
) -> bool {
    match scope {
        "all" => is_test || matches!(crate_type, Some("bin" | "cdylib" | "dylib" | "proc-macro")),
        "bin" => !is_test && crate_type == Some("bin"),
        "test" => is_test,
        "cdylib" => crate_type == Some("cdylib"),
        other => other.strip_prefix("bin:").is_some_and(|target_bin| {
            !is_test
                && crate_type == Some("bin")
                && crate_name
                    .is_some_and(|name| target_bin.replace('-', "_") == name.replace('-', "_"))
        }),
    }
}

fn run_capture(program: &Path, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    let output = retry_busy(|| cmd.output())
        .map_err(|err| format!("failed to run '{}': {err}", program.display()))?;
    if !output.status.success() {
        return Err(format!(
            "'{}' failed ({}): {}",
            program.display(),
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    String::from_utf8(output.stdout)
        .map_err(|err| format!("output of '{}' is not UTF-8: {err}", program.display()))
}

fn write_lines(path: &Path, lines: &[String]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("failed to create '{}': {err}", parent.display()))?;
    }
    let content = if lines.is_empty() {
        String::new()
    } else {
        format!("{}\n", lines.join("\n"))
    };
    fs::write(path, content).map_err(|err| format!("failed to write '{}': {err}", path.display()))
}

fn resolve_path(raw: &str, exec_root: &Path) -> PathBuf {
    let path = Path::new(raw);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        exec_root.join(path)
    }
}

fn resolve_executable(raw: &str, exec_root: &Path) -> Result<PathBuf, String> {
    let path = Path::new(raw);
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    if raw.contains('/') || raw.contains('\\') {
        return Ok(exec_root.join(path));
    }
    let path_var =
        env::var_os("PATH").ok_or_else(|| format!("cannot resolve '{raw}' without PATH"))?;
    let candidates = executable_candidates(raw);
    for dir in env::split_paths(&path_var) {
        for name in &candidates {
            let candidate = dir.join(name);
            if is_executable_file(&candidate) {
                return Ok(candidate);
            }
        }
    }
    Err(format!("executable '{raw}' not found in PATH"))
}

fn executable_candidates(raw: &str) -> Vec<String> {
    #[cfg(windows)]
    if Path::new(raw).extension().is_none() {
        return [".exe", ".cmd", ".bat", ""]
            .into_iter()
            .map(|ext| format!("{raw}{ext}"))
            .collect();
    }
    vec![raw.to_string()]
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if !meta.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn parse_opt_bool(spec: &Spec, key: &str, default_val: bool) -> Result<bool, String> {
    match spec.opt(key) {
        None => Ok(default_val),
        Some("true" | "1") => Ok(true),
        Some("false" | "0") => Ok(false),
        Some(other) => Err(format!("expected boolean in {key}, got '{other}'")),
    }
}

fn parse_key_value(raw: &str, context: &str) -> Result<(String, String), String> {
    raw.split_once('=')
        .map(|(k, v)| (k.into(), v.into()))
        .ok_or_else(|| format!("expected KEY=VALUE in {context}, got '{raw}'"))
}

fn sanitize_cargo_ident(raw: &str) -> String {
    raw.chars()
        .map(|ch| {
            if ch == '-' {
                '_'
            } else {
                ch.to_ascii_uppercase()
            }
        })
        .collect()
}

fn current_exec_root() -> Result<PathBuf, String> {
    env::current_dir().map_err(|err| format!("failed to determine current directory: {err}"))
}

fn path_str(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| format!("non-UTF-8 path '{}'", path.display()))
}

fn is_executable_busy(error: &io::Error) -> bool {
    error.kind() == ErrorKind::ExecutableFileBusy
        || (cfg!(unix) && error.raw_os_error() == Some(26))
}

fn retry_busy<T>(mut action: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut delay_ms = 1;
    let mut attempt = 0;
    loop {
        match action() {
            Err(err) if is_executable_busy(&err) && attempt < 10 => {
                sleep(Duration::from_millis(delay_ms));
                delay_ms = (delay_ms * 2).min(50);
                attempt += 1;
            }
            result => return result,
        }
    }
}

fn status_to_exit_code(code: Option<i32>) -> ExitCode {
    match code {
        Some(value) if (0..=255).contains(&value) => ExitCode::from(value as u8),
        _ => ExitCode::FAILURE,
    }
}
