"""Weld Starlark rules for Rust libraries, proc-macros, binaries, tests, and build scripts."""

load(":toolchain.bzl", "CxxToolchainInfo", "RustToolchainInfo")

BuildScriptInfo = provider(
    doc = "Relocatable outputs emitted by buildscript_run.",
    fields = [
        "out_dir",
        "rustc_flags",
        "rustc_env",
        "link_flags",
        "link_args",
        "metadata",
        "links",
    ],
)

RustBuildScriptSourceInfo = provider(
    doc = "Staged crate sources and manifest directory propagated from a build script binary.",
    fields = [
        "manifest_dir",
        "srcs",
    ],
)

RustLinkInfo = provider(
    doc = "Transitive link graph for Rust crates and build script link search paths.",
    fields = [
        "transitive_rlibs",
        "transitive_link_flags",
    ],
)

RustInfo = provider(
    doc = "Compiled Rust crate metadata and output artifact.",
    fields = [
        "crate_name",
        "artifact",
        "is_proc_macro",
        "metadata_hash",
    ],
)

def _rlib_artifact_args(entry):
    return cmd_args(entry.artifact)

def _link_flag_args(entry):
    return cmd_args(entry.flags_file, entry.out_dir, delimiter = "\t")

RustRlibSet = transitive_set(args_projections = {"rlibs": _rlib_artifact_args})
RustLinkFlagSet = transitive_set(args_projections = {"entries": _link_flag_args})

_DEFAULT_PATH = "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin"
_WINDOWS_DEFAULT_PATH = "C:\\Windows\\System32;C:\\Windows;C:\\Windows\\System32\\Wbem;C:\\Program Files\\Git\\cmd"
_PLATFORM_CONSTRAINTS = {
    "linux-x86_64": "@weld//platforms:linux_x86_64",
    "linux-arm64": "@weld//platforms:linux_arm64",
    "macos-x86_64": "@weld//platforms:macos_x86_64",
    "macos-arm64": "@weld//platforms:macos_arm64",
    "windows-x86_64": "@weld//platforms:windows_x86_64",
}

def _default_path(rust_tc):
    if rust_tc.target and "windows" in rust_tc.target:
        return _WINDOWS_DEFAULT_PATH
    return _DEFAULT_PATH

_COMMON_RUST_ATTRS = {
    "srcs": attrs.list(attrs.source(), default = []),
    "mapped_srcs": attrs.dict(attrs.string(), attrs.source(), default = {}),
    "crate": attrs.option(attrs.string(), default = None),
    "crate_root": attrs.option(attrs.string(), default = None),
    "manifest_dir": attrs.option(attrs.string(), default = None),
    "edition": attrs.option(attrs.string(), default = None),
    "deps": attrs.list(attrs.dep(providers = [RustInfo]), default = []),
    "named_deps": attrs.dict(attrs.string(), attrs.dep(providers = [RustInfo]), default = {}),
    "proc_macro_deps": attrs.list(attrs.exec_dep(providers = [RustInfo]), default = []),
    "features": attrs.list(attrs.string(), default = []),
    "env": attrs.dict(attrs.string(), attrs.arg(), default = {}),
    "rustc_flags": attrs.list(attrs.arg(), default = []),
    "buildscript": attrs.option(attrs.dep(providers = [BuildScriptInfo]), default = None),
    "dlopen_enable": attrs.bool(default = False),
    "_location_deps": attrs.dict(attrs.string(), attrs.dep(), default = {}),
    "_exe_deps": attrs.dict(attrs.string(), attrs.exec_dep(), default = {}),
    "_rust_toolchain": attrs.toolchain_dep(providers = [RustToolchainInfo]),
    "_cxx_toolchain": attrs.toolchain_dep(providers = [CxxToolchainInfo]),
}

def _rust_library_impl(ctx):
    return _compile_library(ctx, ctx.attrs.proc_macro)

