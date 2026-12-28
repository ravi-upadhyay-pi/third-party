#!/bin/sh
# Merges Rust's `rustc` and `rust-std` release archives into one self-contained sysroot directory,
# stripping the two-level installer prefix and omitting `share/` docs and manpages.
set -eu
rustc_archive="$1"
std_archive="$2"
out_dir="$3"
rustc_prefix="$4"
std_prefix="$5"
mkdir -p "$out_dir"
tar -xJf "$rustc_archive" --strip-components=2 -C "$out_dir" "$rustc_prefix/bin" "$rustc_prefix/lib" "$rustc_prefix/libexec"
tar -xJf "$std_archive" --strip-components=2 -C "$out_dir" "$std_prefix/lib"
