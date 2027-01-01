"""Toolchain providers and rules for hermetic Rust and system C/C++ builds in Weld."""

CxxToolchainInfo = provider(
    doc = "System C/C++ compiler, archiver, and linker configuration.",
    fields = [
        "cc",
        "cxx",
        "ar",
        "linker",
        "cflags",
        "cxxflags",
        "link_flags",
    ],
)

RustToolchainInfo = provider(
    doc = "Hermetic rustc, merged sysroot, compiled rust_driver binary, and probed cfg file.",
    fields = [
        "rustc",
        "sysroot",
        "driver",
        "cfg",
        "default_edition",
        "target",
    ],
)

def _rust_toolchain_impl(ctx):
    sysroot_dir = ctx.attrs.sysroot[DefaultInfo].default_output
    driver = ctx.actions.declare_output("rust_driver.exe" if (ctx.attrs.target and "windows" in ctx.attrs.target) else "rust_driver")
    cfg = ctx.actions.declare_output("rustc.cfg")
    compile_parts = [
        ctx.attrs.rustc,
        "--edition",
        "2024",
        "--sysroot",
        sysroot_dir,
        "-O",
    ]
    strip = read_root_config("rust", "strip", "")
    if strip != "none":
        compile_parts.extend(["-C", "strip=" + (strip or "symbols")])
    if ctx.attrs.linker:
        compile_parts.extend(["-C", "linker=" + ctx.attrs.linker])
    for flag in ctx.attrs.link_flags:
        compile_parts.extend(["-C", "link-arg=" + flag])
    compile_parts.extend(["-o", driver.as_output(), ctx.attrs.driver_src])
    compile_cmd = cmd_args(compile_parts)
    ctx.actions.run(compile_cmd, env = ctx.attrs.env, category = "rust_driver_compile")
    probe_parts = [
        driver,
        "probe-cfg",
        "--rustc",
        ctx.attrs.rustc,
        "--sysroot",
        sysroot_dir,
        "--out",
        cfg.as_output(),
    ]
    if ctx.attrs.target:
        probe_parts.extend(["--target", ctx.attrs.target])
    probe_cmd = cmd_args(probe_parts)
    ctx.actions.run(probe_cmd, env = ctx.attrs.env, category = "rust_probe_cfg")
    return [
        DefaultInfo(
            default_output = driver,
            sub_targets = {"cfg": [DefaultInfo(default_output = cfg)]},
        ),
        RustToolchainInfo(
            rustc = ctx.attrs.rustc,
            sysroot = sysroot_dir,
            driver = driver,
            cfg = cfg,
            default_edition = ctx.attrs.default_edition,
            target = ctx.attrs.target,
        ),
    ]

rust_toolchain = rule(
    doc = "Compiles rust_driver.rs once with hermetic rustc and probes target cfg values.",
    impl = _rust_toolchain_impl,
    attrs = {
        "rustc": attrs.source(),
        "sysroot": attrs.dep(providers = [DefaultInfo]),
        "driver_src": attrs.source(default = "@third_party//rust_rules:rust_driver.rs"),
        "default_edition": attrs.string(default = "2024"),
        "target": attrs.option(attrs.string(), default = None),
        "linker": attrs.option(attrs.string(), default = None),
        "link_flags": attrs.list(attrs.string(), default = []),
        "env": attrs.dict(attrs.string(), attrs.string(), default = {"PATH": "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"}),
    },
    is_toolchain = True,
)

def _cxx_toolchain_impl(ctx):
    return [
        DefaultInfo(),
        CxxToolchainInfo(
            cc = ctx.attrs.cc,
            cxx = ctx.attrs.cxx,
            ar = ctx.attrs.ar,
            linker = ctx.attrs.linker,
            cflags = ctx.attrs.cflags,
            cxxflags = ctx.attrs.cxxflags,
            link_flags = ctx.attrs.link_flags,
        ),
    ]

cxx_toolchain = rule(
    doc = "Declares C/C++ compiler, archiver, and linker paths for build scripts and linking.",
    impl = _cxx_toolchain_impl,
    attrs = {
        "cc": attrs.option(attrs.string(), default = None),
        "cxx": attrs.option(attrs.string(), default = None),
        "ar": attrs.option(attrs.string(), default = None),
        "linker": attrs.option(attrs.string(), default = None),
        "cflags": attrs.list(attrs.string(), default = []),
        "cxxflags": attrs.list(attrs.string(), default = []),
        "link_flags": attrs.list(attrs.string(), default = []),
    },
    is_toolchain = True,
)
