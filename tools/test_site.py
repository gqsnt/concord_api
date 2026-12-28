"""The Pages artifact must keep reading links local and pin source evidence."""

import subprocess
import tempfile
import unittest
from pathlib import Path

# Python's standard-library site module is already imported; load our tool by path.
import importlib.util

spec = importlib.util.spec_from_file_location("concord_site", Path(__file__).with_name("site.py"))
site = importlib.util.module_from_spec(spec)
spec.loader.exec_module(site)


class SiteTests(unittest.TestCase):
    def test_links_stay_local_or_pin_source(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            docs = root / "docs"
            docs.mkdir()
            source = docs / "design.html"
            source.touch()
            (docs / "guide.html").touch()
            (root / "example.rs").touch()
            subprocess.run(["git", "init", "-q"], cwd=root, check=True)
            subprocess.run(["git", "add", "example.rs"], cwd=root, check=True)
            revision = "a" * 40
            content = ('<a href="guide.html#example">Guide</a>'
                       '<a href="../example.rs#L1">Source</a>'
                       '<a href="#local">Local</a>'
                       '<a href="https://example.com">External</a>')
            rendered = site.rewrite(root, source, content, revision)
            self.assertIn('href="guide.html#example"', rendered)
            self.assertIn(f'href="{site.GITHUB}/blob/{revision}/example.rs#L1"', rendered)
            self.assertIn('href="#local"', rendered)
            self.assertIn('href="https://example.com"', rendered)
            with self.assertRaisesRegex(ValueError, "missing link target"):
                site.rewrite(root, source, '<a href="missing.md">Missing</a>', revision)

    def test_incomplete_artifact_fails(self):
        with self.assertRaisesRegex(ValueError, "invalid published link"):
            site.verify({"index.html": '<a href="guide.html">Read</a>'})

    def test_missing_and_duplicate_anchors_fail(self):
        with self.assertRaisesRegex(ValueError, "invalid published anchor"):
            site.verify({"index.html": '<a href="#absent">Missing</a>'})
        with self.assertRaisesRegex(ValueError, "duplicate HTML id"):
            site.verify({"index.html": '<h1 id="same">A</h1><h2 id="same">B</h2>'})

    def test_cross_document_anchors(self):
        self.assertEqual(site.verify({
            "index.html": '<a href="guide.html#example">Read</a>',
            "guide.html": '<h1 id="example">Example</h1><a href="index.html">Home</a>',
        }), 2)


if __name__ == "__main__":
    unittest.main()
