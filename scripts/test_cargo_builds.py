import ast
import json
import re
import shlex
import subprocess
import tomllib
import unittest

from repository_sources import ROOT, repository_sources

DEBUG_INFO = ('on macOS rustc keeps a build\'s object files for their debug info, under new names at every build, '
              'and deletes none, so the target grows without bound')
SPLIT_FEATURES = ('cargo resolves features across the packages one command selects, and the terminal app turns on '
                  'features the application leaves off, so a build that selects fewer packages than the workspace '
                  'compiles a second copy of every crate the two resolve differently, beside the copy the gate built')

# The subcommands that compile in the profiles the gate builds. `cargo bench` compiles in the bench profile, apart
# from everything the gate builds. `cargo run` takes one package, so its copy is kept beside the gate's, and it costs
# its compile again only once `target-sweep` removes it unread: the first `cargo run -p trunk-fixtures` compiled 22
# crates, git2 among them, in 3.8s.
BUILDS = {'build', 'test', 'nextest', 'clippy', 'check'}
GLOBALS_WITH_A_VALUE = {'--explain', '--color', '-C', '--config', '-Z'}
NARROWING = ('-p', '--package', '--exclude')
COMPILES = re.compile(r'\bcargo (?:build|test|nextest|clippy|check|run|bench|llvm-cov)\b|\btauri (?:dev|build)\b')
SWEEP = 'target-sweep'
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


def recipes():
    """Each recipe of the justfile, as `just` reads it."""
    dump = subprocess.run(['just', '--dump', '--dump-format', 'json'], cwd=ROOT, check=True, capture_output=True,
                          text=True, timeout=30).stdout

    return json.loads(dump)['recipes']


def compiles(recipe):
    lines = (''.join(part for part in line if isinstance(part, str)) for line in recipe['body'])

    return any(COMPILES.search(line) for line in lines)


def sweeps_first(name, all_recipes):
    before = [dependency['recipe'] for dependency in all_recipes[name]['dependencies']]

    return SWEEP in before or any(sweeps_first(recipe, all_recipes) for recipe in before)


class CargoBuilds(unittest.TestCase):
    def test_every_recipe_that_compiles_sweeps_the_target_first(self):
        all_recipes = recipes()

        unswept = [name for name, recipe in all_recipes.items()
                   if compiles(recipe) and not recipe['private'] and not sweeps_first(name, all_recipes)]

        self.assertEqual(unswept, [], 'cargo keeps every superseded build, so a session that runs only these grows '
                                      f'the target without bound; make them depend on {SWEEP}')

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
        scripts = [(name, content.decode()) for name, content in repository_sources(besides=__file__)
                   if name == 'justfile' or (name.startswith('scripts/') and name.endswith(READABLE))]

        builds = [(name, ' '.join(words)) for name, text in scripts for words in commands(name, text)
                  if builds_part_of_the_workspace(words)]

        self.assertEqual(builds, [], SPLIT_FEATURES)

    def test_no_script_the_guard_cannot_read_builds(self):
        unread = [name for name, content in repository_sources(besides=__file__)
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
