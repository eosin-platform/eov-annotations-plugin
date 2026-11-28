#!/usr/bin/env python3

from __future__ import annotations

import io
import os
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest.mock import patch

from eov_ref import RefError, configured_ref, main, release_ref

ROOT = Path(__file__).resolve().parents[1]


def write_cargo(root: Path, ref: str | None) -> None:
    metadata = "" if ref is None else f'\n[package.metadata.eov]\nref = "{ref}"\n'
    (root / "Cargo.toml").write_text(
        f'[package]\nname = "plugin"\nversion = "1.0.0"\n{metadata}', encoding="utf-8"
    )


def run(root: Path, *args: str, eov_ref: str | None = None) -> tuple[int, str]:
    stdout = io.StringIO()
    environment = {key: value for key, value in os.environ.items() if key != "EOV_REF"}
    if eov_ref is not None:
        environment["EOV_REF"] = eov_ref
    with patch.dict(os.environ, environment, clear=True):
        with redirect_stdout(stdout), redirect_stderr(io.StringIO()):
            status = main(["--root", str(root), *args])
    return status, stdout.getvalue()


class EovRefTests(unittest.TestCase):
    def test_this_plugin_pins_an_exact_eov_for_releases(self) -> None:
        self.assertEqual(release_ref(ROOT), configured_ref(ROOT))

    def test_ci_takes_the_configured_ref_or_the_override(self) -> None:
        with tempfile.TemporaryDirectory() as temporary_directory:
            root = Path(temporary_directory)
            write_cargo(root, "v1.1.0")
            self.assertEqual(run(root), (0, "ref=v1.1.0\n"))
            self.assertEqual(run(root, eov_ref="master"), (0, "ref=master\n"))
            self.assertEqual(run(root, eov_ref="bad ref")[0], 1)

    def test_releases_need_an_eov_tag_or_commit(self) -> None:
        with tempfile.TemporaryDirectory() as temporary_directory:
            root = Path(temporary_directory)
            for ref in ("v1.1.1", "v1.2.0-rc.1", "a" * 40):
                write_cargo(root, ref)
                self.assertEqual(run(root, "--release"), (0, f"ref={ref}\n"))
            # A release never follows a branch, and ignores the CI override.
            write_cargo(root, "master")
            self.assertEqual(run(root, "--release", eov_ref="v1.1.1")[0], 1)
            with self.assertRaisesRegex(RefError, "exact eov"):
                release_ref(root)
            write_cargo(root, "v1.1.1")
            self.assertEqual(run(root, "--release", eov_ref="master"), (0, "ref=v1.1.1\n"))
            write_cargo(root, None)
            with self.assertRaisesRegex(RefError, "no \\[package.metadata.eov\\] ref"):
                release_ref(root)


if __name__ == "__main__":
    unittest.main()
