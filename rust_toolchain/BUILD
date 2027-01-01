load(":defs.bzl", "RUST_RELEASES", "RUST_VERSION", "rust_sysroot")

_SELECT_MAP = {
    "@weld//platforms:linux_x86_64": "x86_64-unknown-linux-gnu",
    "@weld//platforms:linux_arm64": "aarch64-unknown-linux-gnu",
    "@weld//platforms:macos_arm64": "aarch64-apple-darwin",
    "@weld//platforms:macos_x86_64": "x86_64-apple-darwin",
    "@weld//platforms:windows_x86_64": "x86_64-pc-windows-msvc",
}

http_archive(
    name = "rustc_archive",
    sha256 = select({cfg: RUST_RELEASES[t]["rustc_sha256"] for cfg, t in _SELECT_MAP.items()}),
    size_bytes = select({cfg: RUST_RELEASES[t]["rustc_size_bytes"] for cfg, t in _SELECT_MAP.items()}),
    strip_prefix = select({cfg: "rustc-{v}-{t}/rustc".format(v = RUST_VERSION, t = t) for cfg, t in _SELECT_MAP.items()}),
    urls = select({cfg: [RUST_RELEASES[t]["rustc_url"]] for cfg, t in _SELECT_MAP.items()}),
)

http_archive(
    name = "std_archive",
    sha256 = select({cfg: RUST_RELEASES[t]["std_sha256"] for cfg, t in _SELECT_MAP.items()}),
    size_bytes = select({cfg: RUST_RELEASES[t]["std_size_bytes"] for cfg, t in _SELECT_MAP.items()}),
    strip_prefix = select({cfg: "rust-std-{v}-{t}/rust-std-{t}".format(v = RUST_VERSION, t = t) for cfg, t in _SELECT_MAP.items()}),
    urls = select({cfg: [RUST_RELEASES[t]["std_url"]] for cfg, t in _SELECT_MAP.items()}),
)

rust_sysroot(
    name = "sysroot",
    exe_suffix = select({
        "@weld//os:windows": ".exe",
        "DEFAULT": "",
    }),
    rustc_dir = ":rustc_archive",
    std_dir = ":std_archive",
    visibility = ["PUBLIC"],
)
