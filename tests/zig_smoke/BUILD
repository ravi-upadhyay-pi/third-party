load("//rust_rules:defs.bzl", "rust_binary")
load(":test_rule.bzl", "zig_smoke_test")

rust_binary(
    name = "runner",
    srcs = ["runner.rs"],
    crate_root = "runner.rs",
    edition = "2024",
)

zig_smoke_test(
    name = "wasm_ld_smoke_test",
    runner = ":runner",
    wasm_ld = "//zig:wasm_ld",
    zig = "//zig:zig",
)
