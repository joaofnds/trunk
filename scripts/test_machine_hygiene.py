import ast
from pathlib import Path
import re
import shlex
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


# The subcommands that compile in the profiles the gate builds. `cargo bench` compiles in the bench profile, apart
# from everything the gate builds. `cargo run` takes one package, so its copy is kept beside the gate's, and it costs
# its compile again only once `target-sweep` removes it unread: the first `cargo run -p trunk-fixtures` compiled 22
# crates, git2 among them, in 3.8s.
BUILDS = {'build', 'test', 'nextest', 'clippy', 'check'}
GLOBALS_WITH_A_VALUE = {'--explain', '--color', '-C', '--config', '-Z'}
NARROWING = ('-p', '--package', '--exclude')
GATES_TARGET = {'{{target}}', '$TARGET', '${TARGET}'}
READABLE = ('.sh', '.py')


def commands(name, text):
    """The commands that name cargo in a justfile, shell script or Python script, each as its words. A Python script's
    command is a list or tuple, where a word that is not a string reads as `<expression>`."""
    if name.endswith('.py'):
        return [[element.value if isinstance(element, ast.Constant) and isinstance(element.value, str)
                 else '<expression>' for element in node.elts]
                for node in ast.walk(ast.parse(text)) if isinstance(node, (ast.List, ast.Tuple))]
    text = re.sub(r'\{\{\s*(\w+)\s*\}\}', r'{{\1}}', text.replace('\\\n', ' '))

    return [command for line in text.splitlines() if 'cargo' in line for command in shell_commands(line)]


def shell_commands(line):
    """The commands on one shell line, which `;`, `&`, `&&`, `||` and `|` end."""
    words = shlex.shlex(line, posix=True, punctuation_chars=True)
    words.whitespace_split = True
    found = [[]]
    for word in words:
        if set(word) <= set(';&|'):
            found.append([])
        else:
            found[-1].append(word)

    return [command for command in found if command]


def build_arguments(words):
    """The words after the subcommand of a cargo command that compiles, or `None` when `words` runs no such
    command."""
    if 'cargo' not in words:
        return None
    rest = iter(words[words.index('cargo') + 1:])
    for word in rest:
        if word in GLOBALS_WITH_A_VALUE:
            next(rest, None)
        elif not word.startswith(('-', '+')):
            return list(rest) if word in BUILDS else None

    return None


def target_directory(arguments):
    """The target directory `arguments` name, or `None` when they name none."""
    for word, after in zip(arguments, [*arguments[1:], None]):
        if word == '--target-dir':
            return after
        if word.startswith('--target-dir='):
            return word.partition('=')[2]

    return None


def builds_part_of_the_workspace(words):
    """Whether `words` compiles into the gate's target directory with fewer packages than the workspace selected."""
    arguments = build_arguments(words)
    if arguments is None:
        return False
    target = target_directory(arguments)
    if target is not None and target not in GATES_TARGET:
        return False
    narrowed = any(word in NARROWING or word.startswith(tuple(f'{flag}=' for flag in NARROWING))
                   for word in arguments)

    return narrowed or not {'--workspace', '{{workspace}}'} & set(arguments)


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
        scripts = [(name, content.decode()) for name, content in tracked_sources()
                   if name == 'justfile' or (name.startswith('scripts/') and name.endswith(READABLE))]

        builds = [(name, ' '.join(words)) for name, text in scripts for words in commands(name, text)
                  if builds_part_of_the_workspace(words)]

        self.assertEqual(builds, [], SPLIT_FEATURES)

    def test_no_script_the_guard_cannot_read_builds(self):
        unread = [name for name, content in tracked_sources()
                  if name.startswith('scripts/') and not name.endswith(READABLE)
                  and re.search(rb'\bcargo\W+(?:build|test|nextest|clippy|check)\b', content)]

        self.assertEqual(unread, [], 'a cargo build in a script of this kind escapes the workspace check above, '
                                     'so read its commands in `commands` first')

    def test_the_justfiles_workspace_selects_the_workspace(self):
        definition = re.search(r'^workspace := (.*)$', (ROOT / 'justfile').read_text(), re.MULTILINE)

        self.assertIn('--workspace', definition.group(1))

    def test_a_build_of_part_of_the_workspace_is_found(self):
        rows = {
            'one package\'s example': 'cargo build --manifest-path m --example app_host',
            'a test': 'cargo test --test test_graph',
            'nextest': 'cargo nextest run',
            'clippy': 'cargo clippy --lib',
            'a check': 'cargo check',
            'a global option first': 'cargo --locked build',
            'a global option with a value first': 'cargo --config k=v build',
            'the workspace less a package': 'cargo build --workspace --exclude trunk-tui',
            'the workspace and a package': 'cargo test --workspace -p trunk',
            'the gate\'s own target named': 'cargo build --target-dir {{target}} --example app_host',
        }
        for name, command in rows.items():
            with self.subTest(name):
                self.assertTrue(builds_part_of_the_workspace(shlex.split(command)))

    def test_a_build_of_the_workspace_or_into_another_target_is_not(self):
        rows = {
            'the workspace': 'cargo build --workspace --example app_host',
            'the justfile\'s workspace': 'cargo test {{workspace}} --benches --no-run',
            'a target of its own': 'cargo build --target-dir "{{target}}/drive-build" --bin trunk',
            'a run': 'cargo run -p trunk-tui',
            'a bench': 'cargo bench',
            'no cargo': 'echo build',
        }
        for name, command in rows.items():
            with self.subTest(name):
                self.assertFalse(builds_part_of_the_workspace(shlex.split(command)))

    def test_commands_joins_continued_lines_and_drops_comments(self):
        script = '# `cargo test` runs them serially\ncargo test --quiet \\\n\t--test test_graph\n'

        self.assertEqual(commands('scripts/x.sh', script), [['cargo', 'test', '--quiet', '--test', 'test_graph']])

    def test_commands_splits_a_line_where_one_command_ends(self):
        script = 'cargo build -p trunk-tui && cargo build --workspace\n'

        self.assertEqual(commands('scripts/x.sh', script),
                         [['cargo', 'build', '-p', 'trunk-tui'], ['cargo', 'build', '--workspace']])

    def test_commands_reads_a_python_scripts_lists_of_words(self):
        script = 'COMMAND = ["cargo", "test", str(ROOT), "--test", "test_graph"]\n'

        self.assertEqual(commands('scripts/x.py', script),
                         [['cargo', 'test', '<expression>', '--test', 'test_graph']])


if __name__ == '__main__':
    unittest.main()
