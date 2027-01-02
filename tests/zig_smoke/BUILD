load("@weld_rules//rules/rust:defs.weld", rust)
load("defs.weld", smoke)

rust.binary(
    name: "runner",
    root: "runner.rs",
    edition: "2024",
)

smoke.zig_smoke_test(
    name: "wasm_ld_smoke_test",
    runner: ":runner",
    wasm_ld: "//zig:wasm_ld",
    zig: "//zig:zig",
)
