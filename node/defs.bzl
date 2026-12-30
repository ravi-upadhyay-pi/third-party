"""Rules for packaging a hermetic Node.js binary downloaded directly from nodejs.org."""

NODE_VERSION = "24.24.0"

# Official LTS release tarballs from https://nodejs.org/dist/v24.24.0/SHASUMS256.txt.
NODE_RELEASES = {
    "linux-x86_64": {
        "url": "https://nodejs.org/dist/v{v}/node-v{v}-linux-x64.tar.xz".format(v = NODE_VERSION),
        "sha256": "e18f625c59096773a08eabc889e41a9b44a265478ca3ad36441b66f8216dde17",
        "size_bytes": 32331820,
        "strip_prefix": "node-v{v}-linux-x64".format(v = NODE_VERSION),
    },
    "linux-aarch64": {
        "url": "https://nodejs.org/dist/v{v}/node-v{v}-linux-arm64.tar.xz".format(v = NODE_VERSION),
        "sha256": "1d72b6c0f94bed300f455af7a57c373b1b899cf6768c51176b336a200db5de31",
        "size_bytes": 31173808,
        "strip_prefix": "node-v{v}-linux-arm64".format(v = NODE_VERSION),
    },
    "macos-aarch64": {
        "url": "https://nodejs.org/dist/v{v}/node-v{v}-darwin-arm64.tar.xz".format(v = NODE_VERSION),
        "sha256": "b44dda7ea8b483f634fc68905757ce3f75f20a52467d748a12dfc364eb605960",
        "size_bytes": 27558640,
        "strip_prefix": "node-v{v}-darwin-arm64".format(v = NODE_VERSION),
    },
    "macos-x86_64": {
        "url": "https://nodejs.org/dist/v{v}/node-v{v}-darwin-x64.tar.xz".format(v = NODE_VERSION),
        "sha256": "9f749d88dc6e897408052afabe47634f9543b3f79a1e019324cbc8adba4c4862",
        "size_bytes": 29432404,
        "strip_prefix": "node-v{v}-darwin-x64".format(v = NODE_VERSION),
    },
}

def _node_binary_impl(ctx):
    """Exposes the extracted `node` executable with both `DefaultInfo` and `RunInfo`.

    Returns `DefaultInfo` so build actions and `plugin(inputs = ...)` can consume the
    binary as a file artifact, and `RunInfo` so `exec_dep` toolchains and `buck2 run`
    can execute it.
    """
    node = ctx.attrs.binary
    return [
        DefaultInfo(default_output = node),
        RunInfo(args = cmd_args(node)),
    ]

node_binary = rule(
    doc = "Re-exports the extracted `node` binary as a runnable Buck2 target.",
    impl = _node_binary_impl,
    attrs = {
        "binary": attrs.source(),
    },
)