_rust_library = rule(
    doc = "Compiles a Rust library crate (or proc-macro when proc_macro = True).",
    impl = _rust_library_impl,
    attrs = dict(_COMMON_RUST_ATTRS, proc_macro = attrs.bool(default = False)),
)

def rust_library(**kwargs):
    _rust_library(**_with_macro_deps(kwargs))

def _rust_proc_macro_impl(ctx):
    return _compile_library(ctx, True)

_rust_proc_macro = rule(
    doc = "Compiles a Rust procedural macro crate as a dynamic library.",
    impl = _rust_proc_macro_impl,
    attrs = _COMMON_RUST_ATTRS,
)

def rust_proc_macro(**kwargs):
    _rust_proc_macro(**_with_macro_deps(kwargs))

def _rust_binary_impl(ctx):
    result = _compile_rust(ctx, crate_type = "bin", extra_flags = [])
    return [
        DefaultInfo(default_output = result.artifact),
        RunInfo(args = cmd_args(result.artifact)),
        RustBuildScriptSourceInfo(manifest_dir = result.manifest_dir, srcs = result.hidden_srcs),
    ]

_rust_binary = rule(
    doc = "Compiles and links a Rust executable binary.",
    impl = _rust_binary_impl,
    attrs = _COMMON_RUST_ATTRS,
)

def rust_binary(**kwargs):
    _rust_binary(**_with_macro_deps(kwargs))

def _rust_test_impl(ctx):
    rust_tc = ctx.attrs._rust_toolchain[RustToolchainInfo]
    result = _compile_rust(ctx, crate_type = "bin", extra_flags = ["--test"])
    test_env = _expand_env(ctx, ctx.attrs.env)
    if "CARGO_MANIFEST_DIR" not in test_env:
        test_env["CARGO_MANIFEST_DIR"] = cmd_args(result.manifest_dir)
    if "PATH" not in test_env:
        test_env["PATH"] = cmd_args(_default_path(rust_tc))
    return [
        DefaultInfo(default_output = result.artifact),
        RunInfo(args = cmd_args(result.artifact)),
        TestInfo(
            name = ctx.label.name,
            command = cmd_args(result.artifact),
            env = test_env,
        ),
    ]

_rust_test = rule(
    doc = "Compiles a Rust test harness binary emitting DefaultInfo, RunInfo, and TestInfo.",
    impl = _rust_test_impl,
    attrs = _COMMON_RUST_ATTRS,
    is_test = True,
)

def rust_test(**kwargs):
    _rust_test(**_with_macro_deps(kwargs))

