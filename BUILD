repo(name: "third_party", toolchains: ["//:rust"])
git_dep("weld_rules", "https://github.com/ravi-upadhyay-pi/weld.git", branch: "main")

load("@weld_rules//rules/rust:defs.weld", rust)

rust.toolchain(
    name: "rust",
    toolchain_type: "rust",
    sysroot: "//rust_toolchain:sysroot",
    driver_src: "rust_rules/rust_driver.rs",
)
