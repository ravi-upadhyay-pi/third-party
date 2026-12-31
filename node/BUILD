load(":defs.bzl", "NODE_RELEASES", "node_binary")

_SELECT_MAP = {
    "@weld//platforms:linux_x86_64": "linux-x86_64",
    "@weld//platforms:linux_arm64": "linux-aarch64",
    "@weld//platforms:macos_arm64": "macos-aarch64",
    "@weld//platforms:macos_x86_64": "macos-x86_64",
}

http_archive(
    name = "node_archive",
    sha256 = select({cfg: NODE_RELEASES[plat]["sha256"] for cfg, plat in _SELECT_MAP.items()}),
    size_bytes = select({cfg: NODE_RELEASES[plat]["size_bytes"] for cfg, plat in _SELECT_MAP.items()}),
    strip_prefix = select({cfg: NODE_RELEASES[plat]["strip_prefix"] for cfg, plat in _SELECT_MAP.items()}),
    sub_targets = ["bin/node"],
    urls = select({cfg: [NODE_RELEASES[plat]["url"]] for cfg, plat in _SELECT_MAP.items()}),
)

node_binary(
    name = "node",
    binary = ":node_archive[bin/node]",
    visibility = ["PUBLIC"],
)