def _buildscript_run_impl(ctx):
    rust_tc = ctx.attrs._rust_toolchain[RustToolchainInfo]
    cxx_tc = ctx.attrs._cxx_toolchain[CxxToolchainInfo]
    script = ctx.attrs.buildscript_rule[RunInfo].args
    out_dir = ctx.actions.declare_output("out_dir", dir = True)
    rustc_flags = ctx.actions.declare_output("rustc_flags")
    rustc_env = ctx.actions.declare_output("rustc_env")
    link_flags = ctx.actions.declare_output("link_flags")
    link_args = ctx.actions.declare_output("link_args")
    metadata = ctx.actions.declare_output("metadata")
    hidden = [script, rust_tc.rustc, rust_tc.sysroot, rust_tc.cfg]
    manifest_dir = _resolve_buildscript_manifest_dir(ctx, hidden)
    spec_lines = [
        _tsv_line("SCRIPT", script),
        _tsv_line("MANIFEST_DIR", manifest_dir),
        _tsv_line("CFG_FILE", rust_tc.cfg),
        _tsv_line("RUSTC", rust_tc.rustc),
        _tsv_line("SYSROOT", rust_tc.sysroot),
    ]
    if rust_tc.target:
        spec_lines.append(_tsv_line("TARGET", rust_tc.target))
    if ctx.attrs.links:
        spec_lines.append(_tsv_line("LINKS", ctx.attrs.links))
    if not ctx.attrs.rustc_link_lib:
        spec_lines.append(_tsv_line("ALLOW_LINK_LIB", "false"))
    if not ctx.attrs.rustc_link_search:
        spec_lines.append(_tsv_line("ALLOW_LINK_SEARCH", "false"))
    opt_level = read_root_config("rust", "opt_level", "") or "0"
    debuginfo = read_root_config("rust", "debuginfo", "")
    spec_lines.extend([
        _tsv_line("OPT_LEVEL", opt_level),
        _tsv_line("DEBUG", "true" if debuginfo and debuginfo not in ("0", "none") else "false"),
        _tsv_line("PROFILE", "release" if opt_level != "0" else "debug"),
    ])
    _append_cxx_spec(spec_lines, cxx_tc)
    for feature in ctx.attrs.features:
        spec_lines.append(_tsv_line("FEATURE", feature))
    for dep in ctx.attrs.deps:
        dep_bs = dep[BuildScriptInfo]
        if dep_bs.links:
            spec_lines.append(cmd_args("DEP_METADATA_FILE", dep_bs.links, dep_bs.metadata, dep_bs.out_dir, delimiter = "\t"))
            hidden.extend([dep_bs.metadata, dep_bs.out_dir])
    spec = ctx.actions.write("buildscript.spec", cmd_args(spec_lines, delimiter = "\n"))
    run_env = _buildscript_run_env(ctx, cxx_tc, rust_tc)
    cmd = cmd_args(
        rust_tc.driver,
        "buildscript",
        "--spec",
        spec,
        "--out-dir",
        out_dir.as_output(),
        "--rustc-flags-out",
        rustc_flags.as_output(),
        "--rustc-env-out",
        rustc_env.as_output(),
        "--link-flags-out",
        link_flags.as_output(),
        "--link-args-out",
        link_args.as_output(),
        "--metadata-out",
        metadata.as_output(),
        hidden = hidden,
    )
    ctx.actions.run(cmd, env = run_env, category = "cargo_buildscript", identifier = ctx.label.name)
    return [
        DefaultInfo(
            default_output = out_dir,
            sub_targets = {
                "out_dir": [DefaultInfo(default_output = out_dir)],
                "rustc_flags": [DefaultInfo(default_output = rustc_flags)],
                "rustc_env": [DefaultInfo(default_output = rustc_env)],
                "link_flags": [DefaultInfo(default_output = link_flags)],
                "link_args": [DefaultInfo(default_output = link_args)],
                "metadata": [DefaultInfo(default_output = metadata)],
            },
        ),
        BuildScriptInfo(
            out_dir = out_dir,
            rustc_flags = rustc_flags,
            rustc_env = rustc_env,
            link_flags = link_flags,
            link_args = link_args,
            metadata = metadata,
            links = ctx.attrs.links,
        ),
    ]

_buildscript_run = rule(
    doc = "Executes a Cargo build script through rust_driver and exposes relocatable subtargets.",
    impl = _buildscript_run_impl,
    attrs = {
        "buildscript_rule": attrs.exec_dep(providers = [RunInfo]),
        "package_name": attrs.string(default = ""),
        "version": attrs.string(default = ""),
        "links": attrs.option(attrs.string(), default = None),
        "manifest_dir": attrs.option(attrs.string(), default = None),
        "features": attrs.list(attrs.string(), default = []),
        "env": attrs.dict(attrs.string(), attrs.arg(), default = {}),
        "deps": attrs.list(attrs.dep(providers = [BuildScriptInfo]), default = []),
        "rustc_link_lib": attrs.bool(default = True),
        "rustc_link_search": attrs.bool(default = True),
        "_location_deps": attrs.dict(attrs.string(), attrs.dep(), default = {}),
        "_exe_deps": attrs.dict(attrs.string(), attrs.exec_dep(), default = {}),
        "_rust_toolchain": attrs.toolchain_dep(providers = [RustToolchainInfo]),
        "_cxx_toolchain": attrs.toolchain_dep(providers = [CxxToolchainInfo]),
    },
)

