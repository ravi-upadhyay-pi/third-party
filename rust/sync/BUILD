load("//rust_rules:defs.bzl", "rust_binary", "rust_test")

rust_binary(
    name = "sync",
    srcs = ["main.rs"],
    crate_root = "main.rs",
    edition = "2024",
    visibility = ["PUBLIC"],
)

rust_test(
    name = "sync_test",
    srcs = ["main.rs"],
    crate_root = "main.rs",
    edition = "2024",
)
