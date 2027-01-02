load("defs.weld", zig)

http_file(
    name: "zig_tarball",
    url: select({
        "@weld//platforms:linux_x86_64": zig.ZIG_RELEASES["linux-x86_64"].url,
        "@weld//platforms:linux_arm64": zig.ZIG_RELEASES["linux-aarch64"].url,
        "@weld//platforms:macos_arm64": zig.ZIG_RELEASES["macos-aarch64"].url,
        "@weld//platforms:macos_x86_64": zig.ZIG_RELEASES["macos-x86_64"].url,
    }),
    sha256: select({
        "@weld//platforms:linux_x86_64": zig.ZIG_RELEASES["linux-x86_64"].sha256,
        "@weld//platforms:linux_arm64": zig.ZIG_RELEASES["linux-aarch64"].sha256,
        "@weld//platforms:macos_arm64": zig.ZIG_RELEASES["macos-aarch64"].sha256,
        "@weld//platforms:macos_x86_64": zig.ZIG_RELEASES["macos-x86_64"].sha256,
    }),
    size_bytes: select({
        "@weld//platforms:linux_x86_64": zig.ZIG_RELEASES["linux-x86_64"].size_bytes,
        "@weld//platforms:linux_arm64": zig.ZIG_RELEASES["linux-aarch64"].size_bytes,
        "@weld//platforms:macos_arm64": zig.ZIG_RELEASES["macos-aarch64"].size_bytes,
        "@weld//platforms:macos_x86_64": zig.ZIG_RELEASES["macos-x86_64"].size_bytes,
    }),
)

zig.tar_xz_archive(
    name: "zig_archive",
    archive: ":zig_tarball",
)

zig.zig_binary(
    name: "zig",
    binary: ":zig_archive[zig]",
    visibility: ["PUBLIC"],
)

zig.zig_wasm_ld(
    name: "wasm_ld",
    archive: ":zig_archive",
    cc_flags: select({
        "@weld//os:linux": ["-static"],
        "DEFAULT": [],
    }),
    src: "wasm_ld.c",
    zig: ":zig_archive[zig]",
    visibility: ["PUBLIC"],
)
