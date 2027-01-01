#[allow(dead_code)]
mod rust_driver;

#[cfg(unix)]
use std::collections::BTreeMap;
use std::env;
use std::env::consts::EXE_SUFFIX;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink as unix_symlink;
use std::path::MAIN_SEPARATOR;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::process::Output;
use std::process::id as process_id;
use std::sync::OnceLock;
use std::sync::atomic::AtomicUsize;
use std::sync::atomic::Ordering;

static NEXT_DIR_ID: AtomicUsize = AtomicUsize::new(0);
static DRIVER_BIN: OnceLock<PathBuf> = OnceLock::new();

struct TestDir(PathBuf);

impl TestDir {
    fn new(prefix: &str) -> Self {
        let id = NEXT_DIR_ID.fetch_add(1, Ordering::Relaxed);
        let dir = env::temp_dir().join(format!(
            "weld_rust_driver_test_{prefix}_{}_{id}",
            process_id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create test dir");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, rel: &str, content: &str) -> PathBuf {
        let path = self.0.join(rel);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent dir");
        }
        fs::write(&path, content).expect("write fixture file");
        path
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn resolve_env_path(key: &str) -> Option<PathBuf> {
    let raw = env::var_os(key)?;
    if raw.is_empty() {
        return None;
    }
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        return Some(path);
    }
    Some(env::current_dir().expect("current dir").join(path))
}

fn driver_binary() -> &'static Path {
    DRIVER_BIN
        .get_or_init(|| {
            if let Some(driver) = resolve_env_path("WELD_RUST_DRIVER") {
                return driver;
            }
            let out_dir = env::temp_dir().join(format!("weld_rust_driver_bin_{}", process_id()));
            fs::create_dir_all(&out_dir).expect("create driver bin dir");
            let driver_out = out_dir.join(format!("rust_driver{EXE_SUFFIX}"));
            let beside_test = Path::new(file!())
                .parent()
                .unwrap_or(Path::new("."))
                .join("rust_driver.rs");
            let src = if beside_test.is_file() {
                beside_test
            } else {
                env::current_dir()
                    .expect("current dir")
                    .join("rust_driver.rs")
            };
            let status = Command::new(rustc_path())
                .args(["--edition", "2024", "-O", "-o"])
                .arg(&driver_out)
                .arg(&src)
                .status()
                .expect("spawn rustc for driver");
            assert!(status.success(), "failed to compile rust_driver.rs");
            driver_out
        })
        .as_path()
}

fn rustc_sysroot() -> String {
    if let Some(sysroot) = resolve_env_path("WELD_RUSTC_SYSROOT") {
        return sysroot.to_string_lossy().into_owned();
    }
    let output = Command::new(rustc_path())
        .args(["--print", "sysroot"])
        .output()
        .expect("query rustc sysroot");
    assert!(output.status.success());
    String::from_utf8(output.stdout)
        .expect("utf8 sysroot")
        .trim()
        .to_string()
}

fn rustc_path() -> String {
    let rustc_name = format!("rustc{EXE_SUFFIX}");
    if let Some(sysroot) = resolve_env_path("WELD_RUSTC_SYSROOT") {
        let candidate = sysroot.join("bin").join(&rustc_name);
        if candidate.is_file() {
            return candidate.to_string_lossy().into_owned();
        }
    }
    let path_var = env::var_os("PATH").expect("PATH must be set");
    env::split_paths(&path_var)
        .map(|dir| dir.join(&rustc_name))
        .find(|candidate| candidate.is_file())
        .expect("rustc not found in PATH")
        .to_string_lossy()
        .into_owned()
}

fn run_driver_raw(exec_root: &Path, args: &[&str]) -> Output {
    Command::new(driver_binary())
        .current_dir(exec_root)
        .args(args)
        .output()
        .expect("execute rust_driver")
}

fn run_driver(exec_root: &Path, args: &[&str]) -> Output {
    let output = run_driver_raw(exec_root, args);
    assert!(
        output.status.success(),
        "rust_driver {:?} failed:\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn probe_cfg(exec_root: &Path, cfg_out: &Path, target: Option<&str>) -> String {
    let rustc = rustc_path();
    let sysroot = rustc_sysroot();
    let mut args = vec![
        "probe-cfg",
        "--rustc",
        &rustc,
        "--sysroot",
        &sysroot,
        "--out",
        cfg_out.to_str().unwrap(),
    ];
    if let Some(triple) = target {
        args.extend(["--target", triple]);
    }
    run_driver(exec_root, &args);
    fs::read_to_string(cfg_out).expect("read cfg file")
}

fn compile_with_spec(exec_root: &Path, spec_name: &str, lines: &[String], out_cli: Option<&Path>) {
    let spec_path = exec_root.join(spec_name);
    fs::write(&spec_path, format!("{}\n", lines.join("\n"))).expect("write compile spec");
    let mut args = vec!["compile", "--spec", spec_path.to_str().unwrap()];
    let out_str = out_cli.map(|p| p.to_str().unwrap().to_string());
    if let Some(ref out) = out_str {
        args.extend(["--out", out.as_str()]);
    }
    run_driver(exec_root, &args);
}

fn compile_bin(exec_root: &Path, spec_name: &str, src: &Path, out: &Path, extra: &[String]) {
    let mut lines = vec![
        format!("RUSTC\t{}", rustc_path()),
        format!("SYSROOT\t{}", rustc_sysroot()),
        "FLAG\t--edition".into(),
        "FLAG\t2024".into(),
        "FLAG\t--crate-type".into(),
        "FLAG\tbin".into(),
        format!("FLAG\t{}", src.display()),
    ];
    lines.extend_from_slice(extra);
    compile_with_spec(exec_root, spec_name, &lines, Some(out));
}

#[test]
fn probe_cfg_real_rustc_emits_host_and_sorted_cfgs() {
    // Arrange: temp exec root and cfg destination paths.
    let dir = TestDir::new("probe_cfg");
    let cfg_path = dir.path().join("rustc.cfg");
    let target_cfg_path = dir.path().join("target.cfg");

    // Act: probe cfg from the real host rustc, then re-probe with explicit --target.
    let contents = probe_cfg(dir.path(), &cfg_path, None);
    let host = contents
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("HOST="))
        .expect("HOST header");
    let target_contents = probe_cfg(dir.path(), &target_cfg_path, Some(host));

    // Assert: host triple, bare unix cfg, sorted entries, and explicit --target parity.
    let lines: Vec<&str> = contents.lines().collect();
    assert!(
        lines.contains(&"unix"),
        "expected bare unix cfg in {contents}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("target_os=")),
        "missing target_os in {contents}"
    );
    assert!(
        lines.iter().any(|l| l.starts_with("target_feature=")),
        "missing target_feature in {contents}"
    );
    let mut sorted = lines[1..].to_vec();
    sorted.sort();
    assert_eq!(&lines[1..], sorted.as_slice(), "cfg entries must be sorted");
    assert_eq!(contents, target_contents);
}

#[test]
fn buildscript_both_directive_styles_rewrites_paths_and_exports_metadata() {
    // Arrange: build script emitting cargo:: and cargo: directives plus upstream dep metadata.
    let dir = TestDir::new("buildscript_directives");
    let cfg_path = dir.path().join("rustc.cfg");
    probe_cfg(dir.path(), &cfg_path, None);
    let dep_meta = dir.write(
        "dep/metadata",
        "header=${WELD_OUT_DIR}/inc\nroot_cfg=${WELD_EXEC_ROOT}/shared.h\n",
    );
    let bs_src = dir.write(
        "pkg/build.rs",
        r#"use std::env;
use std::fs;
use std::path::Path;

fn main() {
    let out_dir = env::var("OUT_DIR").unwrap();
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let features = env::var("CARGO_CFG_TARGET_FEATURE").unwrap();
    let unix_set = env::var_os("CARGO_CFG_UNIX").is_some();
    let feat_fast = env::var("CARGO_FEATURE_FAST_MODE").unwrap();
    let dep_header = env::var("DEP_UPSTREAM_HEADER").unwrap();
    let dep_root = env::var("DEP_UPSTREAM_ROOT_CFG").unwrap();
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    let manifest_path = env::var("CARGO_MANIFEST_PATH").unwrap();
    let encoded_flags = env::var("CARGO_ENCODED_RUSTFLAGS").unwrap();
    assert!(unix_set, "CARGO_CFG_UNIX must be set");
    assert!(features.contains(','), "expected comma-joined target_feature, got {features}");
    assert_eq!(feat_fast, "1");
    assert_eq!(env::var("ZERO_AR_DATE").unwrap(), "1");
    assert!(Path::new(&manifest).join("build.rs").is_file());
    assert!(manifest_path.ends_with("/pkg/Cargo.toml"));
    assert!(encoded_flags.contains("--sysroot\x1f"));
    fs::write(
        Path::new(&out_dir).join("info.txt"),
        format!("{target_os}|{dep_header}|{dep_root}"),
    ).unwrap();
    println!("cargo::rustc-cfg=modern_cfg");
    println!("cargo::rustc-check-cfg=cfg(modern_cfg)");
    println!("cargo::rustc-env=GEN_PATH={out_dir}/info.txt");
    println!("cargo::rustc-link-search={out_dir}");
    println!("cargo::rustc-link-search=all={out_dir}/all_dir");
    println!("cargo::rustc-link-arg=-Wl,--as-needed");
    println!("cargo::rustc-link-arg-tests=-Wl,--export-dynamic");
    println!("cargo::rustc-cdylib-link-arg=-Wl,-soname,libdemo.so");
    println!("cargo::rustc-link-arg-bin=my-app=-Wl,-z,now");
    println!("cargo::metadata=out_copy={out_dir}/exported.h");
    println!("cargo::warning=ignored warning");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo:rustc-cfg=legacy_cfg");
    println!("cargo:rustc-flags=-l m -L{out_dir}/attached");
    println!("cargo:legacy_meta={out_dir}/legacy.h");
    println!("cargo:rerun-if-env-changed=FOO");
}
"#,
    );
    let script_bin = dir.path().join("pkg/build-script-build");
    compile_bin(dir.path(), "build_bs.spec", &bs_src, &script_bin, &[]);
    let bs_out = dir.path().join("bs_out");
    let flags_out = dir.path().join("bs/rustc_flags");
    let env_out = dir.path().join("bs/rustc_env");
    let link_out = dir.path().join("bs/link_flags");
    let link_args_out = dir.path().join("bs/link_args");
    let meta_out = dir.path().join("bs/metadata");
    let spec = dir.write(
        "run_bs.spec",
        &format!(
            r#"SCRIPT	{script}
MANIFEST_DIR	pkg
CFG_FILE	{cfg}
RUSTC	{rustc}
SYSROOT	{sysroot}
LINKS	demo
FEATURE	fast-mode
DEP_METADATA_FILE	upstream	{dep_meta}	dep_out
"#,
            script = script_bin.display(),
            cfg = cfg_path.display(),
            rustc = rustc_path(),
            sysroot = rustc_sysroot(),
            dep_meta = dep_meta.display(),
        ),
    );

    // Act: run buildscript through rust_driver binding outputs via CLI flags.
    run_driver(
        dir.path(),
        &[
            "buildscript",
            "--spec",
            spec.to_str().unwrap(),
            "--out-dir",
            bs_out.to_str().unwrap(),
            "--rustc-flags-out",
            flags_out.to_str().unwrap(),
            "--rustc-env-out",
            env_out.to_str().unwrap(),
            "--link-flags-out",
            link_out.to_str().unwrap(),
            "--link-args-out",
            link_args_out.to_str().unwrap(),
            "--metadata-out",
            meta_out.to_str().unwrap(),
        ],
    );

    // Assert: directives parse both styles, default bare -L to native=, scope link_args, and keep -l out of link_flags.
    let flags = fs::read_to_string(&flags_out).unwrap();
    let envs = fs::read_to_string(&env_out).unwrap();
    let links = fs::read_to_string(&link_out).unwrap();
    let link_args = fs::read_to_string(&link_args_out).unwrap();
    let meta = fs::read_to_string(&meta_out).unwrap();
    let info = fs::read_to_string(bs_out.join("info.txt")).unwrap();
    assert!(flags.contains("--cfg\nmodern_cfg\n"), "flags: {flags}");
    assert!(flags.contains("--cfg\nlegacy_cfg\n"), "flags: {flags}");
    assert!(flags.contains("-l\nm\n"), "missing -l m in flags: {flags}");
    assert!(
        flags.contains("-L\nnative=${WELD_OUT_DIR}\n"),
        "bare link-search must default to native= in flags: {flags}"
    );
    assert!(
        flags.contains("-L\nall=${WELD_OUT_DIR}/all_dir\n"),
        "explicit all= must be preserved in flags: {flags}"
    );
    assert!(
        flags.contains("-L\nnative=${WELD_OUT_DIR}/attached\n"),
        "attached -L<dir> must normalize and rewrite in flags: {flags}"
    );
    assert!(
        !flags.contains(&bs_out.display().to_string()),
        "raw OUT_DIR leaked into {flags}"
    );
    assert_eq!(envs, "GEN_PATH=${WELD_OUT_DIR}/info.txt\n");
    assert!(
        links.contains("-L\nnative=${WELD_OUT_DIR}\n"),
        "missing transitive -L in links: {links}"
    );
    assert!(
        !links.contains("-l\nm\n"),
        "transitive link_flags must not duplicate -l: {links}"
    );
    assert!(link_args.contains("all\t-Wl,--as-needed\n"), "{link_args}");
    assert!(
        link_args.contains("test\t-Wl,--export-dynamic\n"),
        "{link_args}"
    );
    assert!(
        link_args.contains("cdylib\t-Wl,-soname,libdemo.so\n"),
        "{link_args}"
    );
    assert!(
        link_args.contains("bin:my-app\t-Wl,-z,now\n"),
        "{link_args}"
    );
    assert!(
        meta.contains("out_copy=${WELD_OUT_DIR}/exported.h\n"),
        "{meta}"
    );
    assert!(
        meta.contains("legacy_meta=${WELD_OUT_DIR}/legacy.h\n"),
        "{meta}"
    );
    assert!(
        info.ends_with(&format!(
            "|{}/inc|{}/shared.h",
            dir.path().join("dep_out").display(),
            dir.path().display()
        )),
        "unexpected info: {info}"
    );
}

#[test]
fn buildscript_and_compile_native_static_lib_links_and_runs() {
    // Arrange: build script compiling a C static lib with +whole-archive linked via rlib into a binary.
    let dir = TestDir::new("native_c_link");
    let cfg_path = dir.path().join("rustc.cfg");
    probe_cfg(dir.path(), &cfg_path, None);
    dir.write(
        "native/add.c",
        r#"int weld_add(int a, int b) {
    return a + b + 40;
}
"#,
    );
    let bs_src = dir.write(
        "native/build.rs",
        r#"use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let cc = env::var("CC").unwrap();
    let ar = env::var("AR").unwrap();
    let cflags = env::var("CFLAGS").unwrap();
    assert!(cflags.contains("-ffile-prefix-map="), "CFLAGS missing prefix map: {cflags}");
    let obj = out_dir.join("add.o");
    let archive = out_dir.join("libmathbox.a");
    let mut cc_cmd = Command::new(cc);
    for flag in cflags.split_whitespace() {
        cc_cmd.arg(flag);
    }
    assert!(cc_cmd.args(["-c", "add.c", "-o"]).arg(&obj).status().unwrap().success());
    assert!(Command::new(ar).args(["rcs"]).arg(&archive).arg(&obj).status().unwrap().success());
    println!("cargo::rustc-link-search=native={}", out_dir.display());
    println!("cargo::rustc-link-lib=static:+whole-archive=mathbox");
    println!("cargo::rustc-env=NATIVE_LABEL=mathbox-v1");
}
"#,
    );
    let bs_bin = dir.path().join("native/build-script-build");
    compile_bin(dir.path(), "compile_native_bs.spec", &bs_src, &bs_bin, &[]);
    let bs_out = dir.path().join("native_out");
    let flags_out = dir.path().join("native_meta/rustc_flags");
    let env_out = dir.path().join("native_meta/rustc_env");
    let link_out = dir.path().join("native_meta/link_flags");
    let meta_out = dir.path().join("native_meta/metadata");
    let bs_spec = dir.write(
        "run_native_bs.spec",
        &format!(
            r#"SCRIPT	{script}
OUT_DIR	{out_dir}
MANIFEST_DIR	native
CFG_FILE	{cfg}
RUSTC	{rustc}
CC	cc
AR	ar
RUSTC_FLAGS_OUT	{flags}
RUSTC_ENV_OUT	{env_file}
LINK_FLAGS_OUT	{links}
METADATA_OUT	{meta}
"#,
            script = bs_bin.display(),
            out_dir = bs_out.display(),
            cfg = cfg_path.display(),
            rustc = rustc_path(),
            flags = flags_out.display(),
            env_file = env_out.display(),
            links = link_out.display(),
            meta = meta_out.display(),
        ),
    );
    let lib_src = dir.write(
        "native/lib.rs",
        r#"unsafe extern "C" {
    fn weld_add(a: i32, b: i32) -> i32;
}

