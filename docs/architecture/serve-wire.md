# The `trunk serve` wire

`trunk serve` runs a repository's commands with no window and talks on its standard
input and output, so the Trunk on another machine can start it over `ssh` and show a
repository that lives beside it. Why the backend runs there, and what stays on the
viewing machine, is in
[the decision record](../decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md).
This page is the contract between the two ends. The code is `src-tauri/src/serve/`,
and `wire.rs` there holds every message as text.

Both ends are always the same Trunk version, so the wire is not a compatibility
promise. It changes with the code, and this page changes in the same commit.

## Starting it

    trunk serve

It takes no argument: any argument is a usage error, exit 2, with nothing on standard
output. It refuses to start, exit 1, when `HOME` is not set, since the first message
carries it. It is built for unix only.

The review store is the one `trunk review` on the same machine reads: under the home
directory, at the place the installed app keeps it, unless `TRUNK_DATA_DIR` names
another.

## The stream

Everything the server writes before the marker belongs to something else, usually a
shell startup file that prints on a non-interactive login. The server writes a newline,
then the marker line, then its first message:

    <whatever was written before>
    __TRUNK_SERVE__
    {"trunk":"0.73.2","home":"/Users/ada","maxInFlight":64,"maxRequestBytes":33554432,"beatMs":5000,"silenceMs":15000}

A viewer discards everything up to and including the marker line. After it, each
message is one line of JSON ending in a newline. One kind of reply is followed by raw
bytes, described below.

| Field | Meaning |
|-------|---------|
| `trunk` | The server's version. The viewer compares it with its own and goes no further when they differ. |
| `home` | The home directory of the user the server runs as, which the window shortens paths with. |
| `maxInFlight` | How many requests may be waiting for their answer at once. |
| `maxRequestBytes` | The longest request line, without its newline. |
| `beatMs` | How often the server writes a beat. |
| `silenceMs` | How long the server hears nothing before it ends. |

## What a viewer writes

| Line | Meaning |
|------|---------|
| `{"id":7,"cmd":"get_status","args":{"path":"/repo"}}` | Run a command. `args` is what the window passes to `invoke`. |
| `{"id":8,"asset":"trunk-asset://asset/?repo=…&rev=…&path=…"}` | Read the bytes behind an asset URL. |
| `{"beat":1}` | A beat. The server answers it with a beat at once. |

`id` is an unsigned integer the viewer chooses. The server does not check that ids are
distinct. A line with any other field, or a field missing, is refused as `malformed`.

## What the server writes

| Line | Meaning |
|------|---------|
| `{"id":7,"ok":…}` | The command's result, as a local `invoke` resolves with it. |
| `{"id":7,"err":…}` | The command's own failure, as a local `invoke` rejects with it. |
| `{"id":8,"bytes":1234,"mime":"image/png"}` | A raw reply: exactly `bytes` bytes follow the line's newline, then the next message starts. They are not text and may hold newlines. |
| `{"id":7,"refused":{"code":"busy","message":"…"}}` | The server turned the request away. No command ran, or the command ended without answering. |
| `{"refused":{"code":"oversized","message":"…"}}` | The same for a line the server could read no id from. |
| `{"event":"repo-changed","payload":…}` | An event the backend emitted, with no request behind it. |
| `{"beat":1}` | A beat. |

Every request gets exactly one reply while the stream is open: `ok`, `err`, raw bytes,
or a refusal. Replies arrive in the order the commands finish, not the order they were
sent. The server answers a request while an earlier one is still running, for instance
one a git hook is holding.

A refusal is not a command error, and a viewer must not show it as one:

| Code | When |
|------|------|
| `unknown_command` | The name is not a repository command. Every app command is refused this way. |
| `busy` | `maxInFlight` requests are already waiting. The next request is answered once one of them is. |
| `malformed` | The line is not JSON, or is not one of the three shapes above. It carries the `id` when the line had one. |
| `oversized` | The line is longer than `maxRequestBytes`. The server discards it as it arrives and never holds it. It carries no `id`. |
| `panicked` | The command panicked. The server keeps serving. |
| `ending` | The server was told to end and takes no more requests. |

## Which commands and events

The server answers the repository commands and no other. The two sets are named in
`src-tauri/src/commands/registry.rs`, and the desktop app is built from both. The
server pushes the repository events named in `src-tauri/src/events.rs` (`repo-changed`,
`reviews-changed`, `watch-unavailable`) and subscribes to no other, so an app event
cannot leave it.

`reviews-changed` carries the repository's path when a command of this server wrote
the store. It carries `null` when the server's watch on the store saw a write, which
is how a reply from `trunk review`, or a comment written through another Trunk on the
same store, reaches the viewer. The watch also sees this server's own writes, so a
server's own comment is announced both ways.

The application behind the commands is built when the first command or asset request
arrives, so the marker and the first message are written before anything that can be
slow.

## The heartbeat

The server writes a beat every `beatMs`. A viewer that hears nothing for longer than
it is willing to wait treats the link as down.

The server ends once it has heard nothing for `silenceMs`. Heard means bytes read,
whether or not they end a line, so a viewer that is part way through sending one large
request is not silent. A viewer with nothing to send writes a beat. Because the server
answers each beat it reads at once, a viewer can also tell a live link from a dead one
by writing a beat and waiting for the answer, without waiting out the limit.

The server counts silence at each of its own beats, so it ends between `silenceMs` and
`silenceMs + beatMs` after the last byte it read.

## How it ends

The server ends in the same way whatever the cause:

- its input ends, which is what a closed connection looks like to it,
- it gets `SIGTERM`, `SIGINT` or `SIGHUP`,
- it hears nothing for `silenceMs`,
- a write to its output fails.

It takes no more requests, lets each command it has already taken finish, and then
exits 0. A commit, merge or rebase that was running is therefore never cut off half
way. While the stream is still healthy the replies to those commands are written
before the output ends. A request that arrives after a signal is refused as `ending`.

A second signal exits at once with status 1, for the command that will never finish.
Nothing else bounds the wait: a hook that hangs keeps the server alive.

Before it exits the server waits for the login shell it asked for the terminal's
`PATH`, so that shell is never left running.

Exit status 1 otherwise means the server could not start or could not build its
application, with the reason on standard error.

## Trying it

`just serve-ssh` starts a scratch `sshd` on `127.0.0.1` with its own keys and
configuration in a temporary directory, runs `trunk serve` through `ssh` on a copy of
the `kitchen-sink` fixture, and prints what a viewer sees at each step: the text before
the marker, the first message, the graph, a pushed `repo-changed`, a review comment
read by `trunk review threads` and answered by `trunk review reply`, the end of the
stream, and a second session that stays silent until the server ends it. It needs
`/usr/sbin/sshd`, changes no system setting, and removes everything it made.

The tests are `src-tauri/tests/test_serve.rs`, which drives the built binary, and
`src-tauri/tests/test_serve_session.rs`, which runs one session inside the test with a
clock the test drives.
