# third-party

Shared Buck2 and Bazel third-party dependencies, including a `rolldown-npm` package store (with no checked-in JavaScript) and hermetic native tools.

## Using packages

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

## Hermetic tools

- `//zig:zig` — pinned Zig release archive selected for the host platform (`linux-x86_64`, `linux-aarch64`, `macos-aarch64`, `macos-x86_64`).
- `//zig:wasm_ld` — executable `wasm-ld` wrapper delegating to Zig's bundled LLD WebAssembly linker (`zig wasm-ld`), suitable for Buck2 rules and `.buckconfig` overrides such as `[blood] wasm_ld = third_party//zig:wasm_ld`.

## Adding or updating packages

Run `rolldown-npm` from the repository root:

```sh
rolldown-npm add <package> --dir npm
```

This updates `npm/tarballs.json` and regenerates both `BUCK` and `BUILD.bazel` targets.
