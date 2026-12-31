"""Rules for packaging the Zig toolchain and its bundled `wasm-ld` linker."""

ZIG_VERSION = "0.17.1"

# Official release tarballs from https://ziglang.org/download/index.json.
ZIG_RELEASES = {
    "linux-x86_64": {
        "url": "https://ziglang.org/download/{v}/zig-x86_64-linux-{v}.tar.xz".format(v = ZIG_VERSION),
        "sha256": "3581863e3cbcfd0fce0efc682ce7e9e93da96668a977791d356a26d2a7e9b17a",
        "size_bytes": 57411036,
        "strip_prefix": "zig-x86_64-linux-" + ZIG_VERSION,
    },
    "linux-aarch64": {
        "url": "https://ziglang.org/download/{v}/zig-aarch64-linux-{v}.tar.xz".format(v = ZIG_VERSION),
        "sha256": "a1546d5646eb184437918d6635ca6b762a0e889eac09cef720ee7a1ed3fe7795",
        "size_bytes": 52977364,
        "strip_prefix": "zig-aarch64-linux-" + ZIG_VERSION,
    },
    "macos-aarch64": {
        "url": "https://ziglang.org/download/{v}/zig-aarch64-macos-{v}.tar.xz".format(v = ZIG_VERSION),
        "sha256": "75f1bc7a1e9852f17ec9a0c1895f767c4ec56d46bc8a834920eece1d0359dd8d",
        "size_bytes": 54001240,
        "strip_prefix": "zig-aarch64-macos-" + ZIG_VERSION,
    },
    "macos-x86_64": {
        "url": "https://ziglang.org/download/{v}/zig-x86_64-macos-{v}.tar.xz".format(v = ZIG_VERSION),
        "sha256": "9af07b20319fbd0c92ee46ad23e81d6a782b1aaea2cfb8dcbff35f1d2c7ddbb7",
        "size_bytes": 59496824,
        "strip_prefix": "zig-x86_64-macos-" + ZIG_VERSION,
    },
}

def _zig_binary_impl(ctx):
    """Exposes the extracted `zig` executable with both `DefaultInfo` and `RunInfo`."""
    zig = ctx.attrs.binary
    return [
        DefaultInfo(default_output = zig),
        RunInfo(args = cmd_args(zig)),
    ]

zig_binary = rule(
    doc = "Re-exports the extracted `zig` binary as a runnable Weld target.",
    impl = _zig_binary_impl,
    attrs = {
        "binary": attrs.source(),
    },
)

def _zig_wasm_ld_impl(ctx):
    """Builds a standalone native `wasm-ld` executable delegating to sibling `zig wasm-ld`."""
    zig_archive = ctx.attrs.archive
    zig = ctx.attrs.zig
    shim = ctx.actions.declare_output("wasm-ld-bin")
    ctx.actions.run(
        cmd_args(
            zig,
            "cc",
            "-O2",
            ctx.attrs.src,
            "-o",
            shim.as_output(),
            hidden = [zig_archive],
        ),
        category = "zig_wasm_ld_shim",
        env = {
            "ZIG_GLOBAL_CACHE_DIR": ".zig-global-cache",
            "ZIG_LOCAL_CACHE_DIR": ".zig-local-cache",
        },
    )
    bundle = ctx.actions.symlinked_dir(
        "wasm_ld_bundle",
        {
            "wasm-ld": shim,
            "zig": zig,
        },
    )
    wasm_ld_bin = bundle.project("wasm-ld")
    return [
        DefaultInfo(default_output = wasm_ld_bin),
        RunInfo(args = cmd_args(wasm_ld_bin, hidden = [bundle])),
    ]

zig_wasm_ld = rule(
    doc = "Builds a relocatable native `wasm-ld` executable backed by Zig's bundled LLD.",
    impl = _zig_wasm_ld_impl,
    attrs = {
        "archive": attrs.source(),
        "src": attrs.source(),
        "zig": attrs.source(),
    },
)
