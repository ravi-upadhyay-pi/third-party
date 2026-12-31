use anyhow::{Result, anyhow};
use lightningcss::printer::PrinterOptions;
use lightningcss::stylesheet::{ParserOptions, StyleSheet};
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;
use rolldown::{Bundler, BundlerOptions, ExperimentalOptions, InputItem};
use rolldown_dev::{BundlerConfig, DevEngine, DevOptions, RebuildStrategy};
use rquickjs::{Context as JsContext, Runtime as JsRuntime};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use starlark::environment::{Globals, Module};
use starlark::eval::Evaluator;
use starlark::syntax::{AstModule, Dialect};
use std::fs;
use std::iter;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use tempfile::tempdir;
use tokio::runtime::Runtime as TokioRuntime;
use tsrs_compiler::{
    ProgramOptions, get_diagnostics_of_any_program, new_cached_fs_compiler_host, new_program,
};
use tsrs_core::tspath::to_path;
use tsrs_core::{Context as TsContext, P};
use tsrs_tsoptions::{
    ParseConfigHost, parse_config_file_text_to_json, parse_json_config_file_content,
};
use tsrs_vfs::{FS, bundled, vfstest};

/// Minimal payload used to verify `serde` derive proc-macro expansion and JSON round-tripping.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Greeting {
    message: String,
    count: u32,
}

/// Minimal `tsrs_tsoptions::ParseConfigHost` backed by an in-memory virtual filesystem so
/// `tsconfig.json` parsing runs without touching host disk paths.
struct ConfigHost(Arc<dyn FS>);

impl ParseConfigHost for ConfigHost {
    fn fs(&self) -> &dyn FS {
        self.0.as_ref()
    }

    fn get_current_directory(&self) -> &str {
        "/"
    }
}

/// Verifies proc-macro crates (`serde_derive`) and `serde_json` build and execute cleanly.
#[test]
fn serde_json_round_trip_preserves_struct_fields() -> Result<()> {
    // Arrange: build a serializable payload.
    let original = Greeting {
        message: "hello".into(),
        count: 42,
    };

    // Act: serialize to JSON and deserialize back.
    let encoded = serde_json::to_string(&original)?;
    let decoded: Greeting = serde_json::from_str(&encoded)?;

    // Assert: round-tripped struct equals the original.
    assert_eq!(decoded, original);
    Ok(())
}

/// Verifies the pure-Rust `oxc` parser and arena allocator crates compile and parse TypeScript.
#[test]
fn oxc_parser_valid_typescript_parses_without_errors() {
    // Arrange: prepare allocator and a TypeScript snippet.
    let allocator = Allocator::default();
    let source = "export const answer: number = 42;";

    // Act: parse the source as TypeScript.
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();

    // Assert: parsing completes with one statement and no errors.
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(parsed.program.body.len(), 1);
}

/// Exercises `rolldown` bundling on a Tokio runtime, which transitively builds and links
/// `blake3`'s C/assembly SIMD build script and `ts-rs` proc-macro dependencies.
#[test]
fn rolldown_single_entry_bundles_javascript() -> Result<()> {
    // Arrange: write a single entry module in a temporary directory.
    let dir = tempdir()?;
    let entry = dir.path().join("index.js");
    fs::write(&entry, "export const value = 1 + 2;\n")?;
    let options = BundlerOptions {
        input: Some(vec![InputItem {
            name: Some("index".into()),
            import: entry.to_string_lossy().into_owned(),
        }]),
        cwd: Some(dir.path().to_path_buf()),
        ..Default::default()
    };

    // Act: generate the bundle on a Tokio runtime.
    let output = TokioRuntime::new()?.block_on(async {
        Bundler::new(options)
            .expect("bundler init")
            .generate()
            .await
            .expect("bundle generate")
    });

    // Assert: bundler emits at least one chunk.
    assert!(!output.assets.is_empty());
    Ok(())
}

/// Exercises `rolldown_dev` with `rolldown`'s `experimental` feature, including the native file
/// watcher crates behind it.
#[test]
fn dev_engine_edited_file_rebuilds_bundle() -> Result<()> {
    // Arrange: run a dev engine that reports every build.
    let dir = tempdir()?;
    let entry = dir.path().join("index.js");
    fs::write(&entry, "console.log('before');\n")?;
    let config = BundlerConfig::new(
        BundlerOptions {
            input: Some(vec!["./index.js".to_string().into()]),
            cwd: Some(dir.path().to_path_buf()),
            experimental: Some(ExperimentalOptions {
                incremental_build: Some(true),
                ..Default::default()
            }),
            ..Default::default()
        },
        vec![],
    );
    let (sender, builds) = mpsc::channel();
    let options = DevOptions {
        rebuild_strategy: Some(RebuildStrategy::Always),
        // A panic in here would stop the engine, so failed builds are reported too.
        on_output: Some(Arc::new(move |result| {
            let build = result.map_err(|error| format!("{error:?}")).map(|output| {
                let files = output.assets.iter().map(|asset| asset.content_as_bytes());
                files
                    .map(|code| String::from_utf8_lossy(code).into_owned())
                    .collect::<String>()
            });
            let _ = sender.send(build);
        })),
        ..Default::default()
    };
    let runtime = TokioRuntime::new()?;
    let engine = DevEngine::new(config, options).expect("dev engine init");
    let started = runtime.block_on(engine.run());
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    // Other builds may come first, as the watcher can see a write halfway.
    let mut wait_for = |text: &str| {
        let next = || {
            builds
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .ok()
        };
        iter::from_fn(next).any(|build| {
            let is_match = build.as_ref().is_ok_and(|code| code.contains(text));
            seen.push(build);
            is_match
        })
    };
    let has_first = wait_for("before");

    // Act: edit the entry and wait for the watcher to trigger a build.
    let edited = fs::write(&entry, "console.log('after');\n");
    let has_second = wait_for("after");

    // Assert: a build had the old code, and a later one the new code.
    let closed = runtime.block_on(engine.close());
    started.expect("dev engine run");
    edited?;
    closed.expect("dev engine close");
    assert!(has_first && has_second, "builds: {seen:#?}");
    Ok(())
}

