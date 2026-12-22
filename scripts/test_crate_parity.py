from pathlib import Path
import tomllib
import unittest

RUST = Path(__file__).resolve().parent.parent / 'src-tauri'
APP = tomllib.loads((RUST / 'Cargo.toml').read_text())
MEMBERS = {name: tomllib.loads((RUST / name / 'Cargo.toml').read_text()) for name in APP['workspace']['members']}
DEPENDENCY_TABLES = ('dependencies', 'dev-dependencies', 'build-dependencies')
EVERY_LINT = ('pedantic', 'nursery')


def crates_seen_by(manifest):
    """The crates a member's code can name, spelled as its code spells them."""
    tables = [manifest, *manifest.get('target', {}).values()]
    named = {name for table in tables for kind in DEPENDENCY_TABLES for name in table.get(kind, {})}

    return {'std', *(name.replace('-', '_') for name in named)}


def bans_in(clippy):
    return {ban['path']: ban['reason'] for ban in clippy['disallowed-methods']}


def bans_missing(shared, own, seen):
    """The bans `shared` holds that `own` leaves out or words differently, among the crates `seen`."""
    return sorted(path for path, reason in shared.items() if path.split('::')[0] in seen and own.get(path) != reason)


def denies_every_lint(manifest):
    lints = manifest.get('lints', {})
    if lints.get('workspace'):
        return True

    clippy = lints.get('clippy', {})
    return all(clippy.get(group, {}).get('level') == 'deny' for group in EVERY_LINT)


class CrateParity(unittest.TestCase):
    def test_every_crate_denies_every_lint(self):
        lax = [name for name, manifest in {'trunk': APP, **MEMBERS}.items() if not denies_every_lint(manifest)]

        self.assertEqual(lax, [], 'these crates compile without the lints the others are held to; give each '
                                  '`[lints] workspace = true`')

    def test_a_crates_own_clippy_file_keeps_the_shared_bans(self):
        shared = bans_in(tomllib.loads((RUST / 'clippy.toml').read_text()))
        for name, manifest in MEMBERS.items():
            path = RUST / name / 'clippy.toml'
            if not path.is_file():
                continue

            with self.subTest(crate=name):
                missing = bans_missing(shared, bans_in(tomllib.loads(path.read_text())), crates_seen_by(manifest))

                self.assertEqual(missing, [], f"clippy reads a crate's own clippy.toml in place of the shared one, so "
                                              f'copy these from src-tauri/clippy.toml into {name}/clippy.toml')

    def test_the_library_is_built_as_an_rlib_alone(self):
        self.assertEqual(APP['lib']['crate-type'], ['rlib'],
                         'any other crate type makes the dev, test and bundle builds overwrite one copy of the '
                         'library and recompile it at every switch (docs/build-environment.md)')

    def test_a_ban_left_out_or_reworded_is_missing(self):
        shared = {'git2::a': 'why', 'git2::b': 'why', 'std::c': 'why'}

        self.assertEqual(bans_missing(shared, {'git2::a': 'why', 'git2::b': 'other'}, {'std', 'git2'}),
                         ['git2::b', 'std::c'])

    def test_a_ban_on_a_crate_the_member_cannot_name_is_not_missing(self):
        self.assertEqual(bans_missing({'tauri::a': 'why'}, {}, {'std', 'git2'}), [])

    def test_a_crate_sees_its_dependencies_of_every_kind_and_target(self):
        manifest = {
            'dependencies': {'futures-core': '1'},
            'dev-dependencies': {'tempfile': '3'},
            'target': {'cfg(unix)': {'dependencies': {'rustix': '1'}}},
        }

        self.assertEqual(crates_seen_by(manifest), {'std', 'futures_core', 'tempfile', 'rustix'})

    def test_a_crate_with_no_lints_or_half_of_them_is_lax(self):
        self.assertFalse(denies_every_lint({}))
        self.assertFalse(denies_every_lint({'lints': {'clippy': {'pedantic': {'level': 'deny'}}}}))


if __name__ == '__main__':
    unittest.main()