def buildscript_run(platform = None, **kwargs):
    normalized = dict(kwargs)
    if platform:
        merge_platform_attrs(normalized, platform)
    _buildscript_run(**_with_macro_deps(normalized))

def merge_platform_attrs(kwargs, platform):
    """Merges platform-keyed attribute dictionaries into Weld select() expressions."""
    for plat_name in platform:
        if plat_name not in _PLATFORM_CONSTRAINTS:
            fail("unknown cargo platform key '" + plat_name + "'")
    keys = {}
    for plat_attrs in platform.values():
        for attr_name in plat_attrs:
            keys[attr_name] = True
    for attr_name in keys:
        base = kwargs.get(attr_name)
        sample_types = [type(attrs[attr_name]) for attrs in platform.values() if attr_name in attrs]
        if type(base) == "dict" or "dict" in sample_types:
            branches = {"DEFAULT": {}}
            for plat_name, plat_attrs in platform.items():
                if attr_name in plat_attrs:
                    branches[_PLATFORM_CONSTRAINTS[plat_name]] = dict(plat_attrs[attr_name])
            kwargs[attr_name] = (base + select(branches)) if base != None else select(branches)
            continue
        if type(base) == "list" or "list" in sample_types:
            branches = {"DEFAULT": []}
            for plat_name, plat_attrs in platform.items():
                if attr_name in plat_attrs:
                    branches[_PLATFORM_CONSTRAINTS[plat_name]] = list(plat_attrs[attr_name])
            kwargs[attr_name] = (base + select(branches)) if base != None else select(branches)
            continue
        branches = {"DEFAULT": base}
        for plat_name, plat_attrs in platform.items():
            if attr_name in plat_attrs:
                branches[_PLATFORM_CONSTRAINTS[plat_name]] = plat_attrs[attr_name]
        kwargs[attr_name] = select(branches)

def _compile_library(ctx, is_proc_macro):
    crate_type = "proc-macro" if is_proc_macro else "rlib"
    result = _compile_rust(ctx, crate_type = crate_type, extra_flags = ["--extern", "proc_macro"] if is_proc_macro else [])
    link_info = _build_link_info(ctx, result.artifact, is_proc_macro)
    return [
        DefaultInfo(default_output = result.artifact),
        RustInfo(
            crate_name = result.crate_name,
            artifact = result.artifact,
            is_proc_macro = is_proc_macro,
            metadata_hash = result.metadata_hash,
        ),
        link_info,
    ]