pub fn label_and_sum() -> String {
    let sum = unsafe { weld_add(1, 1) };
    format!("{}:{sum}", env!("NATIVE_LABEL"))
}
"#,
    );
    let app_src = dir.write(
        "native/main.rs",
        "fn main() { println!(\"{}\", mathwrap::label_and_sum()); }\n",
    );
    let lib_rlib = dir.path().join("out/libmathwrap.rlib");
    let app_bin = dir.path().join("native_app");

    // Act: run C buildscript, compile rlib with +whole-archive, then link downstream bin with transitive link_flags.
    run_driver(
        dir.path(),
        &["buildscript", "--spec", bs_spec.to_str().unwrap()],
    );
    compile_with_spec(
        dir.path(),
        "compile_native_lib.spec",
        &[
            format!("RUSTC\t{}", rustc_path()),
            format!("SYSROOT\t{}", rustc_sysroot()),
            format!("OUT_DIR\t{}", bs_out.display()),
            format!("BUILD_ENV_FILE\t{}", env_out.display()),
            format!("BUILD_FLAGS_FILE\t{}", flags_out.display()),
            "FLAG\t--crate-name".into(),
            "FLAG\tmathwrap".into(),
            "FLAG\t--crate-type".into(),
            "FLAG\trlib".into(),
            "FLAG\t--edition".into(),
            "FLAG\t2024".into(),
            format!("FLAG\t{}", lib_src.display()),
        ],
        Some(&lib_rlib),
    );
    compile_bin(
        dir.path(),
        "compile_native_app.spec",
        &app_src,
        &app_bin,
        &[
            format!(
                "BUILD_FLAGS_FILE\t{}\t{}",
                link_out.display(),
                bs_out.display()
            ),
            "FLAG\t--extern".into(),
            format!("FLAG\tmathwrap={}", lib_rlib.display()),
        ],
    );
    let output = Command::new(&app_bin).output().expect("run native_app");

    // Assert: binary links without duplicate-symbol errors and prints expected result.
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "mathbox-v1:42"
    );
}

