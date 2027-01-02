load("@weld_rules//rules/rust:defs.weld", rust)

rust.test(
    name: "rust_smoke_test",
    root: "smoke.rs",
    edition: "2024",
    deps: [
        "//rust:anyhow",
        "//rust:lightningcss",
        "//rust:oxc_allocator",
        "//rust:oxc_parser",
        "//rust:oxc_span",
        "//rust:rolldown",
        "//rust:rolldown_dev",
        "//rust:rquickjs",
        "//rust:rusqlite",
        "//rust:serde",
        "//rust:serde_json",
        "//rust:starlark",
        "//rust:tempfile",
        "//rust:tokio",
        "//rust:tsrs_compiler",
        "//rust:tsrs_core",
        "//rust:tsrs_tsoptions",
        "//rust:tsrs_vfs",
    ],
)
