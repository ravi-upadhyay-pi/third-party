repo(name: "third_party", toolchains: ["//:rust"])
git_dep("weld_rules", "https://github.com/ravi-upadhyay-pi/weld.git", rev: "caa08e435bed3a06bd575de8087b2d8ecf0262e7")

load("@weld_rules//rules/rust:defs.weld", rust)

rust.toolchain(
    name: "rust",
    toolchain_type: "rust",
    sysroot: "//rust_toolchain:sysroot",
    driver_src: "rust_rules/rust_driver.rs",
)
