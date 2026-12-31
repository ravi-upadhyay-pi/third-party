load("//rust_rules:defs.bzl", "rust_binary")
load(":test_rule.bzl", "node_smoke_test")

rust_binary(
    name = "runner",
    srcs = ["runner.rs"],
    crate_root = "runner.rs",
    edition = "2024",
)

node_smoke_test(
    name = "node_smoke_test",
    node = "//node:node",
    runner = ":runner",
)
