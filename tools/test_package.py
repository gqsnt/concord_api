"""README consumers must use the literal local source or exact release version."""

import tempfile
import unittest
from pathlib import Path

from package import Failed, quickstart


class QuickstartTests(unittest.TestCase):
    def test_allowed_and_rejected_dependency_forms(self):
        with tempfile.TemporaryDirectory() as directory:
            readme = Path(directory) / 'README.md'
            for declaration in (
                '{ path = "../concord_api/concord-api" }',
                '"5.0.0"', '"=5.0.0"', '{ version = "5.0.0" }',
            ):
                sample = f'```toml\n[dependencies]\nconcord-api = {declaration}\n```\n\n## Quick start\n\n```rust\nfn main() {{}}\n```\n'
                readme.write_text(sample)
                dependency, source = quickstart(readme, '5.0.0')
                self.assertIn(declaration, dependency)
                self.assertEqual(source, 'fn main() {}\n')
            for declaration in ('"4.0.0"', '"*"', '{ path = "../wrong" }', '{ git = "https://example.test/other" }'):
                readme.write_text(f'```toml\n[dependencies]\nconcord-api = {declaration}\n```\n\n## Quick start\n\n```rust\nfn main() {{}}\n```\n')
                with self.assertRaises(Failed):
                    quickstart(readme, '5.0.0')


if __name__ == '__main__':
    unittest.main()
