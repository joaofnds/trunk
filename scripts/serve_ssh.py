import getpass
import json
import os
from pathlib import Path
import queue
import shlex
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time

MARKER = b'__TRUNK_SERVE__'
BEAT = {'beat': 1}
DEADLINE = 30
PORT_TRIES = 50
SSHD = '/usr/sbin/sshd'
HOST = 'trunk-serve-scratch'


class Failed(Exception):
    pass


class Scratch:
    def __init__(self, root, trunk, fixture):
        self.root = root
        self.home = self.make('home')
        self.data = self.make('data')
        self.repository = self.root / 'repository'
        shutil.copytree(fixture, self.repository, symlinks=True)
        self.trunk = self.make('bin') / 'trunk'
        self.trunk.symlink_to(trunk)

    def make(self, name):
        made = self.root / name
        made.mkdir()
        return made

    def environment(self):
        return {'HOME': str(self.home), 'TRUNK_DATA_DIR': str(self.data),
                'GIT_CONFIG_GLOBAL': '/dev/null', 'GIT_CONFIG_NOSYSTEM': '1'}

    def trunk_review(self, *arguments):
        ran = subprocess.run([self.trunk, 'review', *arguments, '--repo', self.repository],
                             env={**os.environ, **self.environment()}, capture_output=True, text=True,
                             timeout=DEADLINE)
        if ran.returncode != 0:
            raise Failed(f'trunk review {arguments} exited {ran.returncode}: {ran.stderr}')
        return ran.stdout.rstrip()


class Sshd:
    def __init__(self, scratch):
        self.files = scratch.make('ssh')
        self.port = free_port()
        self.keygen('host_key')
        self.keygen('client_key')
        shutil.copy(self.files / 'client_key.pub', self.files / 'authorized_keys')
        host_key = (self.files / 'host_key.pub').read_text().split()[:2]
        (self.files / 'known_hosts').write_text(f'[127.0.0.1]:{self.port} {" ".join(host_key)}\n')
        (self.files / 'sshd_config').write_text(self.server_config())
        self.client_config = self.files / 'ssh_config'
        self.client_config.write_text(self.client_configuration())
        self.log = open(self.files / 'sshd.log', 'w')
        self.process = subprocess.Popen([SSHD, '-D', '-e', '-f', self.files / 'sshd_config'],
                                        stdin=subprocess.DEVNULL, stdout=self.log, stderr=self.log)
        self.wait_until_listening()

    def keygen(self, name):
        subprocess.run(['ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-C', 'trunk serve-ssh scratch', '-f',
                        self.files / name], check=True, timeout=DEADLINE)

    def server_config(self):
        return '\n'.join([
            f'Port {self.port}',
            'ListenAddress 127.0.0.1',
            f'HostKey {self.files / "host_key"}',
            f'PidFile {self.files / "sshd.pid"}',
            f'AuthorizedKeysFile {self.files / "authorized_keys"}',
            'PubkeyAuthentication yes',
            'PasswordAuthentication no',
            'KbdInteractiveAuthentication no',
            'UsePAM no',
            'StrictModes no',
            'PermitUserRC no',
            '',
        ])

    def client_configuration(self):
        return '\n'.join([
            f'Host {HOST}',
            '  HostName 127.0.0.1',
            f'  Port {self.port}',
            f'  User {getpass.getuser()}',
            f'  IdentityFile {self.files / "client_key"}',
            '  IdentitiesOnly yes',
            '  IdentityAgent none',
            f'  UserKnownHostsFile {self.files / "known_hosts"}',
            '  GlobalKnownHostsFile /dev/null',
            '  StrictHostKeyChecking yes',
            '  BatchMode yes',
            '  ControlMaster no',
            '  ControlPath none',
            '  LogLevel ERROR',
            '',
        ])

    def wait_until_listening(self):
        for _ in range(PORT_TRIES):
            if self.process.poll() is not None:
                break
            try:
                socket.create_connection(('127.0.0.1', self.port), timeout=1).close()
                return
            except OSError:
                time.sleep(0.1)

        raise Failed(f'sshd is not listening on 127.0.0.1:{self.port}: {self.log_text()}')

    def log_text(self):
        self.log.flush()
        return (self.files / 'sshd.log').read_text()

    def stop(self):
        if self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(timeout=DEADLINE)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()
        self.log.close()


