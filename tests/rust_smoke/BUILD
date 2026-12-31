load("//rust_rules:defs.bzl", "rust_test")

# End-to-end Rust smoke test verifying that Weld can download, run build scripts for,
# compile, and link the heaviest crates in `//rust/...` (proc macros, C/asm, and codegen).
rust_test(
    name = "rust_smoke_test",
    srcs = ["smoke.rs"],
    crate_root = "smoke.rs",
    edition = "2024",
    deps = [
        "//rust/anyhow/1.0.105:anyhow",
        "//rust/lightningcss/1.0.0-alpha.72:lightningcss",
        "//rust/oxc_allocator/0.144.0:oxc_allocator",
        "//rust/oxc_parser/0.144.0:oxc_parser",
        "//rust/oxc_span/0.144.0:oxc_span",
        "//rust/rolldown/1.2.4:rolldown",
        "//rust/rolldown_dev/1.2.4:rolldown_dev",
        "//rust/rquickjs/0.15.0:rquickjs",
        "//rust/rusqlite/0.40.2:rusqlite",
        "//rust/serde/1.0.230:serde",
        "//rust/serde_json/1.0.157:serde_json",
        "//rust/starlark/0.14.3:starlark",
        "//rust/tempfile/3.27.0:tempfile",
        "//rust/tokio/1.55.0:tokio",
        "//rust/tsrs_compiler/7.1.0:tsrs_compiler",
        "//rust/tsrs_core/7.1.0:tsrs_core",
        "//rust/tsrs_tsoptions/7.1.0:tsrs_tsoptions",
        "//rust/tsrs_vfs/7.1.0:tsrs_vfs",
    ],
)
