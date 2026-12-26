import platform
import re
import subprocess
import tomllib
import unittest

from repository_sources import ROOT

PINS = tomllib.loads((ROOT / 'mise.toml').read_text())['tools']


class ToolPins(unittest.TestCase):
    def test_every_file_that_names_a_rust_names_the_same_one(self):
        override = tomllib.loads((ROOT / 'rust-toolchain.toml').read_text())['toolchain']['channel']
        released = re.findall(r'^ *toolchain: *(\S+)$', (ROOT / '.github/workflows/release.yml').read_text(),
                              re.MULTILINE)

        self.assertEqual({'mise.toml': [PINS['rust']], 'release.yml': released},
                         {'mise.toml': [override], 'release.yml': [override]},
                         'the version in rust-toolchain.toml outranks both, so a build would run on it with the '
                         'targets and caches of the other')

    def test_the_node_on_path_is_the_pinned_one(self):
        running = subprocess.run(['node', '--version'], check=True, capture_output=True, text=True, timeout=30).stdout

        self.assertEqual(running.strip(), f'v{PINS["node"]}',
                         'the tests run on whatever node is first on PATH, so another one runs them on a different V8 '
                         'here than in CI; run the recipe through mise')

    def test_the_python_on_path_is_the_pinned_one(self):
        self.assertEqual(platform.python_version(), PINS['python'],
                         'the guards and the mutation sweep are Python, and an older one lacks what they import; run '
                         'the recipe through mise')


if __name__ == '__main__':
    unittest.main()
