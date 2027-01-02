load("@weld_rules//rules/rust:defs.weld", rust)
load("defs.weld", smoke)

rust.binary(
    name: "runner",
    root: "runner.rs",
    edition: "2024",
)

smoke.node_smoke_test(
    name: "node_smoke_test",
    node: "//node:node",
    runner: ":runner",
)
