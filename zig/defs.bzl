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
    doc = "Re-exports the extracted `zig` binary as a runnable Buck2 target.",
    impl = _zig_binary_impl,
    attrs = {
        "binary": attrs.source(),
    },
)

def _zig_wasm_ld_impl(ctx):
    """Generates an executable `wasm-ld` wrapper delegating to `zig wasm-ld`.

    The wrapper resolves the materialized `zig` path relative to the workspace root
    even when invoked from a temporary working directory (such as a compiler's
    staged build sandbox), and attaches `zig` via `with_inputs = True` and `hidden`
    so Buck2 materializes both artifacts in every consuming action.
    """
    zig = ctx.attrs.zig
    # Embed the workspace-relative artifact path so the wrapper stays relocatable and cacheable.
    script = cmd_args(
        "#!/bin/sh",
        "set -eu",
        cmd_args('zig_rel="', zig, '"', delimiter = ""),
        'if [ -x "$zig_rel" ]; then',
        '  exec "$zig_rel" wasm-ld "$@"',
        "fi",
        # When called via an absolute path from another working directory, walk up from the wrapper to the workspace root.
        'dir=$(CDPATH= cd "$(dirname "$0")" && pwd)',
        'while [ "$dir" != "/" ] && [ ! -x "$dir/$zig_rel" ]; do',
        '  dir=$(dirname "$dir")',
        "done",
        'if [ ! -x "$dir/$zig_rel" ]; then',
        '  printf "third_party//zig:wasm_ld: could not locate %s from %s\\n" "$zig_rel" "$0" >&2',
        "  exit 1",
        "fi",
        'exec "$dir/$zig_rel" wasm-ld "$@"',
        "",
        delimiter = "\n",
    )
    wrapper = ctx.actions.write(
        "wasm-ld",
        script,
        is_executable = True,
        with_inputs = True,
    )
    return [
        DefaultInfo(default_output = wrapper),
        RunInfo(args = cmd_args(wrapper, hidden = [zig])),
    ]

zig_wasm_ld = rule(
    doc = "Generates an executable `wasm-ld` wrapper backed by a hermetic `zig` binary.",
    impl = _zig_wasm_ld_impl,
    attrs = {
        "zig": attrs.source(),
    },
)
