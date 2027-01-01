# Shared toolchains registered for this repository and downstream Weld workspaces.
load("//rust_rules:toolchain.bzl", "cxx_toolchain", "rust_toolchain")

# Pinned hermetic Rust 1.101.0 toolchain compiled with rust_driver.rs once per platform.
rust_toolchain(
    name = "rust",
    default_edition = "2024",
    driver_src = "//rust_rules:rust_driver.rs",
    env = select({
        "@weld//os:windows": {"PATH": "C:\\Windows\\System32;C:\\Windows;C:\\Windows\\System32\\Wbem;C:\\Program Files\\Git\\cmd"},
        "DEFAULT": {"PATH": "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"},
    }),
    link_flags = select({
        "DEFAULT": [],
        "@weld//os:linux": ["-fuse-ld=bfd"],
    }),
    linker = select({
        "DEFAULT": None,
        "@weld//os:linux": "/usr/bin/g++",
        "@weld//os:macos": "/usr/bin/clang++",
    }),
    rustc = "//rust_toolchain:sysroot[rustc]",
    sysroot = "//rust_toolchain:sysroot",
    target = select({
        "DEFAULT": None,
        "@weld//platforms:linux_x86_64": "x86_64-unknown-linux-gnu",
        "@weld//platforms:linux_arm64": "aarch64-unknown-linux-gnu",
        "@weld//platforms:macos_x86_64": "x86_64-apple-darwin",
        "@weld//platforms:macos_arm64": "aarch64-apple-darwin",
        "@weld//platforms:windows_x86_64": "x86_64-pc-windows-msvc",
    }),
    visibility = ["PUBLIC"],
)

# System C/C++ compiler, archiver, and linker paths for Cargo build scripts and linking.
cxx_toolchain(
    name = "cxx",
    ar = select({
        "DEFAULT": None,
        "@weld//os:linux": "/usr/bin/ar",
        "@weld//os:macos": "/usr/bin/ar",
    }),
    cc = select({
        "DEFAULT": None,
        "@weld//os:linux": "/usr/bin/gcc",
        "@weld//os:macos": "/usr/bin/clang",
    }),
    cxx = select({
        "DEFAULT": None,
        "@weld//os:linux": "/usr/bin/g++",
        "@weld//os:macos": "/usr/bin/clang++",
    }),
    link_flags = select({
        "DEFAULT": [],
        "@weld//os:linux": ["-fuse-ld=bfd"],
    }),
    linker = select({
        "DEFAULT": None,
        "@weld//os:linux": "/usr/bin/g++",
        "@weld//os:macos": "/usr/bin/clang++",
    }),
    visibility = ["PUBLIC"],
)
