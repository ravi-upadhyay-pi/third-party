# third-party

Shared Buck2 and Bazel third-party dependencies managed as a `rolldown-npm` store, with no checked-in JavaScript.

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

## Adding or updating packages

Run `rolldown-npm` from the repository root:

```sh
rolldown-npm add <package> --dir npm
```

This updates `npm/tarballs.json` and regenerates both `BUCK` and `BUILD.bazel` targets.
