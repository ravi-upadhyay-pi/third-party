load("defs.weld", node)

http_archive(
    name: "node_archive",
    url: select({
        "@weld//platforms:linux_x86_64": node.NODE_RELEASES["linux-x86_64"].url,
        "@weld//platforms:linux_arm64": node.NODE_RELEASES["linux-aarch64"].url,
        "@weld//platforms:macos_arm64": node.NODE_RELEASES["macos-aarch64"].url,
        "@weld//platforms:macos_x86_64": node.NODE_RELEASES["macos-x86_64"].url,
    }),
    sha256: select({
        "@weld//platforms:linux_x86_64": node.NODE_RELEASES["linux-x86_64"].sha256,
        "@weld//platforms:linux_arm64": node.NODE_RELEASES["linux-aarch64"].sha256,
        "@weld//platforms:macos_arm64": node.NODE_RELEASES["macos-aarch64"].sha256,
        "@weld//platforms:macos_x86_64": node.NODE_RELEASES["macos-x86_64"].sha256,
    }),
    size_bytes: select({
        "@weld//platforms:linux_x86_64": node.NODE_RELEASES["linux-x86_64"].size_bytes,
        "@weld//platforms:linux_arm64": node.NODE_RELEASES["linux-aarch64"].size_bytes,
        "@weld//platforms:macos_arm64": node.NODE_RELEASES["macos-aarch64"].size_bytes,
        "@weld//platforms:macos_x86_64": node.NODE_RELEASES["macos-x86_64"].size_bytes,
    }),
    strip_prefix: select({
        "@weld//platforms:linux_x86_64": node.NODE_RELEASES["linux-x86_64"].strip_prefix,
        "@weld//platforms:linux_arm64": node.NODE_RELEASES["linux-aarch64"].strip_prefix,
        "@weld//platforms:macos_arm64": node.NODE_RELEASES["macos-aarch64"].strip_prefix,
        "@weld//platforms:macos_x86_64": node.NODE_RELEASES["macos-x86_64"].strip_prefix,
    }),
    sub_targets: { node: "bin/node" },
)

node.node_binary(
    name: "node",
    binary: ":node_archive[node]",
    visibility: ["PUBLIC"],
)
