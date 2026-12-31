"""Cargo-oriented wrapper macros translating platform dicts and buildscript macros for Weld."""

load(":defs.bzl", "rust_binary", "rust_library")

_PLATFORM_CONSTRAINTS = {
    "linux-x86_64": "@weld//platforms:linux_x86_64",
    "linux-arm64": "@weld//platforms:linux_arm64",
    "macos-x86_64": "@weld//platforms:macos_x86_64",
    "macos-arm64": "@weld//platforms:macos_arm64",
}

def _cargo_rust_library(platform = None, **kwargs):
    normalized = _normalize_cargo_kwargs(kwargs, platform)
    rust_library(**normalized)

def _cargo_rust_binary(platform = None, **kwargs):
    normalized = _normalize_cargo_kwargs(kwargs, platform)
    rust_binary(**normalized)

def _normalize_cargo_kwargs(kwargs, platform):
    result = dict(kwargs)
    _extract_cargo_macros(result)
    result["rustc_flags"] = ["--cap-lints=allow"] + list(result.get("rustc_flags", []))
    base_flags = result.get("rustc_flags")
    if base_flags == None:
        result["rustc_flags"] = ["--cap-lints=allow"]
    elif type(base_flags) == "list":
        result["rustc_flags"] = ["--cap-lints=allow"] + list(base_flags)
    else:
        result["rustc_flags"] = ["--cap-lints=allow"] + base_flags
    if platform:
        normalized_platform = {}
        for plat_name, plat_attrs in platform.items():
            if plat_name not in _PLATFORM_CONSTRAINTS:
                fail("unknown cargo platform key '" + plat_name + "'")
            plat_copy = dict(plat_attrs)
            _extract_cargo_macros(plat_copy)
            normalized_platform[plat_name] = plat_copy
        _merge_platform_attrs(result, normalized_platform)
    return result

def _extract_cargo_macros(kwargs):
    explicit = kwargs.get("buildscript")
    raw_env = kwargs.get("env")
    raw_flags = kwargs.get("rustc_flags")
    out_dir_target = None
    if type(raw_env) == "dict":
        env = dict(raw_env)
        out_dir_val = env.get("OUT_DIR")
        if type(out_dir_val) == "string":
            out_dir_target = _parse_subtarget_macro(out_dir_val, "$(location ", "[out_dir])")
        manifest_val = env.get("CARGO_MANIFEST_DIR")
        if type(manifest_val) == "string" and "$(" not in manifest_val and "manifest_dir" not in kwargs:
            env.pop("CARGO_MANIFEST_DIR")
            kwargs["manifest_dir"] = manifest_val
            kwargs["env"] = env
        if out_dir_target != None:
            env.pop("OUT_DIR")
            kwargs["env"] = env
    flags_target = None
    if type(raw_flags) == "list":
        remaining_flags = []
        for flag in raw_flags:
            parsed = _parse_subtarget_macro(flag, "@$(location ", "[rustc_flags])") if type(flag) == "string" else None
            if parsed != None:
                flags_target = _require_same_target(flags_target, parsed)
                continue
            remaining_flags.append(flag)
        if flags_target != None:
            kwargs["rustc_flags"] = remaining_flags
    resolved = _require_same_target(explicit, out_dir_target)
    resolved = _require_same_target(resolved, flags_target)
    if resolved != None:
        kwargs["buildscript"] = resolved

def _parse_subtarget_macro(value, prefix, suffix):
    if not value.startswith(prefix) or not value.endswith(suffix):
        return None
    return value[len(prefix):len(value) - len(suffix)]

def _require_same_target(existing, candidate):
    if candidate == None:
        return existing
    if existing != None and existing != candidate:
        fail("conflicting buildscript targets: '" + existing + "' vs '" + candidate + "'")
    return candidate

def _merge_platform_attrs(kwargs, platform):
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

cargo = struct(
    rust_library = _cargo_rust_library,
    rust_binary = _cargo_rust_binary,
)
