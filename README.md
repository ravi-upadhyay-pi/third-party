# third-party

Shared Buck2 and Bazel third-party dependencies, including a `rolldown-npm` package store (with no checked-in JavaScript), shared Buck2 toolchains, and hermetic native tools.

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

- `//rust_toolchain:sysroot` / `//:rust` — pinned Rust 1.101.0 `rustc` and `rust-std` sysroot selected for the host platform (`linux-x86_64`, `linux-aarch64`, `macos-aarch64`, `macos-x86_64`).
- `//zig:zig` — pinned Zig release archive selected for the host platform (`linux-x86_64`, `linux-aarch64`, `macos-aarch64`, `macos-x86_64`).
- `//zig:wasm_ld` — executable `wasm-ld` wrapper delegating to Zig's bundled LLD WebAssembly linker (`zig wasm-ld`), suitable for Buck2 rules and `.buckconfig` overrides such as `[blood] wasm_ld = third_party//zig:wasm_ld`.
