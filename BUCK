# Shared toolchains exported so downstream workspaces can alias `toolchains = third_party`
# instead of defining their own toolchains package.
load("@prelude//tests:test_toolchain.bzl", "noop_test_toolchain")
load("@prelude//toolchains:cxx.bzl", "system_cxx_toolchain")
load("@prelude//toolchains:genrule.bzl", "system_genrule_toolchain")
load("@prelude//toolchains:python.bzl", "system_python_bootstrap_toolchain")
load("@prelude//toolchains:remote_test_execution.bzl", "remote_test_execution_toolchain")
load("//rust_toolchain:defs.bzl", "hermetic_rust_toolchain")

# Use the pinned hermetic Rust 1.101.0 distribution instead of a host-installed `rustc`.
# Disable nightly_features so Buck2 invokes stable rustc once per crate instead of pipelining
# with RUSTC_BOOTSTRAP=1 and -Zno-codegen (which breaks crates with non-deterministic proc-macro
# expansion such as ts-rs).
hermetic_rust_toolchain(
    name = "rust",
    default_edition = "2024",
    dist = "//rust_toolchain:sysroot",
    nightly_features = False,
    # Optimize Rust tools (rolldown, tsrs) at runtime and strip debug info so
    # cached .rlib/.rmeta artifacts stay 3x-5x smaller.
    rustc_flags = ["-Copt-level=2", "-Cdebuginfo=0"],
    visibility = ["PUBLIC"],
)

# Prelude's buildscript shim executes C tools with os.execl (no PATH lookup), so
# Unix tool paths must be absolute. On Linux, prelude appends -fuse-ld=lld when
# linker != "g++", so override with -fuse-ld=bfd to use the standard system ld.
system_cxx_toolchain(
    name = "cxx",
    archiver = select({
        "DEFAULT": None,
        "prelude//os:linux": "/usr/bin/ar",
        "prelude//os:macos": "/usr/bin/ar",
    }),
    compiler = select({
        "DEFAULT": None,
        "prelude//os:linux": "/usr/bin/gcc",
        "prelude//os:macos": "/usr/bin/clang",
    }),
    compiler_type = select({
        "DEFAULT": None,
        "prelude//os:linux": "gcc",
        "prelude//os:macos": "clang",
    }),
    cxx_compiler = select({
        "DEFAULT": None,
        "prelude//os:linux": "/usr/bin/g++",
        "prelude//os:macos": "/usr/bin/clang++",
    }),
    link_flags = select({
        "DEFAULT": [],
        "prelude//os:linux": ["-fuse-ld=bfd"],
    }),
    linker = select({
        "DEFAULT": None,
        "prelude//os:linux": "/usr/bin/g++",
        "prelude//os:macos": "/usr/bin/clang++",
    }),
    visibility = ["PUBLIC"],
)

# Required by prelude's internal Python helper scripts (such as Rust buildscript wrappers).
system_python_bootstrap_toolchain(
    name = "python_bootstrap",
    visibility = ["PUBLIC"],
)

# Provides the host shell environment used by genrules and crate build scripts.
system_genrule_toolchain(
    name = "genrule",
    visibility = ["PUBLIC"],
)

# Satisfies prelude's test-runner toolchain dependency for local `buck2 test` runs without
# requiring an external test orchestrator binary.
noop_test_toolchain(
    name = "test",
    visibility = ["PUBLIC"],
)

# Required by prelude's test rules to declare execution metadata even when tests run locally.
remote_test_execution_toolchain(
    name = "remote_test_execution",
    visibility = ["PUBLIC"],
)
