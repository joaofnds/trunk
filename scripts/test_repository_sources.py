from pathlib import Path
import subprocess
import tempfile
import unittest

from repository_sources import repository_sources


class RepositorySources(unittest.TestCase):
    def test_a_file_git_does_not_track_yet_is_read_unless_it_is_ignored(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            subprocess.run(['git', 'init', '-q'], cwd=root, check=True, timeout=30)
            (root / '.gitignore').write_text('built.rs\n')
            (root / 'built.rs').write_text('ignored')
            (root / 'new.rs').write_text('new')

            sources = dict(repository_sources(besides=root / 'guard.py', root=root))

        self.assertEqual(sources, {'.gitignore': b'built.rs\n', 'new.rs': b'new'})