#[test]
fn compile_multi_version_reexported_proc_macro_and_manifest_env_runs_end_to_end() {
    // Arrange: two versions of foo, a proc-macro re-exported by consumer, DEP_RLIB_FILE, and -D warnings.
    let dir = TestDir::new("crate_graph");
    let foo_v1 = dir.write(
        "foo1/src/lib.rs",
        "pub fn version() -> &'static str { \"v1\" }\n",
    );
    let foo_v2 = dir.write(
        "foo2/src/lib.rs",
        "pub fn version() -> &'static str { \"v2\" }\n",
    );
    let macro_src = dir.write(
        "pm/src/lib.rs",
        r#"extern crate proc_macro;
use proc_macro::TokenStream;

#[proc_macro]
pub fn greeting(_input: TokenStream) -> TokenStream {
    "\"hello-from-macro\"".parse().unwrap()
}
"#,
    );
    dir.write("consumer/asset.txt", "asset-body");
    dir.write("consumer_out/gen.rs", "pub const GENERATED: i32 = 7;\n");
    let consumer_src = dir.write(
        "consumer/src/lib.rs",
        r#"include!(concat!(env!("OUT_DIR"), "/gen.rs"));
pub use pm::greeting;

pub fn summary() -> String {
    format!(
        "{}|{}|{}|{}|{}|{}",
        foo_v1::version(),
        foo_v2::version(),
        pm::greeting!(),
        GENERATED,
        env!("CUSTOM_TAG"),
        include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/asset.txt"))
    )
}
"#,
    );
    let consumer_env = dir.write("consumer_meta/env", "CUSTOM_TAG=reloc-${WELD_OUT_DIR}\n");
    let main_src = dir.write(
        "app/src/main.rs",
        "fn main() { println!(\"{}|{}\", consumer::summary(), consumer::greeting!()); }\n",
    );
    let rlib_v1 = dir.path().join("out_v1/libfoo-v1.rlib");
    let rlib_v2 = dir.path().join("out_v2/libfoo-v2.rlib");
    let pm_so = dir.path().join("out_pm/libpm-1.so");
    let consumer_rlib = dir.path().join("out_consumer/libconsumer-1.rlib");
    let app_bin = dir.path().join("out_app/app");
    let rustc = rustc_path();
    let sysroot = rustc_sysroot();
    let dep_rlibs = dir.write(
        "app.dep_rlibs",
        &format!(
            "{}\n{}\n{}\n{}\n",
            rlib_v1.display(),
            rlib_v2.display(),
            pm_so.display(),
            consumer_rlib.display()
        ),
    );

    // Act: compile all crates under -D warnings (proving no -C extra-filename warning) and run app.
    for (spec_name, meta, src, out) in [
        ("foo1.spec", "foo_v1", &foo_v1, &rlib_v1),
        ("foo2.spec", "foo_v2", &foo_v2, &rlib_v2),
    ] {
        fs::create_dir_all(out.parent().unwrap()).unwrap();
        compile_with_spec(
            dir.path(),
            spec_name,
            &[
                format!("RUSTC\t{rustc}"),
                format!("SYSROOT\t{sysroot}"),
                format!("METADATA\t{meta}"),
                "FLAG\t-D".into(),
                "FLAG\twarnings".into(),
                "FLAG\t--crate-name".into(),
                "FLAG\tfoo".into(),
                "FLAG\t--crate-type".into(),
                "FLAG\trlib".into(),
                "FLAG\t--edition".into(),
                "FLAG\t2024".into(),
                format!("FLAG\t{}", src.display()),
            ],
            Some(out),
        );
    }
    fs::create_dir_all(pm_so.parent().unwrap()).unwrap();
    compile_with_spec(
        dir.path(),
        "pm.spec",
        &[
            format!("RUSTC\t{rustc}"),
            format!("SYSROOT\t{sysroot}"),
            "METADATA\tpm_1".into(),
            "FLAG\t--crate-name".into(),
            "FLAG\tpm".into(),
            "FLAG\t--crate-type".into(),
            "FLAG\tproc-macro".into(),
            "FLAG\t--edition".into(),
            "FLAG\t2024".into(),
            format!("FLAG\t{}", macro_src.display()),
        ],
        Some(&pm_so),
    );
    fs::create_dir_all(consumer_rlib.parent().unwrap()).unwrap();
    compile_with_spec(
        dir.path(),
        "consumer.spec",
        &[
            format!("RUSTC\t{rustc}"),
            format!("SYSROOT\t{sysroot}"),
            "OUT_DIR\tconsumer_out".into(),
            "MANIFEST_DIR\tconsumer".into(),
            format!("BUILD_ENV_FILE\t{}", consumer_env.display()),
            "FLAG\t--crate-name".into(),
            "FLAG\tconsumer".into(),
            "FLAG\t--crate-type".into(),
            "FLAG\trlib".into(),
            "FLAG\t--edition".into(),
            "FLAG\t2024".into(),
            "FLAG\t--extern".into(),
            format!("FLAG\tfoo_v1={}", rlib_v1.display()),
            "FLAG\t--extern".into(),
            format!("FLAG\tfoo_v2={}", rlib_v2.display()),
            "FLAG\t--extern".into(),
            format!("FLAG\tpm={}", pm_so.display()),
            format!("FLAG\t{}", consumer_src.display()),
        ],
        Some(&consumer_rlib),
    );
    fs::create_dir_all(app_bin.parent().unwrap()).unwrap();
    compile_bin(
        dir.path(),
        "app.spec",
        &main_src,
        &app_bin,
        &[
            format!("DEP_RLIB_FILE\t{}", dep_rlibs.display()),
            "FLAG\t--extern".into(),
            format!("FLAG\tconsumer={}", consumer_rlib.display()),
        ],
    );
    let output = Command::new(&app_bin).output().expect("run app");

    // Assert: multi-version rlibs, re-exported proc-macro via DEP_RLIB_FILE, OUT_DIR, and manifest succeed.
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let expected = format!(
        "v1|v2|hello-from-macro|7|reloc-{}|asset-body|hello-from-macro",
        dir.path().join("consumer_out").display()
    );
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), expected);
}

