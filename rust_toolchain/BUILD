load("defs.weld", rt)

http_archive(
    name: "rustc_archive",
    url: select({
        "@weld//platforms:linux_x86_64": rt.RUST_RELEASES["x86_64-unknown-linux-gnu"].rustc_url,
        "@weld//platforms:linux_arm64": rt.RUST_RELEASES["aarch64-unknown-linux-gnu"].rustc_url,
        "@weld//platforms:macos_arm64": rt.RUST_RELEASES["aarch64-apple-darwin"].rustc_url,
        "@weld//platforms:macos_x86_64": rt.RUST_RELEASES["x86_64-apple-darwin"].rustc_url,
        "@weld//platforms:windows_x86_64": rt.RUST_RELEASES["x86_64-pc-windows-msvc"].rustc_url,
    }),
    sha256: select({
        "@weld//platforms:linux_x86_64": rt.RUST_RELEASES["x86_64-unknown-linux-gnu"].rustc_sha256,
        "@weld//platforms:linux_arm64": rt.RUST_RELEASES["aarch64-unknown-linux-gnu"].rustc_sha256,
        "@weld//platforms:macos_arm64": rt.RUST_RELEASES["aarch64-apple-darwin"].rustc_sha256,
        "@weld//platforms:macos_x86_64": rt.RUST_RELEASES["x86_64-apple-darwin"].rustc_sha256,
        "@weld//platforms:windows_x86_64": rt.RUST_RELEASES["x86_64-pc-windows-msvc"].rustc_sha256,
    }),
    size_bytes: select({
        "@weld//platforms:linux_x86_64": rt.RUST_RELEASES["x86_64-unknown-linux-gnu"].rustc_size_bytes,
        "@weld//platforms:linux_arm64": rt.RUST_RELEASES["aarch64-unknown-linux-gnu"].rustc_size_bytes,
        "@weld//platforms:macos_arm64": rt.RUST_RELEASES["aarch64-apple-darwin"].rustc_size_bytes,
        "@weld//platforms:macos_x86_64": rt.RUST_RELEASES["x86_64-apple-darwin"].rustc_size_bytes,
        "@weld//platforms:windows_x86_64": rt.RUST_RELEASES["x86_64-pc-windows-msvc"].rustc_size_bytes,
    }),
    strip_prefix: select({
        "@weld//platforms:linux_x86_64": "rustc-${rt.RUST_VERSION}-x86_64-unknown-linux-gnu/rustc",
        "@weld//platforms:linux_arm64": "rustc-${rt.RUST_VERSION}-aarch64-unknown-linux-gnu/rustc",
        "@weld//platforms:macos_arm64": "rustc-${rt.RUST_VERSION}-aarch64-apple-darwin/rustc",
        "@weld//platforms:macos_x86_64": "rustc-${rt.RUST_VERSION}-x86_64-apple-darwin/rustc",
        "@weld//platforms:windows_x86_64": "rustc-${rt.RUST_VERSION}-x86_64-pc-windows-msvc/rustc",
    }),
)

http_archive(
    name: "std_archive",
    url: select({
        "@weld//platforms:linux_x86_64": rt.RUST_RELEASES["x86_64-unknown-linux-gnu"].std_url,
        "@weld//platforms:linux_arm64": rt.RUST_RELEASES["aarch64-unknown-linux-gnu"].std_url,
        "@weld//platforms:macos_arm64": rt.RUST_RELEASES["aarch64-apple-darwin"].std_url,
        "@weld//platforms:macos_x86_64": rt.RUST_RELEASES["x86_64-apple-darwin"].std_url,
        "@weld//platforms:windows_x86_64": rt.RUST_RELEASES["x86_64-pc-windows-msvc"].std_url,
    }),
    sha256: select({
        "@weld//platforms:linux_x86_64": rt.RUST_RELEASES["x86_64-unknown-linux-gnu"].std_sha256,
        "@weld//platforms:linux_arm64": rt.RUST_RELEASES["aarch64-unknown-linux-gnu"].std_sha256,
        "@weld//platforms:macos_arm64": rt.RUST_RELEASES["aarch64-apple-darwin"].std_sha256,
        "@weld//platforms:macos_x86_64": rt.RUST_RELEASES["x86_64-apple-darwin"].std_sha256,
        "@weld//platforms:windows_x86_64": rt.RUST_RELEASES["x86_64-pc-windows-msvc"].std_sha256,
    }),
    size_bytes: select({
        "@weld//platforms:linux_x86_64": rt.RUST_RELEASES["x86_64-unknown-linux-gnu"].std_size_bytes,
        "@weld//platforms:linux_arm64": rt.RUST_RELEASES["aarch64-unknown-linux-gnu"].std_size_bytes,
        "@weld//platforms:macos_arm64": rt.RUST_RELEASES["aarch64-apple-darwin"].std_size_bytes,
        "@weld//platforms:macos_x86_64": rt.RUST_RELEASES["x86_64-apple-darwin"].std_size_bytes,
        "@weld//platforms:windows_x86_64": rt.RUST_RELEASES["x86_64-pc-windows-msvc"].std_size_bytes,
    }),
    strip_prefix: select({
        "@weld//platforms:linux_x86_64": "rust-std-${rt.RUST_VERSION}-x86_64-unknown-linux-gnu/rust-std-x86_64-unknown-linux-gnu",
        "@weld//platforms:linux_arm64": "rust-std-${rt.RUST_VERSION}-aarch64-unknown-linux-gnu/rust-std-aarch64-unknown-linux-gnu",
        "@weld//platforms:macos_arm64": "rust-std-${rt.RUST_VERSION}-aarch64-apple-darwin/rust-std-aarch64-apple-darwin",
        "@weld//platforms:macos_x86_64": "rust-std-${rt.RUST_VERSION}-x86_64-apple-darwin/rust-std-x86_64-apple-darwin",
        "@weld//platforms:windows_x86_64": "rust-std-${rt.RUST_VERSION}-x86_64-pc-windows-msvc/rust-std-x86_64-pc-windows-msvc",
    }),
)

rt.rust_sysroot(
    name: "sysroot",
    rustc_dir: ":rustc_archive",
    std_dir: ":std_archive",
    exe_suffix: select({
        "@weld//os:windows": ".exe",
        "DEFAULT": "",
    }),
    visibility: ["PUBLIC"],
)
