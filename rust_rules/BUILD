load(":defs.bzl", "rust_test")

export_file(
    name = "rust_driver.rs",
    src = "rust_driver.rs",
    visibility = ["PUBLIC"],
)

filegroup(
    name = "rules",
    srcs = [
        "cargo.bzl",
        "defs.bzl",
        "toolchain.bzl",
    ],
    visibility = ["PUBLIC"],
)

rust_test(
    name = "rust_driver_tests",
    srcs = [
        "rust_driver.rs",
        "rust_driver_tests.rs",
    ],
    crate_root = "rust_driver_tests.rs",
    edition = "2024",
    env = {
        "WELD_RUST_DRIVER": "$(location //:rust)",
        "WELD_RUSTC_SYSROOT": "$(location //rust_toolchain:sysroot)",
    },
)
