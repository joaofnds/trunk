"""Changing source files for as long as a mutation is measured, and putting them back whatever ends it."""

from contextlib import contextmanager
import os
import shutil
import signal
import subprocess
import sys


class MutatedSources:
    def __init__(self, paths, copies):
        self._paths = paths
        self._pristine = {name: copies / name for name in paths}
        for name, path in paths.items():
            self._pristine[name].parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(path, self._pristine[name])

    @contextmanager
    def mutated(self, name, *, old, new):
        source = self._pristine[name].read_text()
        sites = source.count(old)
        if sites != 1:
            raise ValueError(f'{name} holds {old!r} {sites} times, and a mutation changes one site')

        try:
            self._paths[name].write_text(source.replace(old, new))
            yield
        finally:
            self._restore()

    def _restore(self):
        for name, path in self._paths.items():
            shutil.copy(self._pristine[name], path)


@contextmanager
def running(command, **options):
    """A command whose processes all end with the block, since a killed test runner leaves its builds running."""
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                               start_new_session=True, **options)
    try:
        yield process
    finally:
        if process.poll() is None:
            os.killpg(process.pid, signal.SIGKILL)
        process.wait()


def unwind_on_terminate():
    """Let SIGTERM leave every block it interrupts, since Python otherwise ends at once and restores nothing."""
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(128 + signal.SIGTERM))