#[test]
fn buildscript_sibling_prefix_and_exec_root_relocation_preserves_exact_paths() {
    // Arrange: build script emitting OUT_DIR, sibling OUT_DIR2, consecutive non-boundary OUT_DIR, and manifest asset.
    let dir = TestDir::new("prefix_boundary");
    let cfg_path = dir.path().join("rustc.cfg");
    probe_cfg(dir.path(), &cfg_path, None);
    dir.write("pkg/data.txt", "from-exec-root");
    let bs_src = dir.write(
        "pkg/build.rs",
        r#"use std::env;
use std::path::Path;

fn main() {
    let out_dir = env::var("OUT_DIR").unwrap();
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    assert!(Path::new(&manifest).is_absolute(), "CARGO_MANIFEST_DIR must be absolute: {manifest}");
    println!("cargo::rustc-env=EXACT={out_dir}");
    println!("cargo::rustc-env=SUBPATH={out_dir}/gen.rs");
    println!("cargo::rustc-env=SIBLING={out_dir}2/keep.rs");
    println!("cargo::rustc-env=CONSECUTIVE=x{out_dir}{out_dir}");
    println!("cargo::rustc-env=DATA_PATH={manifest}/data.txt");
    println!("cargo::metadata=include_dir={manifest}");
}
"#,
    );
    let bs_bin = dir.path().join("pkg/build-script-build");
    compile_bin(dir.path(), "compile_prefix_bs.spec", &bs_src, &bs_bin, &[]);
    let flags_out = dir.path().join("meta/rustc_flags");
    let env_out = dir.path().join("meta/rustc_env");
    let link_out = dir.path().join("meta/link_flags");
    let meta_out = dir.path().join("meta/metadata");
    let spec = dir.write(
        "run_prefix_bs.spec",
        &format!(
            r#"SCRIPT	{script}
OUT_DIR	out
MANIFEST_DIR	pkg
CFG_FILE	{cfg}
ENV	CARGO_MANIFEST_DIR=relative_should_not_override
RUSTC_FLAGS_OUT	{flags}
RUSTC_ENV_OUT	{env_file}
LINK_FLAGS_OUT	{links}
METADATA_OUT	{meta}
"#,
            script = bs_bin.display(),
            cfg = cfg_path.display(),
            flags = flags_out.display(),
            env_file = env_out.display(),
            links = link_out.display(),
            meta = meta_out.display(),
        ),
    );
    let app_src = dir.write(
        "consumer/src/main.rs",
        "fn main() { println!(\"{}\", include_str!(env!(\"DATA_PATH\"))); }\n",
    );
    let app_bin = dir.path().join("consumer_app");

    // Act: run buildscript then compile consumer reading DATA_PATH via include_str!(env!(...)).
    run_driver(
        dir.path(),
        &["buildscript", "--spec", spec.to_str().unwrap()],
    );
    compile_bin(
        dir.path(),
        "compile_consumer.spec",
        &app_src,
        &app_bin,
        &[
            "OUT_DIR\tout".into(),
            format!("BUILD_ENV_FILE\t{}", env_out.display()),
        ],
    );
    let output = Command::new(&app_bin).output().expect("run consumer_app");

    // Assert: OUT_DIR/exec_root rewrite accurately, consecutive non-boundary text stays intact, and DATA_PATH expands.
    let envs = fs::read_to_string(&env_out).unwrap();
    let meta = fs::read_to_string(&meta_out).unwrap();
    assert!(envs.contains("EXACT=${WELD_OUT_DIR}\n"), "{envs}");
    assert!(envs.contains("SUBPATH=${WELD_OUT_DIR}/gen.rs\n"), "{envs}");
    assert!(
        envs.contains("SIBLING=${WELD_EXEC_ROOT}/out2/keep.rs\n"),
        "sibling prefix was corrupted: {envs}"
    );
    let raw_out = dir.path().join("out").display().to_string();
    assert!(
        envs.contains(&format!("CONSECUTIVE=x{raw_out}{raw_out}\n")),
        "consecutive non-boundary occurrence was corrupted: {envs}"
    );
    assert!(
        envs.contains("DATA_PATH=${WELD_EXEC_ROOT}/pkg/data.txt\n"),
        "{envs}"
    );
    assert_eq!(meta, "include_dir=${WELD_EXEC_ROOT}/pkg\n");
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "from-exec-root"
    );
}