def free_port():
    with socket.socket() as listener:
        listener.bind(('127.0.0.1', 0))
        return listener.getsockname()[1]


class Session:
    def __init__(self, scratch, sshd, name, answers_beats):
        self.pid_file = scratch.root / f'{name}.pid'
        self.errors = open(scratch.root / f'{name}.stderr', 'w')
        settings = ' '.join(f'{key}={shlex.quote(value)}' for key, value in scratch.environment().items())
        script = (f"printf 'Last login: text a login shell writes before the server starts'; "
                  f'echo $$ > {shlex.quote(str(self.pid_file))}; '
                  f'exec env {settings} {shlex.quote(str(scratch.trunk))} serve')
        self.process = subprocess.Popen(
            ['ssh', '-F', sshd.client_config, '-T', HOST, '--', f'/bin/sh -c {shlex.quote(script)}'],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=self.errors)
        self.answers_beats = answers_beats
        self.writing = threading.Lock()
        self.read = queue.Queue()
        self.passed_over = []
        self.next_id = 0
        threading.Thread(target=self.read_output, daemon=True).start()
        self.before_marker = self.take()
        self.started = time.monotonic()
        self.hello = self.take()

    def read_output(self):
        output = self.process.stdout
        before = b''
        while line := output.readline():
            if line.rstrip(b'\n') == MARKER:
                break
            before += line
        self.read.put(before.decode(errors='replace'))

        while line := output.readline():
            message = json.loads(line)
            if 'bytes' in message:
                message['raw'] = output.read(message['bytes'])
            if message == BEAT and self.answers_beats:
                self.write(BEAT)
            else:
                self.read.put(message)
        self.read.put(None)

    def write(self, message):
        with self.writing:
            self.process.stdin.write(json.dumps(message).encode() + b'\n')
            self.process.stdin.flush()

    def take(self):
        try:
            return self.read.get(timeout=DEADLINE)
        except queue.Empty:
            raise Failed(f'the server wrote nothing for {DEADLINE} s') from None

    def next(self, wanted, what):
        for index, message in enumerate(self.passed_over):
            if wanted(message):
                return self.passed_over.pop(index)

        while True:
            message = self.take()
            if message is None:
                raise Failed(f"the server's output ended before {what}")
            if wanted(message):
                return message
            self.passed_over.append(message)

    def call(self, command, **arguments):
        self.next_id += 1
        request = self.next_id
        self.write({'id': request, 'cmd': command, 'args': arguments})
        answer = self.next(lambda message: message.get('id') == request, f'the answer to {command}')
        if 'ok' not in answer:
            raise Failed(f'{command} answered {answer}')
        return answer['ok']

    def event(self, name, carrying=lambda payload: True):
        wanted = lambda message: message.get('event') == name and carrying(message['payload'])
        return self.next(wanted, f'a {name} event')['payload']

    def beat(self):
        self.next(lambda message: message == BEAT, 'a beat')
        return time.monotonic() - self.started

    def close(self):
        self.process.stdin.close()

    def end(self):
        while (message := self.take()) is not None:
            self.passed_over.append(message)
        ended = time.monotonic() - self.started
        return ended, self.process.wait(timeout=DEADLINE)

    def server_pid(self):
        return int(self.pid_file.read_text())

    def stop(self):
        if self.process.poll() is None:
            self.process.kill()
            self.process.wait()
        if self.pid_file.exists() and running(self.server_pid(), group=True):
            os.killpg(self.server_pid(), signal.SIGKILL)
        self.errors.close()


def running(pid, group=False):
    try:
        if group:
            os.killpg(pid, 0)
        else:
            os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False


def naming(text):
    listed = subprocess.run(['ps', '-axo', 'pid=,command='], capture_output=True, text=True, check=True,
                            timeout=DEADLINE).stdout.splitlines()
    return [line.strip() for line in listed if text in line]


def say(step, *lines):
    print(f'{step}.', lines[0])
    for line in lines[1:]:
        for part in str(line).splitlines() or ['']:
            print(f'   {part}')
    sys.stdout.flush()


