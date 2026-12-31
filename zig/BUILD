load(":defs.bzl", "ZIG_RELEASES", "zig_binary", "zig_wasm_ld")

_SELECT_MAP = {
    "@weld//platforms:linux_x86_64": "linux-x86_64",
    "@weld//platforms:linux_arm64": "linux-aarch64",
    "@weld//platforms:macos_arm64": "macos-aarch64",
    "@weld//platforms:macos_x86_64": "macos-x86_64",
}

http_archive(
    name = "zig_archive",
    sha256 = select({cfg: ZIG_RELEASES[plat]["sha256"] for cfg, plat in _SELECT_MAP.items()}),
    size_bytes = select({cfg: ZIG_RELEASES[plat]["size_bytes"] for cfg, plat in _SELECT_MAP.items()}),
    strip_prefix = select({cfg: ZIG_RELEASES[plat]["strip_prefix"] for cfg, plat in _SELECT_MAP.items()}),
    sub_targets = ["zig"],
    urls = select({cfg: [ZIG_RELEASES[plat]["url"]] for cfg, plat in _SELECT_MAP.items()}),
)

zig_binary(
    name = "zig",
    binary = ":zig_archive[zig]",
    visibility = ["PUBLIC"],
)

zig_wasm_ld(
    name = "wasm_ld",
    archive = ":zig_archive",
    src = "wasm_ld.c",
    zig = ":zig_archive[zig]",
    visibility = ["PUBLIC"],
)