def _compile_rust(ctx, crate_type, extra_flags):
    rust_tc = ctx.attrs._rust_toolchain[RustToolchainInfo]
    cxx_tc = ctx.attrs._cxx_toolchain[CxxToolchainInfo]
    crate_name = (ctx.attrs.crate or ctx.label.name).replace("-", "_")
    edition = ctx.attrs.edition or rust_tc.default_edition
    metadata_hash = _metadata_hash(ctx.label)
    is_linked = crate_type in ("bin", "proc-macro", "cdylib", "dylib")
    artifact_name = _artifact_name(crate_type, crate_name, metadata_hash, rust_tc.target)
    artifact = ctx.actions.declare_output(artifact_name)
    root_path, manifest_dir, hidden_srcs = _prepare_sources(ctx, crate_type)
    spec_lines = [
        _tsv_line("RUSTC", rust_tc.rustc),
        _tsv_line("SYSROOT", rust_tc.sysroot),
        _tsv_line("METADATA", metadata_hash),
        _tsv_line("FLAG", "--crate-name"),
        _tsv_line("FLAG", crate_name),
        _tsv_line("FLAG", "--crate-type"),
        _tsv_line("FLAG", crate_type),
        _tsv_line("FLAG", "--edition"),
        _tsv_line("FLAG", edition),
        _tsv_line("FLAG", root_path),
    ]
    if ctx.attrs.manifest_dir or "CARGO_MANIFEST_DIR" not in ctx.attrs.env:
        spec_lines.append(_tsv_line("MANIFEST_DIR", manifest_dir))
    if crate_type == "proc-macro":
        spec_lines.extend([_tsv_line("FLAG", "--extern"), _tsv_line("FLAG", "proc_macro")])
    opt_level = read_root_config("rust", "opt_level", "")
    if opt_level:
        spec_lines.extend([_tsv_line("FLAG", "-C"), _tsv_line("FLAG", "opt-level=" + opt_level)])
    debuginfo = read_root_config("rust", "debuginfo", "")
    if debuginfo:
        spec_lines.extend([_tsv_line("FLAG", "-C"), _tsv_line("FLAG", "debuginfo=" + debuginfo)])
    strip = read_root_config("rust", "strip", "")
    if not strip and crate_type == "bin" and "--test" not in extra_flags:
        strip = "symbols"
    if strip and strip != "none" and is_linked:
        spec_lines.extend([_tsv_line("FLAG", "-C"), _tsv_line("FLAG", "strip=" + strip)])
    if rust_tc.target and crate_type != "proc-macro":
        spec_lines.extend([_tsv_line("FLAG", "--target"), _tsv_line("FLAG", rust_tc.target)])
    if ctx.attrs.dlopen_enable:
        spec_lines.extend([_tsv_line("FLAG", "-C"), _tsv_line("FLAG", "relocation-model=pic")])
    for flag in extra_flags:
        spec_lines.append(_tsv_line("FLAG", flag))
    for feature in ctx.attrs.features:
        spec_lines.extend([_tsv_line("FLAG", "--cfg"), _tsv_line("FLAG", 'feature="' + feature + '"')])
    hidden = list(hidden_srcs) + [rust_tc.rustc, rust_tc.sysroot]
    for flag in ctx.attrs.rustc_flags:
        expanded_flag = _expand_arg(ctx, flag)
        spec_lines.append(_tsv_line("FLAG", expanded_flag))
        hidden.append(expanded_flag)
    _append_buildscript_spec(ctx, spec_lines, hidden, is_linked)
    _append_dep_spec(ctx, spec_lines, hidden, is_linked)
    if is_linked:
        if cxx_tc.linker:
            spec_lines.append(_tsv_line("LINKER", cxx_tc.linker))
        for link_flag in cxx_tc.link_flags:
            spec_lines.append(_tsv_line("LINK_FLAG", link_flag))
    spec = ctx.actions.write(crate_name + ".spec", cmd_args(spec_lines, delimiter = "\n"))
    run_env = _expand_env(ctx, ctx.attrs.env)
    if "CARGO_CRATE_NAME" not in run_env:
        run_env["CARGO_CRATE_NAME"] = cmd_args(crate_name)
    if "PATH" not in run_env:
        run_env["PATH"] = cmd_args(_default_path(rust_tc))
    cmd = cmd_args(
        rust_tc.driver,
        "compile",
        "--spec",
        spec,
        "--out",
        artifact.as_output(),
        hidden = hidden,
    )
    ctx.actions.run(cmd, env = run_env, category = "rustc_compile", identifier = crate_name)
    return struct(
        crate_name = crate_name,
        artifact = artifact,
        metadata_hash = metadata_hash,
        manifest_dir = manifest_dir,
        hidden_srcs = hidden_srcs,
    )

