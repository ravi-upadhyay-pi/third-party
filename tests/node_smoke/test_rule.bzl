"""Rules running `//node:node` smoke checks in Weld build and test actions."""

def _node_smoke_test_impl(ctx):
    """Captures `node --version` in a build action and runs the smoke binary in `weld test`."""
    node_artifact = ctx.attrs.node[DefaultInfo].default_outputs[0]
    version_out = ctx.actions.declare_output("node_version.txt")
    ctx.actions.run(
        cmd_args(
            ctx.attrs._capture_tool[RunInfo],
            node_artifact,
            version_out.as_output(),
            "--version",
        ),
        category = "node_smoke",
    )
    cmd = cmd_args(
        ctx.attrs.runner[RunInfo],
        ctx.attrs.node[RunInfo],
        version_out,
    )
    return [
        DefaultInfo(default_output = version_out),
        TestInfo(
            name = ctx.label.name,
            command = cmd,
            run_from_project_root = True,
        ),
    ]

node_smoke_test = rule(
    doc = "Verifies `//node:node` executes cleanly through both `DefaultInfo` and `RunInfo`.",
    impl = _node_smoke_test_impl,
    attrs = {
        "node": attrs.exec_dep(providers = [RunInfo]),
        "runner": attrs.exec_dep(providers = [RunInfo]),
        "_capture_tool": attrs.exec_dep(default = "@third_party//tests/smoke_helpers:capture_stdout", providers = [RunInfo]),
    },
    is_test = True,
)
