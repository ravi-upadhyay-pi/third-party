load("@weld_rules//rules/rust:defs.weld", rust)

export_file(
    name: "rust_driver.rs",
    src: "rust_driver.rs",
    visibility: ["PUBLIC"],
)

rust.test(
    name: "rust_driver_tests",
    root: "rust_driver_tests.rs",
    srcs: ["rust_driver.rs"],
    edition: "2024",
    data: ["//:rust", "//rust_toolchain:sysroot"],
    runtime: ["gcc"],
    test_env: {
        PATH: "/usr/bin:/bin",
        WELD_RUST_DRIVER: "$(location //:rust)",
        WELD_RUSTC_SYSROOT: "$(location //rust_toolchain:sysroot)",
    },
)
