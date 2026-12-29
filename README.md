# third-party

Shared Buck2 and Bazel third-party dependencies, including a `rolldown-npm` package store (with no checked-in JavaScript), shared Buck2 toolchains, hermetic native tools, and upstream `.proto` files.

## npm packages

### Using packages

**Buck2:**

```starlark
rolldown_lib(
    name = "app",
    srcs = ["app.tsx"],
    deps = ["third_party//npm/solid-js:solid-js"],
)
```

**Bazel:**

```starlark
rolldown_lib(
    name = "app",
    srcs = ["app.tsx"],
    deps = ["@third_party//npm/solid-js:solid-js"],
)
```

### Adding or updating npm packages

Run `rolldown-npm` from the repository root:

```sh
rolldown-npm add <package> --dir npm
```

This updates `npm/tarballs.json` and regenerates both `BUCK` and `BUILD.bazel` targets.

## Hermetic tools & toolchains (Buck2)

The root `BUCK` file exports shared Buck2 toolchains — including a hermetic Rust 1.101.0 toolchain (`//:rust`, backed by `//rust_toolchain:sysroot`) alongside system `cxx`, `python_bootstrap`, `genrule`, `test`, and `remote_test_execution` toolchains — so downstream workspaces can set `toolchains = third_party` under `[cell_aliases]` without defining a `toolchains/` package or installing host `rustup`.

- `//rust_toolchain:sysroot` / `//:rust` — pinned Rust 1.101.0 `rustc` and `rust-std` sysroot selected for the host platform (`linux-x86_64`, `linux-aarch64`, `macos-aarch64`, `macos-x86_64`). Because `//rust_toolchain:sysroot` merges the unpacked `rustc` and `rust-std` archives using a Blood helper (`//rust_toolchain:merge_sysroot`), downstream workspaces setting `toolchains = third_party` (or consuming `//:rust` / `//rust_toolchain:sysroot`) also need the `rules_blood` cell (with `target_platform_detector_spec`) and Clang 16+.
- `//node:node` — pinned Node.js v24.24.0 LTS standalone `node` binary selected for the host platform, exposing both `DefaultInfo` (for build actions and plugin inputs) and `RunInfo` (for `exec_dep` toolchains and `buck2 run`). Consuming `//node:node` directly has no `rules_blood` dependency. Standalone tests in this repository use `@rules_blood` (`7a15d2b0ffe7b8c1379d89d8aeb3b05ec63ec0fd`) and require Clang 16+ on the host (overridable via `[blood] cc`).
- `//zig:zig` — pinned Zig release archive selected for the host platform (`linux-x86_64`, `linux-aarch64`, `macos-aarch64`, `macos-x86_64`).
- `//zig:wasm_ld` — executable `wasm-ld` wrapper delegating to Zig's bundled LLD WebAssembly linker (`zig wasm-ld`), suitable for Buck2 rules and `.buckconfig` overrides such as `[blood] wasm_ld = third_party//zig:wasm_ld`.

## Protocol buffer schemas (Buck2)

Unmodified upstream `.proto` files, with one `proto_library` target per file:

- `//protobuf` — well-known types under `google/protobuf/`.
- `//googleapis` — Google API annotations, `ByteStream`, long-running operations, and RPC status.
- `//remote_apis` — Remote Execution API v2 and its `semver` dependency.

These targets use the [`rules-proto`](https://github.com/ravi-upadhyay-pi/rules-proto) rules, so a downstream workspace also needs `rules_proto` and [`rules_blood`](https://github.com/ravi-upadhyay-pi/rules-blood) cells in its `.buckconfig`. Building them requires Clang 16 or newer.

```starlark
load("@rules_proto//proto:defs.bzl", "proto_library")

proto_library(
    name = "cache_proto",
    srcs = ["cache.proto"],
    deps = ["third_party//remote_apis:remote_execution"],
)
```

## Rust crates (Buck2)

Rust crates under `rust/` are stored as per-crate/version packages (`rust/<pkg>/<ver>/BUCK`) generated from `rust/crates.toml`. Library targets are `PUBLIC`, and no `Cargo.toml`, `Cargo.lock`, `reindeer.toml`, `fixups/`, or crate sources are checked into git.

### Using crates

```starlark
rust_library(
    name = "my_lib",
    srcs = ["lib.rs"],
    deps = [
        "third_party//rust/anyhow/1.0.105:anyhow",
        "third_party//rust/serde/1.0.230:serde",
    ],
)
```

### Adding, updating, or removing Rust crates

Requires `cargo` and `reindeer` on `PATH`. Run from the repository root:

```sh
# Regenerate rust/<pkg>/<ver>/BUCK from rust/crates.toml:
buck2 run //rust/sync:sync

# Add or update a crate (optional --no-default-features, --features a,b):
buck2 run //rust/sync:sync -- add <name> <version>

# Remove a crate and prune unused packages:
buck2 run //rust/sync:sync -- remove <name>
```

`//rust/sync:sync` synthesizes a temporary Cargo and `reindeer` workspace in the system temporary directory, runs `reindeer buckify` there (generating `buildscript.run` fixups for any build scripts it reports), splits the generated rules into `rust/<pkg>/<ver>/BUCK`, prunes stale version directories, and rewrites `rust/crates.toml` cleanly sorted.
