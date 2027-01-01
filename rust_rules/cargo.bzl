"""Cargo-oriented wrapper macros translating platform dicts and buildscript macros for Weld."""

load(":defs.bzl", "merge_platform_attrs", "rust_binary", "rust_library")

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
            plat_copy = dict(plat_attrs)
            _extract_cargo_macros(plat_copy)
            normalized_platform[plat_name] = plat_copy
        merge_platform_attrs(result, normalized_platform)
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

cargo = struct(
    rust_library = _cargo_rust_library,
    rust_binary = _cargo_rust_binary,
)
