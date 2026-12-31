"""Test rule verifying `//zig:zig` and `//zig:wasm_ld` in Weld build and test actions."""

def _zig_smoke_test_impl(ctx):
    version_out = ctx.actions.declare_output("wasm_ld_version.txt")
    ctx.actions.run(
        cmd_args(
            ctx.attrs._capture_tool[RunInfo],
            ctx.attrs.wasm_ld[RunInfo],
            version_out.as_output(),
            "--version",
        ),
        category = "zig_wasm_ld_smoke",
    )
    cmd = cmd_args(
        ctx.attrs.runner[RunInfo],
        ctx.attrs.zig[RunInfo],
        version_out,
        ctx.attrs.wasm_ld[RunInfo].args,
    )
    return [
        DefaultInfo(default_output = version_out),
        TestInfo(
            name = ctx.label.name,
            command = cmd,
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
        "_capture_tool": attrs.exec_dep(default = "@third_party//tests/smoke_helpers:capture_stdout", providers = [RunInfo]),
    },
    is_test = True,
)
