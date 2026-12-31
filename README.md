# third-party

Shared Weld third-party Rust crates, Rust rules, shared toolchains, and hermetic native tools.

## Hermetic tools & toolchains

The root `BUILD` file defines and `WELD` registers shared Weld toolchains — a hermetic Rust 1.101.0 toolchain (`//:rust`, backed by `//rust_toolchain:sysroot`) and a system C/C++ toolchain (`//:cxx`).

- `//rust_rules:rules` / `//rust_rules:rust_driver.rs` — Weld Starlark rules (`rust_library`, `rust_proc_macro`, `rust_binary`, `rust_test`, `buildscript_run`, `cargo`) and the standalone Rust build/build-script driver (with `ARG_MAX` `@response_file` spill for large invocations).
- `//rust_toolchain:sysroot` / `//:rust` — pinned Rust 1.101.0 `rustc` and `rust-std` sysroot selected for the host platform (`@weld//platforms:{linux_x86_64,linux_arm64,macos_arm64,macos_x86_64}`) and merged directly with `ctx.actions.merged_dir` (zero `rules_blood` or Clang dependency).
- `//node:node` — pinned Node.js v24.24.0 LTS standalone `node` binary selected for the host platform, exposing both `DefaultInfo` and `RunInfo`.
- `//zig:zig` — pinned Zig 0.17.1 release binary selected for the host platform.
- `//zig:wasm_ld` — `DefaultInfo` plus `RunInfo` exposing a standalone native `wasm-ld` binary compiled hermetically via `zig cc` that invokes its sibling `zig wasm-ld` with no generated shell wrapper.

Standalone smoke tests in `//tests/node_smoke/...`, `//tests/zig_smoke/...`, and `//tests/smoke_helpers/...` use `//rust_rules:defs.bzl`, keeping `third-party` free of external repository dependencies.

## Rust crates

Rust crates under `rust/` are stored as per-crate/version packages (`rust/<pkg>/<ver>/BUILD`) generated from `rust/crates.toml`. Library targets are `PUBLIC`, and no `Cargo.toml`, `Cargo.lock`, `reindeer.toml`, `fixups/`, or crate sources are checked into git.

### Using crates

```starlark
load("@third_party//rust_rules:defs.bzl", "rust_library")

rust_library(
    name = "my_lib",
    srcs = ["lib.rs"],
    deps = [
        "@third_party//rust/anyhow/1.0.105:anyhow",
        "@third_party//rust/serde/1.0.230:serde",
    ],
)
```

### Adding, updating, or removing Rust crates

Requires `cargo` and `reindeer` on `PATH`. Run from the repository root:

```text
# Regenerate rust/<pkg>/<ver>/BUILD from rust/crates.toml:
weld run //rust/sync:sync

# Add or update a crate (optional --no-default-features, --features a,b):
weld run //rust/sync:sync -- add <name> <version>

# Remove a crate and prune unused packages:
weld run //rust/sync:sync -- remove <name>
```

`//rust/sync:sync` synthesizes a temporary Cargo and `reindeer` workspace in the system temporary directory, runs `reindeer buckify` there (generating `buildscript.run` fixups for any build scripts it reports), splits the generated rules into `rust/<pkg>/<ver>/BUILD`, prunes stale version directories, and rewrites `rust/crates.toml` cleanly sorted. Crates keep the versions that already have a directory unless `rust/crates.toml` requires others; to update one, add it with the new version, or delete its directory before syncing.

Crates that are needed on only one operating system are marked with `target_compatible_with` (`@weld//os:linux` or `@weld//os:macos`), so `weld build //...` skips them elsewhere. Crates listed in `rust/crates.toml` are available everywhere.

## Verification

```text
weld build //...
weld test //...
```
