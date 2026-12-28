"""Test rule verifying `//zig:zig` and `//zig:wasm_ld` in Buck2 build and test actions."""

def _zig_smoke_test_impl(ctx):
    wasm_ld_artifact = ctx.attrs.wasm_ld[DefaultInfo].default_outputs[0]
    version_out = ctx.actions.declare_output("wasm_ld_version.txt")
    # Execute the wrapper via DefaultInfo inside a build action to verify `with_inputs = True` materializes `zig`.
    ctx.actions.run(
        cmd_args(
            "/bin/sh",
            "-c",
            '"$1" --version > "$2"',
            "sh",
            wasm_ld_artifact,
            version_out.as_output(),
        ),
        category = "zig_wasm_ld_smoke",
    )
    cmd = cmd_args(
        "python3",
        ctx.attrs.script,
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
        "script": attrs.source(),
        "wasm_ld": attrs.exec_dep(providers = [RunInfo]),
        "zig": attrs.exec_dep(providers = [RunInfo]),
    },
)
