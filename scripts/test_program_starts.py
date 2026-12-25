import re
import unittest

from tracked_sources import tracked_sources

START = b'Command::new'
START_HELPERS = 'src-tauri/git/src/child.rs'
# The crates the application runs, which start programs on the user's machine while it is open.
STARTING_CRATES = ('src-tauri/src/', 'src-tauri/git/src/', 'src-tauri/review/src/', 'src-tauri/watch/src/')
UNSET_APART = ('on macOS the standard library makes a pipe and only then marks it close-on-exec, so a child another '
               'thread starts between the two holds it, and one that outlives its work keeps the pipe\'s reader from '
               'ever seeing its end; start the program with trunk_git::child::command, which sets every child apart '
               f'({START_HELPERS})')

# A start the helpers may not make: its exact text, the source it is in, and why.
NOT_A_CHILD = {
    ('Command::new(&self.path)', 'src-tauri/src/serve/listen/executable.rs'):
        'the server replaces itself with the updated program through exec, which starts no child, and marking its '
        'descriptors close-on-exec would only close them in the program that takes its place',
}

TEST_MODULE = re.compile(rb'#\[cfg\((?:all\()?test\b[^\]]*\]\s*mod\s+\w+\s*\{')


def shipped(content):
    """The text of a Rust source before its first inline test module."""
    module = TEST_MODULE.search(content)

    return content if module is None else content[:module.start()]


def is_test_file(name):
    return name.endswith(('/tests.rs', '_tests.rs')) or '/tests/' in name


def unhelped_starts(sources, exempt):
    """Each line, as `source:line`, where shipped code in the application's crates starts a program other than
    through the start helpers, less the starts `exempt` names and those a comment line only names."""
    found = []
    for name, content in sources:
        if (name == START_HELPERS or not name.startswith(STARTING_CRATES) or not name.endswith('.rs')
                or is_test_file(name)):
            continue
        code = shipped(content)
        for text, source in exempt:
            if source == name:
                code = code.replace(text.encode(), b'')
        found += [f'{name}:{number}' for number, line in enumerate(code.split(b'\n'), 1)
                  if START in line and not line.lstrip().startswith(b'//')]

    return found


class ProgramStarts(unittest.TestCase):
    def test_every_program_the_application_starts_is_set_apart_from_it(self):
        self.assertEqual(unhelped_starts(tracked_sources(besides=__file__), NOT_A_CHILD), [], UNSET_APART)

    def test_every_start_that_is_not_a_child_is_still_there(self):
        sources = dict(tracked_sources(besides=__file__))
        for text, name in NOT_A_CHILD:
            with self.subTest(f'{text} in {name}'):
                self.assertIn(text.encode(), shipped(sources.get(name, b'')),
                              'an exemption nothing uses would admit the next one')

    def test_a_start_in_shipped_code_outside_the_helpers_is_found(self):
        sources = [
            ('src-tauri/src/shell.rs', b'fn a() {}\nfn run() { Command::new("sh"); }\n'),
            ('src-tauri/watch/src/w.rs', b'tokio::process::Command::new("x")\n'),
        ]

        self.assertEqual(unhelped_starts(sources, {}), ['src-tauri/src/shell.rs:2', 'src-tauri/watch/src/w.rs:1'])

    def test_a_start_in_tests_the_helpers_or_another_tool_is_not(self):
        start = b'Command::new("sh")\n'
        sources = [
            ('src-tauri/src/a.rs', b'fn a() {}\n#[cfg(test)]\nmod tests {\n' + start + b'}\n'),
            ('src-tauri/src/b.rs', b'fn b() {}\n#[cfg(all(test, unix))]\nmod tests {\n' + start + b'}\n'),
            ('src-tauri/src/c/tests.rs', start),
            ('src-tauri/tests/common/d.rs', start),
            (START_HELPERS, start),
            ('src-tauri/tui/src/editor.rs', start),
            ('scripts/e.sh', start),
        ]

        self.assertEqual(unhelped_starts(sources, {}), [])

    def test_a_test_only_item_does_not_end_the_shipped_code(self):
        source = b'#[cfg(test)]\nfn helper() {}\nfn run() { Command::new("sh"); }\n'

        self.assertEqual(unhelped_starts([('src-tauri/src/a.rs', source)], {}), ['src-tauri/src/a.rs:3'])

    def test_a_start_named_in_a_comment_is_not_found(self):
        source = b'//! std::process::Command::new("git")\n    /// Command::new("sh") is made here.\n// Command::new\n'

        self.assertEqual(unhelped_starts([('src-tauri/src/a.rs', source)], {}), [])

    def test_an_exempt_start_is_not_found_but_another_in_its_source_is(self):
        exempt = {('Command::new(&self.path)', 'src-tauri/src/a.rs'): 'it execs'}
        source = b'Command::new(&self.path).exec();\nCommand::new("sh");\n'

        self.assertEqual(unhelped_starts([('src-tauri/src/a.rs', source)], exempt), ['src-tauri/src/a.rs:2'])


if __name__ == '__main__':
    unittest.main()