def first_review_round_trip(scratch, session):
    repository = str(scratch.repository)
    say(2, f'text before the marker: {session.before_marker!r}', f'first message: {json.dumps(session.hello)}')

    session.call('open_repo', path=repository)
    graph = session.call('get_commit_graph', path=repository, offset=0)['commits']
    status = session.call('get_status', path=repository)
    say(3, f'opened {repository}; the first graph rows of {len(graph)}:',
        *[f'{commit["oid"][:7]} {commit["summary"]}' for commit in graph[:5]],
        f'status: {len(status["staged"])} staged, {len(status["unstaged"])} unstaged')

    session.event('repo-changed')
    (scratch.repository / 'written-by-serve-ssh.txt').write_text('new\n')
    changed = session.event('repo-changed', lambda payload: 'written-by-serve-ssh.txt' in payload['paths'])
    say(4, 'wrote written-by-serve-ssh.txt in the working tree, sent no request, and received:',
        f'repo-changed {json.dumps(changed)}')

    head = graph[0]['oid']
    commented_file = session.call('list_commit_files', path=repository, oid=head)[0]['path']
    anchor = {'commit_oid': head, 'file_path': commented_file, 'source': 'Diff', 'side': 'New', 'start_line': 1,
              'end_line': 1}
    session.call('add_thread', path=repository, text='a comment written through the server', anchor=anchor,
                 cachedExcerpt='', delivery='send', wholeFile=False)
    thread = session.call('list_threads', path=repository)[0]
    say(5, f'added a comment on {commented_file} through the server; trunk review threads {thread["review_id"]}:',
        scratch.trunk_review('threads', thread['review_id']))

    session.event('reviews-changed', lambda payload: payload is None)
    replied = scratch.trunk_review('reply', thread['id'], 'a reply made with trunk review reply')
    pushed = session.event('reviews-changed', lambda payload: payload is None)
    thread = session.call('list_threads', path=repository)[0]
    say(6, f'trunk review reply: {replied}', f'received: reviews-changed {json.dumps(pushed)}',
        f'the thread as the server lists it: {thread["text"]!r} with replies '
        f'{[reply["text"] for reply in thread["replies"]]}')

    session.close()
    _, code = session.end()
    say(7, f'closed the stream: the output ended and ssh exited {code}', nothing_left_by(session))


def nothing_left_by(session):
    pid = session.server_pid()
    if running(pid, group=True):
        raise Failed(f'a process is still running in the group of server process {pid}')
    return f'server process {pid} is gone and no process is left in its group'


def beats_then_silence(session):
    beat_at = session.beat()
    ended_at, code = session.end()
    say(8, f'a second session that never writes: first message says beatMs {session.hello["beatMs"]} '
           f'and silenceMs {session.hello["silenceMs"]}',
        f'first beat {beat_at:.1f} s after the first message',
        f'the output ended {ended_at:.1f} s after the first message and ssh exited {code}',
        nothing_left_by(session))


def main(trunk, fixture):
    root = Path(tempfile.mkdtemp(prefix='trunk-serve-ssh.')).resolve()
    started = []
    code = 1
    try:
        scratch = Scratch(root, Path(trunk).resolve(), Path(fixture).resolve())
        sshd = Sshd(scratch)
        started.append(sshd)
        say(1, f'{trunk} serves a copy of {fixture} in {scratch.repository}',
            f'sshd (pid {sshd.process.pid}) on 127.0.0.1:{sshd.port}, its files in {sshd.files}')

        session = Session(scratch, sshd, 'first', answers_beats=True)
        started.append(session)
        first_review_round_trip(scratch, session)

        silent = Session(scratch, sshd, 'second', answers_beats=False)
        started.append(silent)
        beats_then_silence(silent)
        code = 0
    except Failed as failure:
        print(f'FAILED: {failure}')
        for log in sorted(root.glob('*.stderr')) + sorted(root.glob('ssh/sshd.log')):
            print(f'--- {log.name}\n{log.read_text()}')
    finally:
        for process in reversed(started):
            process.stop()
        left = naming(str(root))
        shutil.rmtree(root)
        say(9, f'sshd stopped, {root} removed', f'processes still naming it: {left if left else "none"}')

    return 1 if left else code


if __name__ == '__main__':
    sys.exit(main(*sys.argv[1:]))