#[test]
fn buildscript_disabled_link_directives_filters_lib_and_search() {
    // Arrange: build script emitting link-lib, link-search, and rustc-flags with both disabled.
    let dir = TestDir::new("disable_links");
    let cfg_path = dir.path().join("rustc.cfg");
    probe_cfg(dir.path(), &cfg_path, None);
    let bs_src = dir.write(
        "pkg/build.rs",
        r#"fn main() {
    println!("cargo::rustc-cfg=kept_cfg");
    println!("cargo::rustc-link-lib=static=dropped_lib");
    println!("cargo::rustc-link-search=native=/dropped/dir");
    println!("cargo::rustc-flags=-l dropped2 -L /dropped2 -lattached -L/attached");
}
"#,
    );
    let bs_bin = dir.path().join("pkg/build-script-build");
    compile_bin(dir.path(), "compile_disable_bs.spec", &bs_src, &bs_bin, &[]);
    let flags_out = dir.path().join("meta/rustc_flags");
    let env_out = dir.path().join("meta/rustc_env");
    let link_out = dir.path().join("meta/link_flags");
    let meta_out = dir.path().join("meta/metadata");
    let spec = dir.write(
        "run_disable_bs.spec",
        &format!(
            r#"SCRIPT	{script}
OUT_DIR	out
MANIFEST_DIR	pkg
CFG_FILE	{cfg}
ALLOW_LINK_LIB	false
ALLOW_LINK_SEARCH	false
RUSTC_FLAGS_OUT	{flags}
RUSTC_ENV_OUT	{env_file}
LINK_FLAGS_OUT	{links}
METADATA_OUT	{meta}
"#,
            script = bs_bin.display(),
            cfg = cfg_path.display(),
            flags = flags_out.display(),
            env_file = env_out.display(),
            links = link_out.display(),
            meta = meta_out.display(),
        ),
    );

    // Act: run buildscript with ALLOW_LINK_LIB=false and ALLOW_LINK_SEARCH=false.
    run_driver(
        dir.path(),
        &["buildscript", "--spec", spec.to_str().unwrap()],
    );

    // Assert: cfg is kept while all -l and -L flags are suppressed.
    assert_eq!(fs::read_to_string(&flags_out).unwrap(), "--cfg\nkept_cfg\n");
    assert_eq!(fs::read_to_string(&link_out).unwrap(), "");
}

#[test]
fn buildscript_modern_error_directive_fails_build() {
    // Arrange: build script emitting cargo::error=... while exiting 0.
    let dir = TestDir::new("bs_error_directive");
    let cfg_path = dir.path().join("rustc.cfg");
    probe_cfg(dir.path(), &cfg_path, None);
    let bs_src = dir.write(
        "pkg/build.rs",
        "fn main() { println!(\"cargo::error=missing required header\"); }\n",
    );
    let bs_bin = dir.path().join("pkg/build-script-build");
    compile_bin(dir.path(), "compile_err_bs.spec", &bs_src, &bs_bin, &[]);
    let spec = dir.write(
        "run_err_bs.spec",
        &format!(
            r#"SCRIPT	{script}
OUT_DIR	out
MANIFEST_DIR	pkg
CFG_FILE	{cfg}
RUSTC_FLAGS_OUT	meta/flags
RUSTC_ENV_OUT	meta/env
LINK_FLAGS_OUT	meta/links
METADATA_OUT	meta/meta
"#,
            script = bs_bin.display(),
            cfg = cfg_path.display(),
        ),
    );

    // Act: run buildscript through rust_driver.
    let output = run_driver_raw(
        dir.path(),
        &["buildscript", "--spec", spec.to_str().unwrap()],
    );

    // Assert: driver fails non-zero and surfaces the build script error text.
    assert!(!output.status.success(), "cargo::error must fail the build");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("missing required header"),
        "unexpected stderr: {stderr}"
    );
}

