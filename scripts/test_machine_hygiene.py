from pathlib import Path
import re
import subprocess
import tomllib
import unittest

ROOT = Path(__file__).resolve().parent.parent
SELF = Path(__file__).resolve().relative_to(ROOT).as_posix()

DISPLAY_CONFIGURATION = 'macOS keeps the arrangement and modes a tool gives a display after the tool exits'
COLORSYNC = 'ColorSync keeps every device registered with it, and the profiles it was given, across reboots'
SYSTEM_SETTING = 'a system setting a tool changes stays changed after the tool exits'
GLOBAL_GIT = 'git configuration outside the repository changes git for every repository the user has'
DEBUG_INFO = ('on macOS rustc keeps a build\'s object files for their debug info, under new names at every build, '
              'and deletes none, so the target grows without bound')
SPLIT_FEATURES = ('cargo resolves features across the packages one command selects, and the terminal app turns on '
                  'features the application leaves off, so a build that selects fewer packages than the workspace '
                  'compiles a second copy of every crate the two resolve differently, beside the copy the gate built')

LASTING_STATE = {
    'CGVirtualDisplay': 'WindowServer keeps every virtual display it is shown until it restarts, with a backstop window '
                        'and a color timer that stalls its main thread, and ColorSync, Spaces and the display '
                        'preferences keep its identity after a reboot (scripts/diff-scroll/README.md)',
    'CGBeginDisplayConfiguration': DISPLAY_CONFIGURATION,
    'CGConfigureDisplay': DISPLAY_CONFIGURATION,
    'CGDisplaySetDisplayMode': DISPLAY_CONFIGURATION,
    'ColorSyncRegisterDevice': COLORSYNC,
    'ColorSyncDeviceSetCustomProfiles': COLORSYNC,
    'lsregister': 'LaunchServices keeps a registration after its bundle is gone',
    'hdiutil attach': 'a disk image stays mounted after the tool exits, and LaunchServices records every app on it',
    'launchctl': 'a launch agent a tool loads outlives the tool and starts again at every login',
    'tccutil': 'tccutil withdraws privacy permissions the user granted, and only the user can grant them again',
    'defaults write': 'a preference a tool writes stays in the user\'s preferences after the tool exits',
    'defaults delete': 'a preference a tool deletes is gone from the user\'s preferences for good',
    'pmset': SYSTEM_SETTING,
    'systemsetup': SYSTEM_SETTING,
    'networksetup': SYSTEM_SETTING,
    'killall': 'killall stops every process with the name, the installed Trunk the user is running included',
    'config --global': GLOBAL_GIT,
    'config --system': GLOBAL_GIT,
}

# The one place Trunk itself leaves lasting state, because the user turned it on and it is
# meant to outlive the app: what a call may be in, and why. A tool or test still may not.
DIRECTED = {
    ('launchctl', 'src-tauri/src/sharing/mac.rs'):
        'the Sharing setting loads its launch agent when the user turns sharing on and boots it out when they turn '
        'it off (docs/decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md)',
}


def tracked_sources():
    listed = subprocess.run(['git', 'ls-files', '-z'], cwd=ROOT, check=True, capture_output=True, timeout=30).stdout
    for name in listed.decode().split('\0'):
        if name and name != SELF and not name.endswith('.md'):
            path = ROOT / name
            if path.is_file():
                yield name, path.read_bytes()


TESTS = b'#[cfg(test)]'


def lasting_users(call, sources, directed):
    """The sources that make `call`. A source `directed` names for it is exempt only in its shipped code, the text
    before its tests, since a test is a tool too."""
    users = []
    for name, content in sources:
        if (call, name) in directed:
            content = content.partition(TESTS)[2]
        if call.encode() in content:
            users.append(name)

    return users


CARGO_BUILD = re.compile(r'\bcargo (?:build|test|nextest run|clippy|check)\b')


