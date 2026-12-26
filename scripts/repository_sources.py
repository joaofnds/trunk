from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parent.parent


def repository_sources(*, besides, root=ROOT):
    """Every file git tracks or would add, but the documents and `besides`, the guard that names what it refuses."""
    guard = Path(besides).resolve().relative_to(root).as_posix()
    listed = subprocess.run(['git', 'ls-files', '--cached', '--others', '--exclude-standard', '-z'], cwd=root,
                            check=True, capture_output=True, timeout=30).stdout
    for name in listed.decode().split('\0'):
        if name and name != guard and not name.endswith('.md'):
            path = root / name
            if path.is_file():
                yield name, path.read_bytes()