#[test]
fn compile_argfile_placeholder_env_precedence_and_scoped_link_args() {
    // Arrange: consumer with @${WELD_OUT_DIR}/spaced args, env override from build_env, dep override out_dir, and scoped link args.
    let dir = TestDir::new("argfile_override");
    dir.write("own_out/own.txt", "own-value");
    dir.write("own_out/with space.args", "--cfg\nown_flag\n");
    let dep_out = dir.path().join("dep_out");
    fs::create_dir_all(&dep_out).expect("create dep_out");
    let dep_c = dir.write("dep_src.c", "int dep_marker(void) { return 99; }\n");
    let dep_obj = dep_out.join("dep.o");
    let dep_archive = dep_out.join("libdepcheck.a");
    assert!(
        Command::new("cc")
            .args(["-c"])
            .arg(&dep_c)
            .arg("-o")
            .arg(&dep_obj)
            .status()
            .expect("compile dep.c")
            .success()
    );
    assert!(
        Command::new("ar")
            .args(["rcs"])
            .arg(&dep_archive)
            .arg(&dep_obj)
            .status()
            .expect("archive libdepcheck.a")
            .success()
    );
    let dep_flags = dir.write(
        "dep.flags",
        "--cfg\ndep_flag\n--check-cfg\ncfg(own_flag, dep_flag)\n",
    );
    let own_env = dir.write(
        "own.env",
        "OWN_FILE=${WELD_OUT_DIR}/own.txt\nOVERRIDDEN=from-buildscript\n",
    );
    let link_args = dir.write(
        "own.link_args",
        "cdylib\t-Wl,--invalid-flag-if-applied-to-bin\ntest\t-Wl,--invalid-test-flag\nbin:my_app\t-Wl,--as-needed\n",
    );
    let src = dir.write(
        "main.rs",
        r#"unsafe extern "C" {
    fn dep_marker() -> i32;
}

fn main() {
    assert!(cfg!(own_flag));
    assert!(cfg!(dep_flag));
    let marker = unsafe { dep_marker() };
    println!("{}:{}:{marker}", include_str!(env!("OWN_FILE")), env!("OVERRIDDEN"));
}
"#,
    );
    let bin = dir.path().join("app");
    let dep_override_src = dir.write(
        "dep_override.flags",
        "-L\nnative=${WELD_OUT_DIR}\n-l\nstatic=depcheck\n",
    );

    // Act: compile bin with @${WELD_OUT_DIR}/with space.args, static ENV overridden by BUILD_ENV_FILE, and scoped link_args.
    compile_bin(
        dir.path(),
        "argfile.spec",
        &src,
        &bin,
        &[
            "OUT_DIR\town_out".into(),
            "ENV\tOVERRIDDEN=from-static".into(),
            format!("BUILD_ENV_FILE\t{}", own_env.display()),
            format!("BUILD_FLAGS_FILE\t{}", dep_flags.display()),
            format!("BUILD_FLAGS_FILE\t{}\tdep_out", dep_override_src.display()),
            format!("BUILD_LINK_ARGS_FILE\t{}", link_args.display()),
            "FLAG\t--crate-name".into(),
            "FLAG\tmy_app".into(),
            "FLAG\t@${WELD_OUT_DIR}/with space.args".into(),
        ],
    );
    let output = Command::new(&bin).output().expect("run app");

    // Assert: buildscript env wins over static ENV, spaced @argfile expands, invalid cdylib/test link-args are skipped.
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "own-value:from-buildscript:99"
    );
}

#[test]
fn compile_large_arg_list_spills_to_response_file_and_cleans_up() {
    // Arrange: binary compiled with > 8 KiB of rustc flags and a dedicated TMPDIR.
    let dir = TestDir::new("rsp_spill");
    let rsp_dir = dir.path().join("tmp_rsp");
    fs::create_dir_all(&rsp_dir).expect("create rsp temp dir");
    let src = dir.write(
        "main.rs",
        r#"fn main() {
    assert!(cfg!(feature = "final marker"));
    println!("rsp-ok");
}
"#,
    );
    let bin = dir.path().join("rsp_app");
    let mut lines = vec![
        format!("RUSTC\t{}", rustc_path()),
        format!("SYSROOT\t{}", rustc_sysroot()),
        "FLAG\t--edition".into(),
        "FLAG\t2024".into(),
        format!("FLAG\t{}", src.display()),
    ];
    for index in 0..1600 {
        lines.push("FLAG\t--cfg".into());
        lines.push(format!(
            "FLAG\tweld_pad_{index:04}_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"
        ));
    }
    lines.push("FLAG\t--cfg".into());
    lines.push("FLAG\tfeature=\"final marker\"".into());
    let spec_path = dir.write("rsp.spec", &format!("{}\n", lines.join("\n")));

    // Act: compile via rust_driver with TMPDIR pointing at the isolated directory and run the binary.
    let compile = Command::new(driver_binary())
        .current_dir(dir.path())
        .env("TMPDIR", &rsp_dir)
        .env("TEMP", &rsp_dir)
        .env("TMP", &rsp_dir)
        .args([
            "compile",
            "--spec",
            spec_path.to_str().unwrap(),
            "--out",
            bin.to_str().unwrap(),
        ])
        .output()
        .expect("execute rust_driver");
    assert!(
        compile.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&compile.stderr)
    );
    let run = Command::new(&bin).output().expect("run rsp_app");

    // Assert: trailing quoted flag applied and no temporary response file leaked in TMPDIR.
    assert!(
        run.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(String::from_utf8(run.stdout).unwrap().trim(), "rsp-ok");
    assert_eq!(fs::read_dir(&rsp_dir).unwrap().count(), 0);
}

#[test]
fn replace_bounded_windows_separators_rewrites_only_bounded_matches() {
    // Arrange: Windows path with backslash, semicolon, and unbounded sibling/prefix occurrences.
    let needle = r"C:\work\out";
    let input = r"LIB=C:\work\out\lib;C:\work\out2\lib;C:\work\out;xC:\work\out";

    // Act: rewrite exact bounded occurrences.
    let actual = rust_driver::replace_bounded(input, needle, "${WELD_OUT_DIR}");

    // Assert: backslash and semicolon boundaries match while sibling/prefix text stays intact.
    assert_eq!(
        actual,
        r"LIB=${WELD_OUT_DIR}\lib;C:\work\out2\lib;${WELD_OUT_DIR};xC:\work\out"
    );
}

