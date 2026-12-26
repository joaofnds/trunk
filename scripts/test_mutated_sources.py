from pathlib import Path
import signal
import tempfile
import unittest

from mutated_sources import MutatedSources, running, unwind_on_terminate

HONEST = 'fn lane() -> usize { 0 }\n'
MUTANT = 'fn lane() -> usize { 1 }\n'


class ASource(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        root = Path(directory.name)
        self.source = root / 'checkout' / 'placement.rs'
        self.source.parent.mkdir()
        self.source.write_text(HONEST)
        self.sources = MutatedSources({'placement.rs': self.source}, copies=root / 'copies')

    def test_holds_the_mutation_only_while_it_is_measured(self):
        with self.sources.mutated('placement.rs', old='{ 0 }', new='{ 1 }'):
            measured = self.source.read_text()

        self.assertEqual([measured, self.source.read_text()], [MUTANT, HONEST])

    def test_is_put_back_when_the_measuring_is_interrupted(self):
        with self.assertRaises(KeyboardInterrupt):
            with self.sources.mutated('placement.rs', old='{ 0 }', new='{ 1 }'):
                raise KeyboardInterrupt

        self.assertEqual(self.source.read_text(), HONEST)

    def test_is_put_back_when_the_sweep_is_told_to_terminate(self):
        self.addCleanup(signal.signal, signal.SIGTERM, signal.getsignal(signal.SIGTERM))
        unwind_on_terminate()

        with self.assertRaises(SystemExit):
            with self.sources.mutated('placement.rs', old='{ 0 }', new='{ 1 }'):
                signal.raise_signal(signal.SIGTERM)

        self.assertEqual(self.source.read_text(), HONEST)

    def test_is_left_alone_when_the_anchor_matches_twice(self):
        with self.assertRaisesRegex(ValueError, 'placement.rs holds .* 2 times'):
            with self.sources.mutated('placement.rs', old='n', new='m'):
                self.fail('a mutation with two sites was measured')

        self.assertEqual(self.source.read_text(), HONEST)


class ACommandLeftEarly(unittest.TestCase):
    def test_takes_what_it_started_with_it(self):
        with running(['sh', '-c', 'tail -f /dev/null & echo started; wait']) as command:
            self.addCleanup(command.stdout.close)
            self.assertEqual(command.stdout.readline(), 'started\n')

        still_written = command.stdout.read()

        self.assertEqual(still_written, '')


if __name__ == '__main__':
    unittest.main()
