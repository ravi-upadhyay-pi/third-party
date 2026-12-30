"""Rules for a hermetic Rust 1.101.0 toolchain assembled from official rustc and rust-std archives."""

load("@prelude//rust:rust_toolchain.bzl", "PanicRuntime", "RustToolchainInfo")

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

HermeticRustDistInfo = provider(
    doc = "Merged Rust sysroot directory and runnable compiler tools (`rustc`, `rustdoc`).",
    fields = [
        "rustc",
        "rustdoc",
        "sysroot",
        "triple",
    ],
)

def _rust_sysroot_impl(ctx):
    """Merges unpacked `rustc` and `rust-std` directories into one self-contained sysroot.

    Co-locating `bin/rustc`, `lib/librustc_driver*`, and `lib/rustlib/<triple>/lib/` under a single
    root lets `rustc` locate its own dynamic libraries and standard library automatically in both
    regular compilations and `cargo_buildscript` shims without requiring host `rustup`.
    """
    rustc_dir = ctx.attrs.rustc_dir[DefaultInfo].default_outputs[0]
    std_dir = ctx.attrs.std_dir[DefaultInfo].default_outputs[0]
    triple = ctx.attrs.triple
    sysroot = ctx.actions.declare_output("sysroot", dir = True)
    # Omit `share/` docs/manpages while preserving `bin/`, `lib/`, and `libexec/` so the cached
    # sysroot stays compact.
    ctx.actions.run(
        cmd_args(
            ctx.attrs._merge_tool[RunInfo],
            rustc_dir,
            std_dir,
            sysroot.as_output(),
        ),
        category = "rust_sysroot_merge",
    )
    rustc = RunInfo(args = cmd_args(sysroot.project("bin/rustc"), hidden = [sysroot]))
    rustdoc = RunInfo(args = cmd_args(sysroot.project("bin/rustdoc"), hidden = [sysroot]))
    return [
        DefaultInfo(default_output = sysroot),
        rustc,
        HermeticRustDistInfo(
            rustc = rustc,
            rustdoc = rustdoc,
            sysroot = sysroot,
            triple = triple,
        ),
    ]

rust_sysroot = rule(
    doc = "Assembles a merged Rust compiler and standard-library sysroot directory.",
    impl = _rust_sysroot_impl,
    attrs = {
        "rustc_dir": attrs.dep(providers = [DefaultInfo]),
        "std_dir": attrs.dep(providers = [DefaultInfo]),
        "triple": attrs.string(),
        "_merge_tool": attrs.exec_dep(default = "//rust_toolchain:merge_sysroot", providers = [RunInfo]),
    },
)

def _hermetic_rust_toolchain_impl(ctx):
    """Provides `RustToolchainInfo` backed by the merged hermetic `rust_sysroot` distribution."""
    dist = ctx.attrs.dist[HermeticRustDistInfo]
    return [
        DefaultInfo(),
        RustToolchainInfo(
            allow_lints = ctx.attrs.allow_lints,
            # Prelude's `_clippy_wrapper` requires a non-None `RunInfo` during analysis even when clippy is unused.
            clippy_driver = RunInfo(args = ["clippy-driver"]),
            clippy_toml = ctx.attrs.clippy_toml[DefaultInfo].default_outputs[0] if ctx.attrs.clippy_toml else None,
            compiler = dist.rustc,
            default_edition = ctx.attrs.default_edition,
            deny_lints = ctx.attrs.deny_lints,
            doctests = ctx.attrs.doctests,
            nightly_features = ctx.attrs.nightly_features,
            panic_runtime = PanicRuntime("unwind"),
            report_unused_deps = ctx.attrs.report_unused_deps,
            rustc_binary_flags = ctx.attrs.rustc_binary_flags,
            rustc_flags = ctx.attrs.rustc_flags,
            rustc_target_triple = dist.triple,
            rustc_test_flags = ctx.attrs.rustc_test_flags,
            rustdoc = dist.rustdoc,
            rustdoc_flags = ctx.attrs.rustdoc_flags,
            warn_lints = ctx.attrs.warn_lints,
        ),
    ]

hermetic_rust_toolchain = rule(
    doc = "Declares a Buck2 Rust toolchain using a hermetic `rust_sysroot` distribution.",
    impl = _hermetic_rust_toolchain_impl,
    attrs = {
        "allow_lints": attrs.list(attrs.string(), default = []),
        "clippy_toml": attrs.option(attrs.dep(providers = [DefaultInfo]), default = None),
        "default_edition": attrs.option(attrs.string(), default = None),
        "deny_lints": attrs.list(attrs.string(), default = []),
        "dist": attrs.exec_dep(providers = [HermeticRustDistInfo]),
        "doctests": attrs.bool(default = False),
        "nightly_features": attrs.bool(default = False),
        "report_unused_deps": attrs.bool(default = False),
        "rustc_binary_flags": attrs.list(attrs.arg(), default = []),
        "rustc_flags": attrs.list(attrs.arg(), default = []),
        "rustc_test_flags": attrs.list(attrs.arg(), default = []),
        "rustdoc_flags": attrs.list(attrs.arg(), default = []),
        "warn_lints": attrs.list(attrs.string(), default = []),
    },
    is_toolchain_rule = True,
)