#[test]
fn buildscript_manifest_link_search_relocates_into_out_dir() {
    // Arrange: build script emitting native and framework search dirs inside CARGO_MANIFEST_DIR.
    let dir = TestDir::new("relocate_link_search");
    let cfg_path = dir.path().join("rustc.cfg");
    probe_cfg(dir.path(), &cfg_path, None);
    dir.write("pkg/lib/foo.lib", "static-lib-bytes");
    dir.write("pkg/frameworks/bar.bin", "framework-bytes");
    let bs_src = dir.write(
        "pkg/build.rs",
        r#"use std::env;

fn main() {
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo::rustc-link-search=native={manifest}/lib");
    println!("cargo::rustc-flags=-L framework={manifest}/frameworks -L {manifest}/lib");
}
"#,
    );
    let bs_bin = dir.path().join("pkg/build-script-build");
    compile_bin(dir.path(), "compile_reloc_bs.spec", &bs_src, &bs_bin, &[]);
    let flags_out = dir.path().join("meta/rustc_flags");
    let env_out = dir.path().join("meta/rustc_env");
    let link_out = dir.path().join("meta/link_flags");
    let meta_out = dir.path().join("meta/metadata");
    let spec = dir.write(
        "run_reloc_bs.spec",
        &format!(
            r#"SCRIPT	{script}
OUT_DIR	out
MANIFEST_DIR	pkg
CFG_FILE	{cfg}
RUSTC_FLAGS_OUT	{flags}
RUSTC_ENV_OUT	{env_file}
LINK_FLAGS_OUT	{links}
METADATA_OUT	{meta}
"#,
            script = bs_bin.display(),
            cfg = cfg_path.display(),
            flags = flags_out.display(),
            env_file = env_out.display(),
            links = link_out.display(),
            meta = meta_out.display(),
        ),
    );

    // Act: run buildscript so manifest search directories are copied into OUT_DIR.
    run_driver(
        dir.path(),
        &["buildscript", "--spec", spec.to_str().unwrap()],
    );

    // Assert: prefixes are preserved, shared dirs reuse index 0, and files are copied into out/_weld_link_search.
    let expected = format!(
        "-L
native=${{WELD_OUT_DIR}}{sep}_weld_link_search{sep}0
-L
framework=${{WELD_OUT_DIR}}{sep}_weld_link_search{sep}1
-L
native=${{WELD_OUT_DIR}}{sep}_weld_link_search{sep}0
",
        sep = MAIN_SEPARATOR,
    );
    assert_eq!(fs::read_to_string(&flags_out).unwrap(), expected);
    assert_eq!(fs::read_to_string(&link_out).unwrap(), expected);
    assert_eq!(
        fs::read_to_string(dir.path().join("out/_weld_link_search/0/foo.lib")).unwrap(),
        "static-lib-bytes"
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("out/_weld_link_search/1/bar.bin")).unwrap(),
        "framework-bytes"
    );
}

#[test]
fn buildscript_msvc_target_skips_gcc_prefix_map_flags() {
    // Arrange: build script capturing CFLAGS and CXXFLAGS under an MSVC target triple.
    let dir = TestDir::new("msvc_prefix_map");
    let cfg_path = dir.path().join("rustc.cfg");
    probe_cfg(dir.path(), &cfg_path, None);
    let bs_src = dir.write(
        "pkg/build.rs",
        r#"use std::env;

fn main() {
    let cflags = env::var("CFLAGS").unwrap_or_default();
    let cxxflags = env::var("CXXFLAGS").unwrap_or_default();
    println!("cargo::rustc-env=CAPTURED_CFLAGS={cflags}");
    println!("cargo::rustc-env=CAPTURED_CXXFLAGS={cxxflags}");
}
"#,
    );
    let bs_bin = dir.path().join("pkg/build-script-build");
    compile_bin(dir.path(), "compile_msvc_bs.spec", &bs_src, &bs_bin, &[]);
    let flags_out = dir.path().join("meta/rustc_flags");
    let env_out = dir.path().join("meta/rustc_env");
    let link_out = dir.path().join("meta/link_flags");
    let meta_out = dir.path().join("meta/metadata");
    let spec = dir.write(
        "run_msvc_bs.spec",
        &format!(
            r#"SCRIPT	{script}
OUT_DIR	out
MANIFEST_DIR	pkg
CFG_FILE	{cfg}
TARGET	x86_64-pc-windows-msvc
ENV	CFLAGS=/O2
ENV	CXXFLAGS=/O2
RUSTC_FLAGS_OUT	{flags}
RUSTC_ENV_OUT	{env_file}
LINK_FLAGS_OUT	{links}
METADATA_OUT	{meta}
"#,
            script = bs_bin.display(),
            cfg = cfg_path.display(),
            flags = flags_out.display(),
            env_file = env_out.display(),
            links = link_out.display(),
            meta = meta_out.display(),
        ),
    );

    // Act: run buildscript targeting x86_64-pc-windows-msvc.
    run_driver(
        dir.path(),
        &["buildscript", "--spec", spec.to_str().unwrap()],
    );

    // Assert: existing compiler flags are preserved without GCC prefix-map flags.
    assert_eq!(
        fs::read_to_string(&env_out).unwrap(),
        "CAPTURED_CFLAGS=/O2\nCAPTURED_CXXFLAGS=/O2\n"
    );
}

#[test]
fn process_rustc_flags_windows_mode_preserves_backslashes() {
    // Arrange: Windows-style rustc-flags with unquoted and quoted backslash paths.
    let mut parsed = rust_driver::ParsedDirectives::default();
    let raw = r#"-L C:\work\pkg\lib -L "C:\work\my dir\lib\""#;

    // Act: parse rustc-flags with POSIX backslash escaping disabled.
    rust_driver::process_rustc_flags_with_escapes(raw, true, true, false, &mut parsed)
        .expect("parse windows rustc-flags");

    // Assert: all path backslashes survive intact in rustc_flags and link_flags.
    let expected = vec![
        "-L",
        r"native=C:\work\pkg\lib",
        "-L",
        r"native=C:\work\my dir\lib\",
    ];
    assert_eq!(parsed.rustc_flags, expected);
    assert_eq!(parsed.link_flags, expected);
}

#[test]
fn buildscript_manifest_link_search_relocates_framework_bundle() {
    // Arrange: build script emitting a framework search dir containing a .framework bundle.
    let dir = TestDir::new("relocate_framework_bundle");
    let cfg_path = dir.path().join("rustc.cfg");
    probe_cfg(dir.path(), &cfg_path, None);
    dir.write("pkg/frameworks/Foo.framework/Versions/A/Foo", "fw-binary");
    dir.write("pkg/frameworks/Foo.framework/Foo", "fw-top-binary");
    let bs_src = dir.write(
        "pkg/build.rs",
        r#"use std::env;

fn main() {
    let manifest = env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo::rustc-link-search=framework={manifest}/frameworks");
}
"#,
    );
    let bs_bin = dir
        .path()
        .join(format!("pkg/build-script-build{EXE_SUFFIX}"));
    compile_bin(dir.path(), "compile_fw_bs.spec", &bs_src, &bs_bin, &[]);
    let flags_out = dir.path().join("meta/rustc_flags");
    let env_out = dir.path().join("meta/rustc_env");
    let link_out = dir.path().join("meta/link_flags");
    let meta_out = dir.path().join("meta/metadata");
    let spec = dir.write(
        "run_fw_bs.spec",
        &format!(
            r#"SCRIPT	{script}
OUT_DIR	out
MANIFEST_DIR	pkg
CFG_FILE	{cfg}
RUSTC_FLAGS_OUT	{flags}
RUSTC_ENV_OUT	{env_file}
LINK_FLAGS_OUT	{links}
METADATA_OUT	{meta}
"#,
            script = bs_bin.display(),
            cfg = cfg_path.display(),
            flags = flags_out.display(),
            env_file = env_out.display(),
            links = link_out.display(),
            meta = meta_out.display(),
        ),
    );

    // Act: run buildscript so the framework bundle is relocated into OUT_DIR.
    run_driver(
        dir.path(),
        &["buildscript", "--spec", spec.to_str().unwrap()],
    );

    // Assert: Foo.framework contents are copied recursively into out/_weld_link_search/0.
    let expected = format!(
        "-L
framework=${{WELD_OUT_DIR}}{sep}_weld_link_search{sep}0
",
        sep = MAIN_SEPARATOR,
    );
    assert_eq!(fs::read_to_string(&flags_out).unwrap(), expected);
    assert_eq!(
        fs::read_to_string(dir.path().join("out/_weld_link_search/0/Foo.framework/Foo")).unwrap(),
        "fw-top-binary"
    );
    assert_eq!(
        fs::read_to_string(
            dir.path()
                .join("out/_weld_link_search/0/Foo.framework/Versions/A/Foo")
        )
        .unwrap(),
        "fw-binary"
    );
}

