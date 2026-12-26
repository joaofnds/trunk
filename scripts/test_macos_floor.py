import json
import re
import tomllib
import unittest

from repository_sources import ROOT

RELEASE_NAMES = {'13': 'ventura', '14': 'sonoma', '15': 'sequoia', '26': 'tahoe', '27': 'golden_gate'}


def bundled_floor():
    """The oldest macOS the shipped app opens on."""
    return json.loads((ROOT / 'src-tauri/tauri.conf.json').read_text())['bundle']['macOS']['minimumSystemVersion']


class MacosFloor(unittest.TestCase):
    def test_every_cargo_build_targets_the_floor_of_the_bundle(self):
        exported = tomllib.loads((ROOT / '.cargo/config.toml').read_text())['env']['MACOSX_DEPLOYMENT_TARGET']

        self.assertEqual(exported, bundled_floor(),
                         'tauri build exports the floor in tauri.conf.json and every other build takes the one in '
                         '.cargo/config.toml, so with two values each switch between `just dev-app` and another build '
                         'recompiles the C dependencies and all that is built on them (docs/build-environment.md)')

    def test_the_cask_names_the_release_of_the_floor(self):
        casked = re.findall(r'^ *depends_on macos: :(\w+)$', (ROOT / 'scripts/homebrew-cask.sh').read_text(),
                            re.MULTILINE)

        self.assertEqual(casked, [RELEASE_NAMES[bundled_floor().partition('.')[0]]],
                         'Homebrew names a floor by its release alone, and one older than the bundle\'s makes brew '
                         'install an app that macOS then refuses to open')


if __name__ == '__main__':
    unittest.main()
