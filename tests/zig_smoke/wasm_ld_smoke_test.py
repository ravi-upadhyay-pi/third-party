#!/usr/bin/env python3
"""Verifies `//zig:zig` and `//zig:wasm_ld` run hermetically from any working directory."""

from __future__ import annotations

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ZIG_BIN = Path(sys.argv[1])
WASM_LD_BIN = Path(sys.argv[2])
BUILD_ACTION_VERSION_OUT = Path(sys.argv[3])


class ZigWasmLdSmokeTest(unittest.TestCase):
    def test_zig_version_reports_pinned_release(self) -> None:
        # Act: run the materialized zig binary directly.
        result = subprocess.run(
            [str(ZIG_BIN), "version"],
            capture_output=True,
            text=True,
            timeout=30,
        )

        # Assert: exit cleanly and report the pinned Zig release.
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertRegex(result.stdout.strip(), r"^0\.17\.1$")

    def test_wasm_ld_in_build_action_prints_lld_version(self) -> None:
        # Act: read the version captured inside the Buck2 build action.
        output = BUILD_ACTION_VERSION_OUT.read_text(encoding="utf-8")

        # Assert: DefaultInfo materialized the sibling zig binary for the build action.
        self.assertIn("LLD ", output)

    def test_wasm_ld_from_project_root_prints_lld_version(self) -> None:
        # Act: invoke the generated wasm-ld wrapper with a minimal environment.
        result = subprocess.run(
            [str(WASM_LD_BIN), "--version"],
            env={"PATH": "/usr/bin:/bin"},
            capture_output=True,
            text=True,
            timeout=30,
        )

        # Assert: wrapper delegates to Zig's bundled LLD WebAssembly linker.
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("LLD ", result.stdout)

    def test_wasm_ld_from_isolated_cwd_prints_lld_version(self) -> None:
        # Arrange: resolve wrapper to an absolute path and run outside the Buck2 root.
        abs_wrapper = WASM_LD_BIN.resolve()

        with tempfile.TemporaryDirectory(prefix="zig_wasm_ld_cwd_") as tmpdir:
            # Act: execute wrapper from an unrelated directory without HOME set.
            result = subprocess.run(
                [str(abs_wrapper), "--version"],
                cwd=tmpdir,
                env={"PATH": "/usr/bin:/bin"},
                capture_output=True,
                text=True,
                timeout=30,
            )

        # Assert: wrapper still locates its sibling zig binary and prints LLD version.
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("LLD ", result.stdout)


if __name__ == "__main__":
    unittest.main(argv=[sys.argv[0]])
