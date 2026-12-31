"""Rules for a hermetic Rust 1.101.0 sysroot assembled from official rustc and rust-std archives."""

RUST_VERSION = "1.101.0"

# Official Rust 1.101.0 release archives from https://static.rust-lang.org/dist/channel-rust-1.101.0.toml.
RUST_RELEASES = {
    "x86_64-unknown-linux-gnu": {
        "rustc_url": "https://static.rust-lang.org/dist/2026-12-24/rustc-1.101.0-x86_64-unknown-linux-gnu.tar.xz",
        "rustc_sha256": "e4b015cbd2cc8abd44ab79e97f813e9f6053069ef1cb3093829d2f25e1a6baed",
        "rustc_size_bytes": 84501412,
        "std_url": "https://static.rust-lang.org/dist/2026-12-24/rust-std-1.101.0-x86_64-unknown-linux-gnu.tar.xz",
        "std_sha256": "6114df92459b012144a6cdefd7779549344a115cb145d55541a51cba7719b3b4",
        "std_size_bytes": 31844388,
    },
    "aarch64-unknown-linux-gnu": {
        "rustc_url": "https://static.rust-lang.org/dist/2026-12-24/rustc-1.101.0-aarch64-unknown-linux-gnu.tar.xz",
        "rustc_sha256": "accc191a7172350b5e14938f3469e56eabd61be07633546dbd7d8191d226a16a",
        "rustc_size_bytes": 69702612,
        "std_url": "https://static.rust-lang.org/dist/2026-12-24/rust-std-1.101.0-aarch64-unknown-linux-gnu.tar.xz",
        "std_sha256": "dab6c2ead08407a4c2ab2b28939811caa30d52d5119ef514f38cbef621748926",
        "std_size_bytes": 32110944,
    },
    "aarch64-apple-darwin": {
        "rustc_url": "https://static.rust-lang.org/dist/2026-12-24/rustc-1.101.0-aarch64-apple-darwin.tar.xz",
        "rustc_sha256": "363255fc6383e76914f449499d3262fffa7cedbd1f3141f43a042656372ed1f4",
        "rustc_size_bytes": 51290368,
        "std_url": "https://static.rust-lang.org/dist/2026-12-24/rust-std-1.101.0-aarch64-apple-darwin.tar.xz",
        "std_sha256": "7122678529507c84881fe191fa2be6d28014b9cbf73723853d161680bffe2b0d",
        "std_size_bytes": 31103460,
    },
    "x86_64-apple-darwin": {
        "rustc_url": "https://static.rust-lang.org/dist/2026-12-24/rustc-1.101.0-x86_64-apple-darwin.tar.xz",
        "rustc_sha256": "d61902508b0d27d80202540b96326879125dbb2c64c87094f095b471d6084f13",
        "rustc_size_bytes": 61116088,
        "std_url": "https://static.rust-lang.org/dist/2026-12-24/rust-std-1.101.0-x86_64-apple-darwin.tar.xz",
        "std_sha256": "7ba6198488cbb87776cabcb0b711f885a2f3e7fa8ec33b121c48f52c880a01f3",
        "std_size_bytes": 30928796,
    },
}

def _rust_sysroot_impl(ctx):
    """Merges unpacked `rustc` and `rust-std` directories via `ctx.actions.merged_dir`."""
    merged = ctx.actions.merged_dir("sysroot", [
        ctx.attrs.rustc_dir[DefaultInfo].default_output,
        ctx.attrs.std_dir[DefaultInfo].default_output,
    ])
    rustc = merged.project("bin/rustc")
    rustdoc = merged.project("bin/rustdoc")
    return [
        DefaultInfo(
            default_output = merged,
            sub_targets = {
                "rustc": [DefaultInfo(default_output = rustc)],
                "rustdoc": [DefaultInfo(default_output = rustdoc)],
            },
        ),
        RunInfo(args = cmd_args(rustc, hidden = [merged])),
    ]

rust_sysroot = rule(
    doc = "Assembles a merged Rust compiler and standard-library sysroot directory.",
    impl = _rust_sysroot_impl,
    attrs = {
        "rustc_dir": attrs.dep(providers = [DefaultInfo]),
        "std_dir": attrs.dep(providers = [DefaultInfo]),
    },
)