#[cfg(unix)]
#[test]
fn maybe_relocate_search_dir_symlinked_manifest_subdir_relocates_into_out_dir() {
    // Arrange: symlink inside manifest_dir pointing to a library dir outside manifest_canon.
    let dir = TestDir::new("relocate_symlinked_subdir");
    let manifest_dir = dir.path().join("pkg");
    let out_dir = dir.path().join("out");
    fs::create_dir_all(&manifest_dir).expect("create manifest dir");
    fs::create_dir_all(&out_dir).expect("create out dir");
    dir.write("external_lib/libmapped.a", "mapped-bytes");
    unix_symlink(dir.path().join("external_lib"), manifest_dir.join("mapped"))
        .expect("symlink mapped dir");
    let manifest_canon = fs::canonicalize(&manifest_dir).expect("canonicalize manifest");
    let out_canon = fs::canonicalize(&out_dir).expect("canonicalize out");
    let mut relocated = BTreeMap::new();

    // Act: relocate the symlinked search dir inside manifest_dir.
    let dest = rust_driver::maybe_relocate_search_dir(
        "mapped",
        &manifest_dir,
        &manifest_canon,
        &out_dir,
        &out_canon,
        &mut relocated,
    )
    .expect("relocate symlinked subdir");

    // Assert: directory is relocated into _weld_link_search/0 and its file is copied.
    assert_eq!(dest, Some(out_dir.join("_weld_link_search/0")));
    assert_eq!(
        fs::read_to_string(out_dir.join("_weld_link_search/0/libmapped.a")).unwrap(),
        "mapped-bytes"
    );
}

#[cfg(unix)]
#[test]
fn copy_search_dir_entries_framework_bundle_preserves_relative_symlink() {
    // Arrange: framework bundle with a Versions/Current -> A relative symlink.
    let dir = TestDir::new("copy_framework_symlink");
    let src = dir.path().join("frameworks");
    let dest = dir.path().join("out/_weld_link_search/0");
    let out_dir = dir.path().join("out");
    fs::create_dir_all(&out_dir).expect("create out dir");
    dir.write("frameworks/Foo.framework/Versions/A/Foo", "fw-bytes");
    unix_symlink("A", src.join("Foo.framework/Versions/Current")).expect("symlink Current");
    let out_canon = fs::canonicalize(&out_dir).expect("canonicalize out");

    // Act: copy search dir entries into OUT_DIR.
    rust_driver::copy_search_dir_entries(&src, &dest, &out_canon).expect("copy framework dir");

    // Assert: relative symlink is preserved as a symlink pointing to A.
    let copied_link = dest.join("Foo.framework/Versions/Current");
    assert!(
        fs::symlink_metadata(&copied_link)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(fs::read_link(&copied_link).unwrap(), Path::new("A"));
    assert_eq!(
        fs::read_to_string(copied_link.join("Foo")).unwrap(),
        "fw-bytes"
    );
}

#[test]
fn buildscript_absent_profile_scalars_defaults_to_unoptimized_debug_false() {
    // Arrange: buildscript spec omitting OPT_LEVEL, DEBUG, and PROFILE.
    let extra_spec = "";

    // Act: run probe buildscript through rust_driver.
    let captured_env = run_buildscript_profile_probe("profile_defaults", extra_spec);

    // Assert: buildscript receives unoptimized debug=false defaults.
    assert_eq!(captured_env, "OPT_LEVEL=0\nDEBUG=false\nPROFILE=debug\n");
}

#[test]
fn buildscript_profile_scalars_propagates_opt_level_debug_and_profile() {
    // Arrange: buildscript spec with explicit release optimization and debug flags.
    let extra_spec = "OPT_LEVEL\t2\nDEBUG\ttrue\nPROFILE\trelease\n";

    // Act: run probe buildscript through rust_driver.
    let captured_env = run_buildscript_profile_probe("profile_explicit", extra_spec);

    // Assert: buildscript receives the exact spec profile scalars.
    assert_eq!(captured_env, "OPT_LEVEL=2\nDEBUG=true\nPROFILE=release\n");
}

fn run_buildscript_profile_probe(name: &str, extra_spec: &str) -> String {
    let dir = TestDir::new(name);
    let cfg_path = dir.path().join("rustc.cfg");
    probe_cfg(dir.path(), &cfg_path, None);
    let bs_src = dir.write(
        "pkg/build.rs",
        r#"use std::env;

fn main() {
    for key in ["OPT_LEVEL", "DEBUG", "PROFILE"] {
        println!("cargo::rustc-env={key}={}", env::var(key).unwrap_or_default());
    }
}
"#,
    );
    let bs_bin = dir.path().join("pkg/build-script-build");
    compile_bin(dir.path(), "compile_profile_bs.spec", &bs_src, &bs_bin, &[]);
    let flags_out = dir.path().join("meta/rustc_flags");
    let env_out = dir.path().join("meta/rustc_env");
    let link_out = dir.path().join("meta/link_flags");
    let meta_out = dir.path().join("meta/metadata");
    let spec = dir.write(
        "run_profile_bs.spec",
        &format!(
            r#"SCRIPT	{script}
OUT_DIR	out
MANIFEST_DIR	pkg
CFG_FILE	{cfg}
{extra_spec}RUSTC_FLAGS_OUT	{flags}
RUSTC_ENV_OUT	{env_file}
LINK_FLAGS_OUT	{links}
METADATA_OUT	{meta}
"#,
            script = bs_bin.display(),
            cfg = cfg_path.display(),
            flags = flags_out.display(),
            env_file = env_out.display(),
            links = link_out.display(),
            meta = meta_out.display(),
        ),
    );
    run_driver(
        dir.path(),
        &["buildscript", "--spec", spec.to_str().unwrap()],
    );
    fs::read_to_string(&env_out).unwrap()
}