def builds_of_part_of_the_workspace(justfile):
    """The justfile's cargo builds into the gate's target directory that select fewer packages than the workspace.
    `cargo run` takes one package and has no other way to run, so it is not among them."""
    return [line.strip() for line in justfile.splitlines()
            if not line.lstrip().startswith('#') and CARGO_BUILD.search(line)
            and not any(selects in line for selects in ('--workspace', '{{workspace}}', '--target-dir'))]


def debug_settings(profiles):
    settings = {}
    for name, profile in profiles.items():
        overrides = {f'{name}.package.{package}': table for package, table in profile.get('package', {}).items()}
        overrides[f'{name}.build-override'] = profile.get('build-override', {})
        for table_name, table in [(name, profile), *overrides.items()]:
            if 'debug' in table:
                settings[table_name] = table['debug']

    return settings


class MachineHygiene(unittest.TestCase):
    def test_no_tool_leaves_machine_state_that_outlives_it(self):
        sources = list(tracked_sources())
        for call, consequence in LASTING_STATE.items():
            with self.subTest(call):
                self.assertEqual(lasting_users(call, sources, DIRECTED), [], consequence)

    def test_every_directed_use_is_still_there(self):
        sources = dict(tracked_sources())
        for call, name in DIRECTED:
            with self.subTest(f'{call} in {name}'):
                shipped = sources.get(name, b'').partition(TESTS)[0]

                self.assertIn(call.encode(), shipped, 'an exemption nothing uses would admit the next one')

    def test_a_directed_source_is_exempt_in_its_shipped_code_alone(self):
        directed = {('launchctl', 'src/agent.rs'): 'the agent loads its job'}
        shipped = b'Command::new("/bin/launchctl")\n'

        users = lasting_users('launchctl', [('src/agent.rs', shipped + TESTS + b'\nmod tests {}\n'),
                                            ('scripts/elsewhere.sh', shipped)], directed)

        self.assertEqual(users, ['scripts/elsewhere.sh'])

    def test_a_directed_source_is_not_exempt_in_its_tests(self):
        directed = {('launchctl', 'src/agent.rs'): 'the agent loads its job'}
        shipped = b'Command::new("/bin/launchctl")\n'

        users = lasting_users('launchctl', [('src/agent.rs', shipped + TESTS + b'\nmod tests { ' + shipped + b' }\n')],
                              directed)

        self.assertEqual(users, ['src/agent.rs'])

    def test_no_build_makes_debug_info(self):
        profiles = tomllib.loads((ROOT / 'src-tauri' / 'Cargo.toml').read_text()).get('profile', {})

        settings = debug_settings(profiles)

        self.assertIs(settings.get('dev'), False, DEBUG_INFO)
        self.assertEqual({name: value for name, value in settings.items() if value is not False}, {}, DEBUG_INFO)

    def test_debug_settings_reads_overrides_and_every_profile(self):
        profiles = {'dev': {'debug': False, 'debug-assertions': True, 'package': {'git': {'debug': True}}},
                    'test': {'debug': 1, 'build-override': {'debug': 'line-tables-only'}}}

        settings = debug_settings(profiles)

        self.assertEqual(settings, {'dev': False, 'dev.package.git': True, 'test': 1,
                                    'test.build-override': 'line-tables-only'})

    def test_every_build_into_the_gates_target_selects_the_workspace(self):
        justfile = (ROOT / 'justfile').read_text()

        self.assertEqual(builds_of_part_of_the_workspace(justfile), [], SPLIT_FEATURES)

    def test_builds_of_part_of_the_workspace_skips_runs_comments_and_their_own_target(self):
        justfile = ('# `cargo test` runs them serially\n'
                    'part:\n    cargo build --manifest-path {{manifest}} --example app_host\n'
                    'named:\n    cargo build {{workspace}} --example app_host\n'
                    'flag:\n    cargo nextest run --workspace\n'
                    'own:\n    cargo build --target-dir "{{target}}/drive-build" --bin trunk\n'
                    'run:\n    cargo run -p trunk-tui\n')

        builds = builds_of_part_of_the_workspace(justfile)

        self.assertEqual(builds, ['cargo build --manifest-path {{manifest}} --example app_host'])


if __name__ == '__main__':
    unittest.main()
