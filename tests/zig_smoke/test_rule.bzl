"""Test rule verifying `//zig:zig` and `//zig:wasm_ld` via Blood in Buck2 build and test actions."""

def _zig_smoke_test_impl(ctx):
    wasm_ld_artifact = ctx.attrs.wasm_ld[DefaultInfo].default_outputs[0]
    version_out = ctx.actions.declare_output("wasm_ld_version.txt")
    # Execute the wrapper via DefaultInfo inside a build action to verify `with_inputs = True` materializes `zig`.
    ctx.actions.run(
        cmd_args(
            ctx.attrs._capture_tool[RunInfo],
            wasm_ld_artifact,
            version_out.as_output(),
            "--version",
        ),
        category = "zig_wasm_ld_smoke",
    )
    cmd = cmd_args(
        ctx.attrs.runner[RunInfo],
        ctx.attrs.zig[RunInfo],
        ctx.attrs.wasm_ld[RunInfo],
        version_out,
    )
    return [
        DefaultInfo(default_output = version_out),
        ExternalRunnerTestInfo(
            type = "custom",
            command = [cmd],
            run_from_project_root = True,
        ),
    ]

zig_smoke_test = rule(
    doc = "Runs build-action and test-action checks against `//zig:zig` and `//zig:wasm_ld`.",
    impl = _zig_smoke_test_impl,
    attrs = {
        "runner": attrs.exec_dep(providers = [RunInfo]),
        "wasm_ld": attrs.exec_dep(providers = [RunInfo]),
        "zig": attrs.exec_dep(providers = [RunInfo]),
        "_capture_tool": attrs.exec_dep(default = "//tests/smoke_helpers:capture_stdout", providers = [RunInfo]),
    },
)