def _append_buildscript_spec(ctx, spec_lines, hidden, is_linked):
    if not ctx.attrs.buildscript:
        return
    bs = ctx.attrs.buildscript[BuildScriptInfo]
    spec_lines.append(_tsv_line("OUT_DIR", bs.out_dir))
    spec_lines.append(_tsv_line("BUILD_ENV_FILE", bs.rustc_env))
    spec_lines.append(_tsv_line("BUILD_FLAGS_FILE", bs.rustc_flags))
    hidden.extend([bs.out_dir, bs.rustc_env, bs.rustc_flags])
    if is_linked:
        spec_lines.append(_tsv_line("BUILD_LINK_ARGS_FILE", bs.link_args))
        hidden.append(bs.link_args)

def _append_dep_spec(ctx, spec_lines, hidden, is_linked):
    all_deps = _all_rust_deps(ctx)
    externs = [(dep[RustInfo].crate_name, dep) for dep in list(ctx.attrs.deps) + list(ctx.attrs.proc_macro_deps)]
    externs.extend([(alias.replace("-", "_"), dep) for alias, dep in ctx.attrs.named_deps.items()])
    for extern_name, dep in externs:
        info = dep[RustInfo]
        spec_lines.append(_tsv_line("FLAG", "--extern"))
        spec_lines.append(_tsv_line("FLAG", cmd_args(extern_name, "=", info.artifact, delimiter = "")))
        hidden.append(info.artifact)
    rlib_children = [dep[RustLinkInfo].transitive_rlibs for dep in all_deps if RustLinkInfo in dep]
    if rlib_children:
        rlib_set = ctx.actions.tset(RustRlibSet, children = rlib_children)
        dep_rlibs = ctx.actions.write(
            ctx.label.name + ".dep_rlibs",
            cmd_args(rlib_set.project_as_args("rlibs"), delimiter = "\n"),
        )
        spec_lines.append(_tsv_line("DEP_RLIB_FILE", dep_rlibs))
        hidden.extend([dep_rlibs, rlib_set.project_as_args("rlibs")])
    if not is_linked:
        return
    flag_children = [
        dep[RustLinkInfo].transitive_link_flags
        for dep in all_deps
        if RustLinkInfo in dep and not dep[RustInfo].is_proc_macro
    ]
    if flag_children:
        flag_set = ctx.actions.tset(RustLinkFlagSet, children = flag_children)
        for entry in flag_set.traverse(ordering = "topological"):
            spec_lines.append(cmd_args("BUILD_FLAGS_FILE", entry.flags_file, entry.out_dir, delimiter = "\t"))
            hidden.extend([entry.flags_file, entry.out_dir])

def _build_link_info(ctx, artifact, is_proc_macro):
    if is_proc_macro:
        return RustLinkInfo(
            transitive_rlibs = ctx.actions.tset(RustRlibSet, value = struct(artifact = artifact), children = []),
            transitive_link_flags = ctx.actions.tset(RustLinkFlagSet, children = []),
        )
    all_deps = _all_rust_deps(ctx)
    rlib_children = [dep[RustLinkInfo].transitive_rlibs for dep in all_deps if RustLinkInfo in dep]
    flag_children = [
        dep[RustLinkInfo].transitive_link_flags
        for dep in all_deps
        if RustLinkInfo in dep and not dep[RustInfo].is_proc_macro
    ]
    flag_value = None
    if ctx.attrs.buildscript:
        bs = ctx.attrs.buildscript[BuildScriptInfo]
        flag_value = struct(flags_file = bs.link_flags, out_dir = bs.out_dir)
    return RustLinkInfo(
        transitive_rlibs = ctx.actions.tset(RustRlibSet, value = struct(artifact = artifact), children = rlib_children),
        transitive_link_flags = ctx.actions.tset(RustLinkFlagSet, value = flag_value, children = flag_children),
    )

def _all_rust_deps(ctx):
    return list(ctx.attrs.deps) + list(ctx.attrs.named_deps.values()) + list(ctx.attrs.proc_macro_deps)

