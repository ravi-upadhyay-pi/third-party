# third-party

Shared third-party dependencies for Buck2 and Bazel, with no checked-in npm packages or vendored Rust crate sources.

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

## Rust crates (Buck2)

Rust crates under `rust/` are managed with Meta's `reindeer` in `vendor = false` (`http_archive`) mode. The root `BUCK` file exports shared system toolchains (`rust`, `cxx`, `python_bootstrap`, `genrule`, `test`, `remote_test_execution`), so downstream workspaces can set `toolchains = third_party` under `[cell_aliases]` without defining a `toolchains/` package.

### Using crates

```starlark
rust_library(
    name = "my_lib",
    srcs = ["lib.rs"],
    deps = [
        "third_party//rust:anyhow",
        "third_party//rust:serde",
    ],
)
```

### Adding or updating Rust crates

Edit `rust/Cargo.toml`, then run from `rust/`:

```sh
reindeer buckify
```

This updates `rust/Cargo.lock` and regenerates `rust/BUCK`. If a newly added crate includes a `build.rs`, add `rust/fixups/<crate>/fixups.toml` with `buildscript.run = true` or `buildscript.run = false` before re-running `reindeer buckify`.