/// Exercises `tsrs_compiler` type-checking against bundled lib declarations, verifying
/// `tsrs_core`'s build script (which emits the `compressed_ptrs` cfg flag) and VFS crates.
#[test]
fn tsrs_compiler_valid_typescript_reports_no_diagnostics() -> Result<()> {
    // Arrange: build an in-memory TypeScript project with bundled lib files.
    let files: Arc<dyn FS> = Arc::new(bundled::wrap_fs(vfstest::from_map(
        [("/index.ts", "export const answer: number = 42;\n")],
        true,
    )));
    let name = "/tsconfig.json";
    let tsconfig = r#"{"compilerOptions":{"strict":true,"noEmit":true},"files":["index.ts"]}"#;
    let (json, parse_errors) =
        parse_config_file_text_to_json(name, to_path(name, "/", true), tsconfig);
    assert!(parse_errors.is_empty());
    let config = parse_json_config_file_content(
        json,
        &ConfigHost(Arc::clone(&files)),
        "/",
        None,
        name,
        &[],
        None,
    );
    let host = new_cached_fs_compiler_host("/", files, &bundled::lib_path(), None, None, None);
    let context = TsContext::background();

    // Act: type-check the program with tsrs.
    let program = new_program(&context, ProgramOptions::new(P::new(config), host))
        .map_err(|error| anyhow!("{error:?}"))?;
    let diagnostics = get_diagnostics_of_any_program(
        &context,
        program,
        None,
        false,
        &mut |ctx, file| program.get_bind_diagnostics(ctx, file),
        &mut |ctx, file| program.get_semantic_diagnostics(ctx, file),
    );

    // Assert: valid TypeScript produces zero diagnostics.
    assert!(diagnostics.is_empty());
    Ok(())
}

/// Verifies `rquickjs` compiles and statically links the QuickJS C library via `rquickjs-sys`'s
/// build script and the system C toolchain.
#[test]
fn rquickjs_simple_expression_evaluates_in_quickjs() -> Result<()> {
    // Arrange: initialize a QuickJS runtime and context.
    let runtime = JsRuntime::new()?;
    let context = JsContext::full(&runtime)?;

    // Act: evaluate a JavaScript expression.
    let result: i32 = context.with(|ctx| ctx.eval("20 + 22"))?;

    // Assert: QuickJS returns the computed result.
    assert_eq!(result, 42);
    Ok(())
}

/// Verifies `lightningcss` CSS parsing and minification, covering `parcel_selectors`'s
/// build-script code generation.
#[test]
fn lightningcss_stylesheet_minifies_css() -> Result<()> {
    // Arrange: parse a CSS rule.
    let sheet = StyleSheet::parse("a { color: #ff0000; }", ParserOptions::default())
        .map_err(|error| anyhow!("{error}"))?;

    // Act: print the stylesheet with minification enabled.
    let printed = sheet.to_css(PrinterOptions {
        minify: true,
        ..Default::default()
    })?;

    // Assert: hex red is minified to the shortest token.
    assert_eq!(printed.code, "a{color:red}");
    Ok(())
}

/// Verifies `rusqlite` compiles and links the bundled SQLite C amalgamation via `libsqlite3-sys`.
#[test]
fn rusqlite_in_memory_database_round_trips_rows() -> Result<()> {
    // Arrange: open an in-memory SQLite database and create a table.
    let connection = Connection::open_in_memory()?;
    connection.execute(
        "CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT NOT NULL)",
        [],
    )?;

    // Act: insert a row and read it back.
    connection.execute("INSERT INTO items (name) VALUES (?1)", ["alpha"])?;
    let name: String =
        connection.query_row("SELECT name FROM items WHERE id = 1", [], |row| row.get(0))?;

    // Assert: queried row matches the inserted value.
    assert_eq!(name, "alpha");
    Ok(())
}

/// Verifies `starlark` parses and evaluates Starlark expressions cleanly on the hermetic toolchain.
#[test]
fn starlark_evaluator_arithmetic_expression_returns_expected_value() -> Result<()> {
    // Arrange: parse a Starlark module and prepare an evaluation environment.
    let ast = AstModule::parse("smoke.star", "20 + 22".to_owned(), &Dialect::Standard)
        .map_err(|error| anyhow!("{error}"))?;
    let globals = Globals::standard();

    // Act: evaluate the module on a temporary Starlark heap.
    let value = Module::with_temp_heap(|module| {
        let mut evaluator = Evaluator::new(&module);
        evaluator
            .eval_module(ast, &globals)
            .map(|result| result.unpack_i32())
            .map_err(|error| anyhow!("{error}"))
    })?;

    // Assert: evaluator produces the computed integer.
    assert_eq!(value, Some(42));
    Ok(())
}