def _prepare_sources(ctx, crate_type):
    default_root = "src/main.rs" if crate_type == "bin" else "src/lib.rs"
    root_rel = ctx.attrs.crate_root or default_root
    entries = {}
    for src in ctx.attrs.srcs:
        entries[src.short_path] = src
    for dest, src in ctx.attrs.mapped_srcs.items():
        entries[dest] = src
    if entries:
        src_dir = ctx.actions.symlinked_dir(ctx.label.name + "_srcs", entries)
        root_path = cmd_args(src_dir, "/", root_rel, delimiter = "")
        manifest_dir = cmd_args(src_dir, "/", ctx.attrs.manifest_dir, delimiter = "") if ctx.attrs.manifest_dir else cmd_args(src_dir)
        return (root_path, manifest_dir, [src_dir])
    pkg_prefix = (ctx.label.package + "/") if ctx.label.package else ""
    manifest_dir = (pkg_prefix + ctx.attrs.manifest_dir) if ctx.attrs.manifest_dir else (ctx.label.package or ".")
    return (pkg_prefix + root_rel, manifest_dir, [])

def _resolve_buildscript_manifest_dir(ctx, hidden):
    if ctx.attrs.manifest_dir:
        pkg_prefix = (ctx.label.package + "/") if ctx.label.package else ""
        return pkg_prefix + ctx.attrs.manifest_dir
    if "CARGO_MANIFEST_DIR" in ctx.attrs.env:
        return _expand_arg(ctx, ctx.attrs.env["CARGO_MANIFEST_DIR"])
    if RustBuildScriptSourceInfo in ctx.attrs.buildscript_rule:
        bs_src = ctx.attrs.buildscript_rule[RustBuildScriptSourceInfo]
        hidden.extend(bs_src.srcs)
        return bs_src.manifest_dir
    return ctx.label.package or "."

def _buildscript_run_env(ctx, cxx_tc, rust_tc):
    run_env = {}
    if ctx.attrs.package_name:
        run_env["CARGO_PKG_NAME"] = cmd_args(ctx.attrs.package_name)
    if ctx.attrs.version:
        run_env["CARGO_PKG_VERSION"] = cmd_args(ctx.attrs.version)
    run_env.update(_expand_env(ctx, ctx.attrs.env))
    if "PATH" not in run_env:
        run_env["PATH"] = cmd_args(_default_path(rust_tc))
    if cxx_tc.cflags:
        base = " ".join(cxx_tc.cflags)
        run_env["CFLAGS"] = cmd_args(base, run_env["CFLAGS"], delimiter = " ") if "CFLAGS" in run_env else cmd_args(base)
    if cxx_tc.cxxflags:
        base = " ".join(cxx_tc.cxxflags)
        run_env["CXXFLAGS"] = cmd_args(base, run_env["CXXFLAGS"], delimiter = " ") if "CXXFLAGS" in run_env else cmd_args(base)
    return run_env

def _with_macro_deps(kwargs):
    location_deps = {}
    exe_deps = {}
    raw_env = kwargs.get("env")
    if type(raw_env) == "dict":
        for value in raw_env.values():
            if type(value) == "string":
                _collect_macro_labels(value, location_deps, exe_deps)
    raw_flags = kwargs.get("rustc_flags")
    if type(raw_flags) == "list":
        for flag in raw_flags:
            if type(flag) == "string":
                _collect_macro_labels(flag, location_deps, exe_deps)
    if not location_deps and not exe_deps:
        return kwargs
    updated = dict(kwargs)
    if location_deps:
        updated["_location_deps"] = location_deps
    if exe_deps:
        updated["_exe_deps"] = exe_deps
    return updated

def _collect_macro_labels(text, location_deps, exe_deps):
    if "$(" not in text:
        return
    for seg in text.split("$(")[1:]:
        close_idx = seg.find(")")
        if close_idx < 0:
            continue
        body = seg[:close_idx]
        space_idx = body.find(" ")
        if space_idx <= 0:
            continue
        macro = body[:space_idx]
        arg = body[space_idx + 1:].strip()
        if not arg or not (arg.startswith(":") or arg.startswith("//") or arg.startswith("@")):
            continue
        if macro == "location":
            location_deps[arg] = arg
        elif macro == "exe":
            exe_deps[arg] = arg

def _expand_env(ctx, raw_env):
    return {key: _expand_arg(ctx, value) for key, value in raw_env.items()}

def _expand_arg(ctx, text):
    if "$(" not in text:
        return cmd_args(text)
    segments = text.split("$(")
    parts = [segments[0]] if segments[0] else []
    for seg in segments[1:]:
        close_idx = seg.find(")")
        if close_idx < 0:
            parts.append("$(" + seg)
            continue
        body = seg[:close_idx]
        tail = seg[close_idx + 1:]
        space_idx = body.find(" ")
        macro = body[:space_idx] if space_idx > 0 else ""
        arg = body[space_idx + 1:].strip() if space_idx > 0 else ""
        if macro in ("location", "exe") and arg:
            parts.append(_resolve_macro(ctx, macro, arg))
        else:
            parts.append("$(" + body + ")")
        if tail:
            parts.append(tail)
    if len(parts) == 1:
        return parts[0] if type(parts[0]) != "string" else cmd_args(parts[0])
    return cmd_args(parts, delimiter = "")

def _resolve_macro(ctx, macro, arg):
    if macro == "exe" and arg in ctx.attrs._exe_deps:
        dep = ctx.attrs._exe_deps[arg]
        if RunInfo in dep:
            return cmd_args(dep[RunInfo], delimiter = " ")
        return cmd_args(dep[DefaultInfo].default_outputs[0], hidden = dep[DefaultInfo].default_outputs)
    if arg in ctx.attrs._location_deps:
        dep = ctx.attrs._location_deps[arg]
        return cmd_args(dep[DefaultInfo].default_outputs[0], hidden = dep[DefaultInfo].default_outputs)
    for src in getattr(ctx.attrs, "srcs", []):
        if src.short_path == arg or src.short_path.endswith("/" + arg):
            return cmd_args(src)
    fail("unresolved $(" + macro + " " + arg + ") on " + str(ctx.label))

def _append_cxx_spec(spec_lines, cxx_tc):
    if cxx_tc.cc:
        spec_lines.append(_tsv_line("CC", cxx_tc.cc))
    if cxx_tc.cxx:
        spec_lines.append(_tsv_line("CXX", cxx_tc.cxx))
    if cxx_tc.ar:
        spec_lines.append(_tsv_line("AR", cxx_tc.ar))

def _artifact_name(crate_type, crate_name, metadata_hash, target):
    target_str = target or ""
    is_macos = "darwin" in target_str or "macos" in target_str
    is_windows = "windows" in target_str
    if crate_type == "bin":
        return crate_name + (".exe" if is_windows else "")
    if crate_type in ("proc-macro", "cdylib", "dylib"):
        ext = ".dll" if is_windows else (".dylib" if is_macos else ".so")
        prefix = "" if is_windows else "lib"
        return prefix + crate_name + "-" + metadata_hash + ext
    return "lib" + crate_name + "-" + metadata_hash + ".rlib"

def _metadata_hash(label):
    # Compact 16-hex deterministic FNV-1a 64-bit hash keeps rustc CGU filenames well under Windows MAX_PATH.
    raw = (getattr(label, "repo", "") or "") + "//" + label.package + ":" + label.name
    h = 0xcbf29ce484222325
    mask = 0xffffffffffffffff
    for cp in raw.codepoints():
        h = ((h ^ cp) * 0x100000001b3) & mask
    digits = "0123456789abcdef"
    out = []
    for shift in range(60, -1, -4):
        out.append(digits[(h >> shift) & 15])
    return "h" + "".join(out)

def _tsv_line(key, value):
    return cmd_args(key, value, delimiter = "\t")
