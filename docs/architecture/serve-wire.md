# The `trunk serve` wire

`trunk serve` runs a repository's commands with no window and talks on its standard
input and output, so the Trunk on another machine can show a repository that lives
beside it. Why the backend runs there, and what stays on the viewing machine, is in
[the decision record](../decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md),
and how the two machines reach each other is in
[the record that replaced its transport](../decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md).
This page is the contract between the two ends. The code is `src-tauri/src/serve/`,
and `wire.rs` there holds every message as text.

Both ends are meant to run the same Trunk version, so the wire is not a compatibility
promise. It changes with the code, and this page changes in the same commit. The
viewing side holds the two ends to one version: it reads the server's version in the
first message and goes no further when it is not its own, telling the user which end
is older and what to update. A sharing Mac with no window open does not update itself,
since the updater runs in a window, so the usual fix is to open Trunk there.

## Starting it

    trunk serve
    trunk serve --port <port>

With no argument it serves one session on its standard input and output. With
`--port` it listens on `127.0.0.1` at that port, any free one for 0, and serves a
session on each connection it lets in, as Listening below says. Any other argument is a
usage error, exit 2, with nothing on standard output. It refuses to start, exit 1, when
`HOME` is not set, since the first message carries it. With `--port` it does not
listen, and exits 0, when it finds no Tailscale client, when more than one account a
person signs in to is on this Mac, or when this Mac also signs in accounts of a
directory server, whose accounts Trunk cannot count, since launchd starts a listener
again only after one that failed. It reads the accounts, and the search path in effect
and the custom one for a node other than `/Local/Default`, with `dscl`, given five
seconds, so a listener starts only on macOS. It is built for unix only.

A listener writes why it exited, after the Unix time, to `sharing-last-exit` in the
released build's data directory, whatever build runs it: `ended when told to` after a
signal, `told again to end while its sessions ended` after a second one,
`this Mac does not share, as ` followed by who else can sign in when it finds others
can, and otherwise what it also wrote on standard error. It never writes the secret
there.

Beside it, `sharing-refusals` keeps why the listener refused each connection, one line
per refusal after the Unix time, oldest first, and only the latest hundred lines. A
line is `refused a connection, as ` followed by the reason the response stands for,
and when Tailscale's status or this Mac's accounts could not be read, a colon and the
error that says why. A line keeps at most 500 bytes of its reason, and each write
replaces the file whole, so a listener ended mid-write leaves the log as it was. When
macOS gives the listener no connection to refuse, the log takes one line for the whole
run of failed tries, `could not take a connection: ` and macOS's error, and the
listener tries again a second after each one. launchd sends the listener's standard
error to `/dev/null`, so this file is where the sharing Mac keeps why another Mac was
turned away, a `503` among them. Turn Off removes it with sharing's other files.

The Tailscale client, on either side, is the program `TRUNK_TAILSCALE` names, or else
the first installed of `/Applications/Tailscale.app/Contents/MacOS/tailscale`, where
Tailscale's Standalone and App Store apps keep it, `/usr/local/bin/tailscale` and
`/opt/homebrew/bin/tailscale`. An app opened from the Finder gets no variable from a
shell, so it finds the client in one of those places. Trunk runs the client with
`TAILSCALE_BE_CLI=1` in its environment. The client inside Tailscale.app decides
whether to act as the command line or open the app by whether it was started from a
shell, so without the variable a Trunk opened from the Finder, or the listener launchd
starts, gets the app instead: it prints "The Tailscale GUI failed to start" and exits
0 (observed 2026-12-04, Tailscale 1.106.4). Anything else that runs the client from
outside a shell needs the same.

The review store is the one `trunk review` on the same machine reads: under the home
directory, at the place the installed app keeps it, unless `TRUNK_DATA_DIR` names
another. A debug build under the released identifier refuses to serve until it does. The launch agent Turn On writes sets `TRUNK_DATA_DIR` to the folder the
Trunk that turned sharing on keeps its data in, so the listener reads the secret
that Trunk wrote and the store it reads.

## The stream

The server's first message is the first line it writes:

    {"trunk":"0.73.2","home":"/Users/ada","maxInFlight":64,"maxRequestBytes":33554432,"beatMs":5000,"silenceMs":15000}

After it, each message is one line of JSON ending in a newline. One kind of reply is
followed by raw bytes, described below.

| Field | Meaning |
|-------|---------|
| `trunk` | The server's version. A viewer compares it with its own and goes no further when they differ, saying which end is older. |
| `home` | The home directory of the user the server runs as, which the window shortens paths with. |
| `maxInFlight` | How many requests may be waiting for their answer at once. |
| `maxRequestBytes` | The longest request line, without its newline. |
| `beatMs` | How often the server writes a beat. |
| `silenceMs` | How long the server hears nothing before it ends. |

## What a viewer writes

| Line | Meaning |
|------|---------|
| `{"id":7,"cmd":"get_status","args":{"path":"/repo","ignoreWhitespace":false}}` | Run a command. `args` is what the window passes to `invoke`. |
| `{"id":8,"asset":"trunk-asset://asset/?repo=…&rev=…&path=…"}` | Read the bytes behind an asset URL. |
| `{"beat":1}` | A beat. The server answers it with a beat. |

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

A request for an asset that cannot be read answers `err` in the shape a command's
failure has: a string that holds the JSON of its `code` and `message`.

Every request gets exactly one reply while the stream is open: `ok`, `err`, raw bytes,
or a refusal. Replies arrive in the order the commands finish, not the order they were
sent. The server answers a request while an earlier one is still running, for instance
one a git hook is holding.

One thread writes the output, and every message waits its turn behind the one being
written. The server goes on reading while a large reply is in transit, so a beat or a
request sent meanwhile is heard, and its answer follows that reply.

A refusal is not a command error, and a viewer must not show it as one:

| Code | When |
|------|------|
| `unknown_command` | The name is neither a repository command nor a request about the machine. Every app command is refused this way. |
| `busy` | `maxInFlight` requests are already waiting. A request stops counting when its reply's turn to be written comes, so a reply that waits behind a slow one still counts. |
| `malformed` | The line is not JSON, or is not one of the three shapes above. It carries the `id` when the line had one. |
| `oversized` | The line is longer than `maxRequestBytes`. The server discards it as it arrives and never holds it. It carries no `id`. |
| `panicked` | The command panicked. The server keeps serving. |
| `ending` | The server was told to end and takes no more requests. |
| `unavailable` | The server could not build the application that answers requests. It reads nothing more and exits 1, with the reason on standard error. |

The viewer rejects the command with a message of its own for each code. All of them say
the command did not run except `panicked`, which says it stopped partway and may have
changed something. Both ends share one list of codes, so a code the viewer has no message
for does not compile.

## Listening

`trunk serve --port <port>` is what Tailscale Serve forwards to. Trunk's Serve mapping
is HTTPS on port 47801 of the machine's tailnet name, so a viewer dials
`wss://<machine>.<tailnet suffix>:47801/`, and the mapping's target is
`http://127.0.0.1:47811/<secret>`, where the Sharing setting's listener runs. Port 443
is left to the user's own mappings. The secret is the content of `sharing-secret` in
the released build's data directory (`~/Library/Application Support/com.joaofnds.trunk`
on a Mac), or in the folder `TRUNK_DATA_DIR` names, which Turn On writes fresh,
readable by the user alone, and Turn Off deletes. Serve keeps the target's path in front of every request it forwards, so a
viewer's `/` arrives as `/<secret>/`.
The listener writes `listening on 127.0.0.1:<port>` on its standard output once it
listens, `session <pid> began` when it starts a session and `session <pid> ended, <how>`
when one ends.

It reads a connection's request head, at most 16 KiB within ten seconds, and lets the
connection in only when all of these hold:

- Its path starts with `/<secret>`, followed by nothing, `/` or `?`. The listener
  reads the secret once, when it starts, and compares it in constant time before it
  reads any header. Only a head that is no complete HTTP request is refused before
  that, with `400 Bad Request`. Anything else without the secret, and everything when
  the listener found no secret, is answered `404 Not Found` and closed, since it
  reached the loopback port without Serve. The secret never appears in what the
  listener writes.
- It is a WebSocket upgrade: `GET`, `Upgrade: websocket`, `Connection: Upgrade`,
  `Sec-WebSocket-Version: 13` and a key. Anything else, a plain request or a CORS
  preflight among them, is answered `400 Bad Request` and closed.
- `Host`, less its port, is this machine's name on the tailnet, the `DNSName` of `Self`
  in `tailscale status --json` without its final dot.
- `Tailscale-User-Login` appears once and is the login this machine is signed in with:
  the `LoginName` of the `User` whose id is `Self.UserID`. A value Tailscale wrote as an
  RFC 2047 encoded word is decoded first. Serve sets this header on every request it
  forwards and replaces a copy the device sent, so a device signed in with another login
  or a tagged device, which gets none, is refused. A tagged machine has no login and lets
  nobody in.
- It came from another machine. `X-Forwarded-For` appears once, holds one address, and
  that address is none of `Self.TailscaleIPs`. Serve replaces a copy the caller sent
  with the address the request came from, so a process on this machine that dials the
  machine's own Serve name, under any account, is refused, and so is a connection with
  no such header, which Serve did not forward.
- It carries no `Origin`. Serve names the login of the device a request came from,
  so an upgrade a web page makes in a browser on the owner's device would pass the two
  checks above and act as the owner. Every browser sends the page's origin on the
  upgrade a page makes, and Trunk's own viewer sends none, so an upgrade with an
  `Origin` is answered `403 Forbidden` and closed.

The checks that need nothing but the request run first: a request without the secret,
and an upgrade with no login or with an `Origin`, is refused before anything else is
asked. Then the status is read afresh, from the Tailscale client, given five seconds. A
connection that fails the `Host`, login or address check is answered `403 Forbidden`
and closed. One that arrives while the status cannot be read or says Tailscale is not
connected, or once the listener is ending, is answered `503 Service Unavailable` and
closed, since nobody can then be told to be its owner. Only an upgrade from the owner
has the Mac's accounts counted, given five seconds, so a device of another login makes
the listener start the Tailscale client and nothing else. When the accounts cannot be
read the upgrade is answered `503`. When more than one account a person signs in to
counts, or a directory server's accounts can sign in, the upgrade is answered `503` and
the listener ends as on a signal, writing why to its last-exit line, since the Mac no
longer shares. A refused connection starts no session.

At most sixteen sessions run at once, counting the ones let in and not yet started.
Each costs a process of about 26 MB, so sixteen hold about 420 MB, well past the
windows one person's devices keep open on one machine. An upgrade past them is
answered `429 Too Many Requests` and closed, and the viewer says the machine serves as
many windows as it can at once.

At most eight connections are read and checked at once. One more is closed at once and
the listener says `turned away a connection, as 8 wait to be let in`, so a caller that
opens connections faster than they are refused holds no more than eight, each with one
Tailscale client asked.

Once an upgrade has passed the checks that name its owner, and before the accounts
are counted, the listener checks that its own executable is the one it started from,
by device, inode and modification time, so of all connections only the owner's
upgrade restarts it. Once
an update has replaced it, the upgrade is answered `503 Service Unavailable`, the
listener ends its
sessions as on a signal, waiting thirty seconds at most, and then replaces its own
process with the program at the same path and the same arguments, which listens again
on the same port. A session still running then ends once its command answers, when it
finds its viewer gone.

A listener does not wait for an upgrade to find an update. Every two seconds it makes
the same check of its executable, and when the program was replaced, no session runs or
has been let in, and no connection is still being read or checked, it replaces its own
process as above. A viewer that connects more than two seconds after an update then
meets the new program rather than a `503`, unless it arrives while the new program is
starting and not yet listening. A connection being checked is answered first, with the
`503` above when it is the owner's upgrade. A listener with a viewer being served keeps
serving it, says `updated, starts again once no viewer is served or let in` once, and
starts the new program at the first check after its last session ends, or at the next
owner's upgrade, which still meets the `503`. Only someone who can replace the program
at the listener's path starts it this way.

A web page cannot set `Host`, `Tailscale-User-Login` or `X-Forwarded-For` on a request
to the loopback interface, and one that reaches the listener through Serve carries its
origin. Any process on the machine can write all of them, since the listener is on the
loopback interface, but only one that can read the secret reaches the checks, which is
why the secret exists and why sharing is offered only on a Mac with one account
([the decision record](../decisions/2026-12-03-machines-reach-each-other-through-tailscale-serve.md),
under Trust, names the routes that stay open).

A connection let in is answered `101 Switching Protocols` and carries one session: the
listener starts `trunk serve` with no argument for it alone, sends what that session
writes in binary messages and writes the bytes of each message the viewer sends to its
input. A message boundary means nothing: the messages together are the stream above,
split wherever they fall. Each side writes messages of at most 64 KiB and reads none
longer, ending the connection on one, so a line of any length the limits allow crosses
in as many messages as it needs and is refused only as `oversized`. A session ends as How it ends says, its input ending when the
viewer closes the connection or the connection fails, and the listener then closes the
connection. So what a connection opened is closed with its session, a repository two
connections have open is open in each session until that one closes it, nothing one
viewer chooses, the refs it hides among them, reaches another, and a command running
when a connection drops finishes. Each session costs a process of its own, about 26 MB
with one repository open.

The listener ends on `SIGTERM`, `SIGINT` or `SIGHUP`: it takes no more connections,
starts no more sessions, refusing one still being let in, tells each session to end,
which it does once its commands have answered, and exits 0 once none runs. A second
signal exits at once, with status 0 too. Every stop the listener means exits 0, and a
failure, such as a port it cannot bind, exits 1, which is what launchd starts it again
on.

## Sharing by hand, and what the setting reads

The Sharing setting in Trunk's Settings dialog writes the secret, starts the listener
and adds the mapping. The decision record says in what order. To share by hand
instead, on the machine to share:

1. Write a secret, readable by you alone, where the listener reads it:
   `(umask 077; openssl rand -hex 32 > ~/Library/Application\ Support/com.joaofnds.trunk/sharing-secret)`.
2. Run `trunk serve --port 47811`.
3. Map Trunk's Serve port to it behind the secret:
   `tailscale serve --bg --https=47801 "http://127.0.0.1:47811/$(cat ~/Library/Application\ Support/com.joaofnds.trunk/sharing-secret)"`.

The Settings dialog then names that listener as holding the port, since launchd
does not run it, and offers Turn Off, which removes the mapping and sharing's files
and leaves the listener running, but not Turn On, which would start a second listener
that cannot bind the port. To hand sharing to the Settings dialog, end the listener
first. The target is written as `127.0.0.1`, since
the listener is not on `::1`, where `localhost` may resolve, and only port 47811
reads as Trunk's: a mapping to another target is one the dialog says Trunk did not
add. To stop sharing, end the listener, remove only that mapping with
`tailscale serve --https=47801 --set-path=/ off`, and delete the secret. Without
`--set-path=/`, `off` removes every handler on the port, and `tailscale serve reset`
removes the user's other mappings too, so run neither.

The setting reads two things of the Mac's that its tests stand in for, and each can be
checked by hand. Whether launchd has the listener's job is the exit status of
`launchctl print gui/$(id -u)/com.joaofnds.trunk.serve`: 0 when it has it, 113 when
it does not (observed 2026-12-04 on macOS 27.2.1, for a label never loaded), and any
other status the dialog shows as a reason the Mac cannot share. Which process of this
account listens on the port is what
`lsof -nP -iTCP@127.0.0.1:47811 -sTCP:LISTEN -Fp` prints, which exits 1 and prints
nothing when none does (observed the same day). When none does and the port still
takes a connection, a process of another account holds it. Turn On and Turn Off each
wait up to 35 seconds for a job they stopped to go, five more than launchd gives the
listener before it kills it.

## Which commands and events

The server answers the repository commands and the requests about its machine, and no
other. The three sets are named in `src-tauri/src/commands/registry.rs`: the server is
built from the first two (`registry::SERVED`), and the desktop app from the repository
and app sets.

The requests about the machine take no repository. A window sends them before it opens
any repository there:

| Command | Answers |
|---------|---------|
| `recent_repositories` | The paths the recent picker of the Trunk the user runs there lists, in its order, less the `tailnet://` ones it opened on another machine. They are read from the preferences in the released build's data folder (`TRUNK_DATA_DIR` when set), with a parse of its own, so a file that is missing or does not parse answers an empty list and is left as it is, and one that will not open fails the request with `io_error`. No folder is checked for existence. |
| `folder_entries` | The folder `folder` names, home when it names none. The answer holds the folder's full path, whether it is a repository, and each subfolder with whether it is a repository (it holds a `.git` folder, or the `.git` file of a linked worktree), whether Finder hides it (its name starts with `.`, or it carries the `hidden` flag), and when it last changed. The path is the one the file system gives, with letter case corrected and `..` and links resolved, so a folder reached through a link answers where the link leads. `folder` is a full path, `~`, or starts with `~/`. Files are left out. `~/Desktop`, `~/Documents`, `~/Downloads` and `~/Library/Mobile Documents` are listed but not looked into, since macOS asks the user about them before an app reads them, and one of them is read only when the window asks for it. A link is never looked into either. A link to a folder elsewhere is listed as that folder. One whose own words lead into those four is listed as the link, with its own hidden flag and time, whatever it leads to, and is followed only when the window asks for it. That check reads only the link itself, so a link that reaches those four through a second link is followed to its end like any other, and listing home raises no prompt on the sharing Mac's screen only where no link does that. |

The server pushes the events about a repository, `repo-changed`, `reviews-changed` and
`watch-unavailable`, which `PUSHED_EVENTS` in `src-tauri/src/serve.rs` names. It subscribes
to no other, so an app event cannot leave it.

`reviews-changed` carries the repository's path when a command of this server wrote
the store. It carries `null` when the server's watch on the store saw a write, which
is how a reply from `trunk review`, or a comment written through another Trunk on the
same store, reaches the viewer. The watch also sees this server's own writes, so a
server's own comment is announced both ways.

The application behind the commands is built when the first command or asset request
arrives, so the first message is written before anything that can be
slow.

## What waits to be written

A viewer that reads what the server writes never meets these bounds, so the first
message leaves them out:

- Replies wait without a bound of their own, since `maxInFlight` already bounds them.
- At most 256 events wait. The thread that emits the next one waits for room, which
  holds back the command or the watch it belongs to and nothing else.
- At most 256 refusals wait. The server never stops reading to wait for room, so one
  refusal more ends the session as a failed write does. Only a viewer that sends lines
  to refuse while it reads nothing gets there.
- Beats do not queue. A beat that falls due while another waits is written as that
  one, ahead of whatever else waits.

## The heartbeat

The server writes a beat every `beatMs`. A viewer that hears nothing for longer than
it is willing to wait treats the link as down. A beat cannot arrive in the middle of
another message, so a viewer counts the bytes of a large reply as hearing the server.

The server ends once it has heard nothing for `silenceMs`. Heard means bytes read,
whether or not they end a line, so a viewer that is part way through sending one large
request is not silent. The server reads at all times, also while a reply waits on a
viewer that reads slowly, so a viewer that keeps writing beats is never counted silent.
A viewer with nothing to send writes a beat. Because the server answers a beat it reads
as soon as its output is free, a viewer on an idle link can also tell a live link from
a dead one by writing a beat and waiting for the answer, without waiting out the limit.

The server counts silence at each of its own beats, so it ends between `silenceMs` and
`silenceMs + beatMs` after the last byte it read.

## How it ends

The server ends in the same way whatever the cause:

- its input ends, which is what a closed connection looks like to it,
- it gets `SIGTERM`, `SIGINT` or `SIGHUP`,
- it hears nothing for `silenceMs`,
- a write to its output fails.

It takes no more requests, lets each command it has already taken finish, writes
every reply and refusal it owes to the last byte, and then exits 0. A commit, merge or
rebase that was running is therefore never cut off half way, and a reply is never cut
off part way through. A request that arrives after a signal is refused as `ending`.

What the server owes is abandoned in two cases, since nobody can read it: a write to
the output failed, or the silence limit passed. A viewer that has closed its end and is
still reading the last reply is silent, so it has `silenceMs` to finish. The server
then exits as soon as no command is running, even with a write stuck on a dead link.
An event is not owed, and one that is being written when the server exits may be cut
short.

A second signal exits at once with status 1, for the command that will never finish.
Nothing else bounds the wait: a hook that hangs keeps the server alive.

Before it exits, on a second signal too, the server stops the login shell it asked for
the terminal's `PATH`, so a shell whose startup files hang neither outlives the server
nor holds it.

Exit status 1 otherwise means the server could not start or could not build its
application, with the reason on standard error.

## The viewing side

The viewing side is `src-tauri/src/machines/`. The window names a repository on another
machine `tailnet://<machine><absolute path>`. A repository command whose `path` is such a
name is not run on the viewing machine: the command registry hands it to the connection
for that machine, with `path` replaced by the path on that machine, and the reply's `ok`
or `err` answers the window's call. Every repository command names its repository in
`path` and nowhere else. `tests/suite/classification/` fails a repository command that
takes no `path`, or that takes another parameter naming a place which the viewing side
would send on as the window wrote it. The first such command for a machine dials

    wss://<machine>.<tailnet suffix>:47801/

where the suffix is the `MagicDNSSuffix` in `tailscale status --json`, read from the
Tailscale client. It never dials its own machine, whose repositories open here
without the tailnet and whose listener refuses a connection from itself. It dials only
a machine that status lists among `Peer`, signed in with this machine's login: the
same `UserID` and no tags. It trusts
the certificate Serve answers with as the system trusts it, which holds the one
Tailscale issues for the machine's name. The WebSocket carries the stream above in
binary messages of at most 64 KiB, split wherever they fall, and lasts until the
viewing Trunk exits or the server's output ends. Closing it ends the
session on the other machine, as Listening says, and the kernel closes it for a Trunk
that is killed or crashes, so a viewing Trunk leaves nothing running on either machine
however it ends.

A Trunk that finds no Tailscale client reaches no machine and fails the command with
`machines_unavailable`. A try that makes no connection fails the command with
`machine_unreachable`, whose message says why in words a user is shown:

- `it is no name a machine can have`, for a machine that is no DNS label, before
  anything is asked;
- `it is this machine, whose repositories open here without the tailnet`,
  `the tailnet has no machine by that name`,
  `it is not signed in to Tailscale with this machine's login`, or
  `this machine is tagged in Tailscale, so no machine is its own`, before anything is
  dialed;
- what kept this machine's Tailscale client from saying where the tailnet is, such as
  `Tailscale is not connected on this machine`,
  `Tailscale on this machine is still starting` or
  `Tailscale on this machine failed: ` followed by what the client printed on its error
  output, or how it exited when it printed nothing;
- `Trunk is not sharing there`, when the machine refused the connection, as a machine
  does when nothing serves Trunk's port there, such as one whose sharing is off;
- `it could not be reached`, when the connection or the TLS handshake with Serve on that
  name failed in any other way, such as a machine that is asleep or offline not answering;
- `it answered with a certificate this machine does not trust`;
- `it lets in only devices signed in to Tailscale with its own login`, for a `403`, which
  is how the listener refuses another login, a tagged device, another name or a web page;
- `Trunk there serves as many windows as it can at once, so close one of them`, for a
  `429`;
- `Tailscale there did not say who may come in, or Trunk there is stopping`, for a
  `503`;
- `Trunk's background service there stopped`, for a `502`, which is what Serve answers
  when nothing listens behind its mapping, the state that machine's own Sharing section
  shows as its background service having stopped;
- `it answered <status> where Trunk was expected`, for any other answer;
- `the connection ended before its server answered`, when the WebSocket closed before
  the first message.

Two variables of the `test-util` feature move the dial for the tests:
`TRUNK_TAILNET_AT` names the address every machine is dialed at in place of its own name
and port, and `TRUNK_TAILNET_ROOT` names a PEM root trusted beside the system's. The app
tests reach a stand-in for Serve that way. `Settings::program` under the same feature runs
a program with the machine's name in place of dialing, its standard streams carrying the
stream, which is how `tests/suite/machines/` plays a server with a script. A release
build has neither ([the gate](../decisions/2026-08-31-test-only-api-on-production-types.md)).

A try at connecting is given ten seconds to read the first message. One that has not
read it by then is given up: its connection is closed, and the command fails with
`machine_unreachable`, whose message says the machine did not answer in time. Ten
seconds is a choice made while this was built, not a measurement, and it stands until
someone rules on it. It is `TIME_FOR_A_TRY` in
`src-tauri/src/machines/deadline.rs`, and the same file holds what tells a try its time
is up, which the tests replace with one they drive.

Once it has read the first message, the viewing side writes a beat every `beatMs` that
message names, whether or not it has a command to send, so a tab left alone keeps its
server. A first message that names no `beatMs` above zero fails the command with
`machine_unreachable`.

It also listens for the server's beats. A link on which nothing arrives for three beats
in a row, not a beat, a reply or an event, is cut as if its output had ended, which is
what a link to a machine whose lid was closed or that left the network does, since
nothing ever closes it. What follows is what follows any end: the tab says the machine
is not connected, and the next try connects it again once it answers. The count is
`SILENT_BEATS` in `src-tauri/src/machines/deadline.rs`, and the same file holds what
cuts a link, which the tests replace with one they drive.

When the server's output ends, every command still waiting for its reply is rejected
with `connection_ended`, whose message names the machine. None of them is sent again,
because the viewing side cannot tell whether the server ran one. A machine the window has
no repository open on gets a new connection with the next command for it. One it has
repositories open on gets one at once, as When a connection ends says below. A line that
is none of the lines under What the
server writes ends the connection the same way. One that holds the
fields of two of them, an `ok` beside `bytes` for instance, is none: nothing says whether
bytes follow such a line. A server holds a repository only once it was asked
to open it, and leaves out of its graph only the refs it was told to hide. So the viewing
side remembers each `open_repo` it sent a machine until a `close_repo` or
`force_close_repo` for the same path, and with it the last `set_ref_visibility` for that
path. It remembers one it could not send for want of a connection too, so the connection
that is made next opens that repository. On the new connection it sends each `open_repo`
again, then that `set_ref_visibility`, and waits for each reply before it sends the
command that needed the connection. Nothing else the old server held is rebuilt. What it
kept to undo a branch deletion and an operation it was running are gone with it, and it
numbers its graph revisions from the start again.

A `repo-changed` the server pushes for a repository the window has open on that machine
is read into the payload `src-tauri/src/repo_changed.rs` defines and emitted to the window as
the viewing Trunk's own `repo-changed`, with `repo` written as the `tailnet://` name, which
is the name the tab opened it by and filters its events on. One for any other repository
is dropped. The repositories opened again on a new connection are watched by the new
server, so a change after it still reaches the tab.

A `reviews-changed` the server pushes is emitted to the window as the viewing Trunk's own
`reviews-changed` with no payload, whatever payload the server gave it. That is the form
the window already hears when its own machine's store is written from outside, and every
tab reads its reviews again for it, so a reply written with `trunk review reply` on the
other machine shows in the tab with nothing reopened. Nothing the server wrote in the
event reaches the window. Every other event a server pushes is dropped, a
`watch-unavailable` among them.

A change made while no connection exists reaches nobody. So for each repository a new
connection opened again, the viewing side emits one more `repo-changed` once that
repository is open and its refs hidden, before it sends any command that waited for the
connection, and after them one `reviews-changed`, since the review store there may have
been written too. It names the repository as the tab does and carries the change
`server_replaced`. No server can say that of itself: the viewing side reads it from one as
`unscoped`, a change to the whole repository. A tab that hears it forgets the graph revision it
held, since the new server's lower numbers would otherwise lose to
it and the graph would stay as the old server last drew it, and reads again what it
shows, keeping its selection.

A repository that has not opened ten seconds after the new connection asked for it, as one
on a disk that went away never does, is told of then all the same, and the connection goes
on to the next, so it holds up no command for another repository. The server rejects a
command for it while it is not open, and the viewing side emits that `repo-changed` again
if it opens after all. Ten seconds is `TIME_FOR_AN_OPENING` in
`src-tauri/src/machines/deadline.rs`.

The window loads an image through the `trunk-asset://` protocol, outside the commands. A
URL whose `repo` is an `tailnet://` name is not read on the viewing machine. The viewing side
sends the asset request on that machine's connection, with `repo` replaced by the path
there and only `rev` and `path` beside it, and answers the window with the bytes of the raw
reply. It does so only for a repository the window has open on that machine, and answers
any other as not found without connecting anywhere: a Markdown file can name any address
as an image, and such an address must not make Trunk reach a machine the user never
opened. The check is of the repository the address names, not of the tab that shows the
image. So a server, or the author of a Markdown file, can still have a tab draw a file of
another repository the window has open on the same machine, as an address naming any
repository open on the viewing machine is read there.

It labels the bytes with the type the file's extension names in
`src/lib/diff/image-types.json`, as it labels a file of its own, and does not read the reply's
`mime`, so no server chooses the label. A label is all that is: an `<img>` decodes a raster
format by the content of the bytes, whatever type they arrive under, so the label does not
hold a server to the format the name says.

It keeps the bytes as they arrive and reserves nothing for the count the reply's line
states. A raw reply that answers no request still waiting ends the connection before any
of its bytes are read: nothing asked for them,
and the next message could only be found by reading them all. A request answered with the
other kind of reply, a command with a raw reply or an asset with `ok`, is rejected with
`machine_misanswered`, and so is a command whose `ok` holds a `markup` field with anything
but text in it, since markup is sanitized again on arrival
(`docs/decisions/2026-12-02-a-repository-on-another-machine-is-served-by-trunk-beside-it.md`).
The connection goes on, since the bytes of such a raw reply were
read and the next message starts after them. A request for an asset that is rejected,
whether the server could not answer it, misanswered it, or the connection ended first, is
answered to the window as not found.

A command that renders a Markdown file writes each image the file refers to as an asset
URL, and the window asks the viewing Trunk for the image by that URL. A server knows the
repository only by its path there, and a URL naming that path would be read on the viewing
machine, which either has no such repository open or has a different one. So the window
says how it names the repository in the command's `assetRepo` argument, and the server
writes that name into each URL. The viewing side leaves `assetRepo` as the window wrote
it, where it replaces `path` with the path on the machine. It changes nothing in what a
server answers: an answer can hold any text of the repository, a commit message or a
file among it, and the window writes some of that back.

### When a connection ends

A tab left alone sends nothing, so a connection made only by a command would leave it
showing a repository it can no longer reach, with nothing said. The thread that read the
connection therefore makes the next one itself, as soon as the old one has been closed,
whenever the window has a repository open on that machine. An `open_repo` refused
because the machine could not be reached counts as open here: the machine is not
connected from then on, which the window is told with the reason, so a tab put back at
launch waits for its machine. A repository picked while its machine is away is reported
as not opened, and the window sends a `close_repo` for it. A command
that finds the connection ended before that thread got there has the next one made in
its place, the same way and to the same end, and the thread then finds nothing left to
do. That try runs on a thread of its own, and the command waits for it as every command
for the machine does. When the try is over within two seconds and made a connection, the
window hears only the `repo-changed` and `reviews-changed` above, and a tab shows what
changed meanwhile with no word about the connection.

A try that has read no first message two seconds after it began has outlasted its
grace, and the machine is not connected from that moment, as after a try that failed.
The viewing side emits `machine-connection-changed` with
`{ machine, connected: false, reason: null }`, since the try may yet be answered, and
rejects every command for the machine with `machine_not_connected`, the ones that
waited for the try included. The try goes on. When a server answers it, the window
hears the `repo-changed` and `reviews-changed` of the new connection and then
`connected: true`. When it fails, the window hears `connected: false` again, with the
reason. So while a tab says nothing of its machine, a command for it waits for a first
message for two seconds at most, and once the tab says the machine is not connected a
command is refused at once. Without the grace a machine that goes silent kept every
command waiting, with nothing on screen, for the ten seconds of the try. Two seconds is
a choice made while this was built, to be set against a real tailnet. It is
`GRACE_FOR_A_TRY` beside `TIME_FOR_A_TRY`, and what tells a try its time is up tells it
this too. The first try at a machine has no grace, since the window has nothing open
there until it is over and the tab that waits for it says it is loading. A try
`reconnect_machine` makes has none either, since the window was told already.

When the try makes no connection, the machine is not connected. The viewing side emits
`machine-connection-changed` to the window with
`{ machine, connected: false, reason, needs_a_change }`, where `reason` says why the try
failed, in the words `machine_unreachable` gives a first command, listed above.
`needs_a_change` is true when a later try alone does not mend that failure, because
something has to change first on this machine, in Tailscale, or on the machine itself:
Tailscale is not connected here or its client fails, the name is no machine this one may
dial, the machine refused the connection, Serve there refused the WebSocket with a `403`,
`429` or `502`, or its certificate is not trusted. A machine that could not be reached
otherwise, a Tailscale client slow to answer or still starting (`NoState` or `Starting`), a `503` or any status not listed above, and a
server that never answered may answer a later try, so they leave it false, as every other
notice does. A `503` is among them although some of its causes last, such as a Mac that
stopped sharing because more than one account counts, since the same answer also means a
listener ending to restart after an update, and the band calls for a change only where
it is sure one is needed. From then on a
repository command for that machine is rejected with
`machine_not_connected` where it is made, so it waits for no connection, and so is the
command whose own try found the machine not connected. The two commands that close a
repository are answered where they are made instead, and the repository leaves the set
a new connection opens. A command that closes a repository the window has not open on
its machine is answered where it is made as well, whatever the machine's connection,
and makes none: the tab of a repository that could not be opened sends one when it
closes, and a try for it at a machine that never answers would hold the next open of
that repository for ten seconds.

A machine is being tried from the start of a try at connecting to it until that try is
over, and the lock on the connections is not held meanwhile, so a try at a machine that
does not answer delays no command for another machine and none for the viewing machine.
While a machine is being tried:

- A command for it waits for the try, and is then sent on the connection the try made
  or rejected as the try left the machine, or rejected when the try outlasts its grace.
  One that waited for a first connection that
  was not made makes a try of its own, so several commands made together for a machine
  that never answers are rejected ten seconds apart.
- A command for it is rejected with `machine_not_connected` at once when the machine was
  already not connected, which is the case for every try `reconnect_machine` makes and
  for a try that outlasted its grace, until the try reads a server's first message. From that message on the machine is
  no longer not connected, although the window has not been told so yet, and a command
  waits for the try like any other. So the command a tab makes when it hears
  `server_replaced` for its repository is sent on the new connection, while the other
  repositories open on the machine are still being opened there.
- A `reconnect_machine` for it answers at once and makes no second try. The window
  sends one a second after it hears a try outlasted its grace, and hears how that try
  went by the event.
- The thread that read its last connection waits for the try, and then finds nothing
  left to do.
- A command that closes a repository on it, the machine being not connected, is
  answered at once. When that was the last repository open there, the machine is
  forgotten once the try is over, if the try made no connection. The repositories a
  new connection opens are the ones open when the first message is read, so one closed
  before that is not opened, and a close made after it waits for the try and is sent
  to the new server.

Once a try has failed, only the app command `reconnect_machine` tries again. It takes
the machine's name, makes one try and answers when the try is over, which is ten seconds
later at most for a machine that never answers. For a machine that is connected, or that
the viewing side knows nothing of, it makes no try and the window hears `connected: true`,
so a window that missed the news stops waiting. The window hears how it went by the same
event: `connected: true` after the notices of the new connection, or `connected: false`
with why this try failed. The window calls it a second after it hears the machine is not
connected, then after each try that fails waits twice as long, up to five seconds, and
at once when the user presses Retry in the band across the top of the repository pane,
unless a try is already being made (`src/lib/machines/machine-connections.svelte.ts`,
`src/lib/machines/reconnect-wait.ts`, `src/components/tabs/MachineBand.svelte`). The band says why the last try failed and, from
`needs_a_change`, whether Trunk's own tries may mend it or a change on either machine or
in Tailscale must come first. It says it is connecting only while a try the user asked
for runs: the tries the window makes by itself go unsaid, because saying each one would
have the band change every few seconds. The wait starts at a second again only after the
machine has stayed connected for thirty seconds, so a server that ends as soon as it is
reached is tried every five seconds at most. A try costs one read of the Tailscale
client's status and one dial, which is cheap enough that a lost machine is tried again
five seconds after its last try ended, at the latest. The schedule is in the window because its
timers are the ones the application harness drives.

A command rejected with `machine_not_connected` or `connection_ended` is reported to the
user only when the user asked for it. A load a tab makes by itself, when the repository
or its reviews changed or as the tab opens, says nothing of such a rejection and leaves
on screen what it showed, since the band says the machine is not connected and the
`repo-changed` and `reviews-changed` of the next connection load it again
(`failedForNoConnection` in `src/lib/machines/no-connection.ts`).

A commit, an amend, a stage, an unstage or a discard rejected with `connection_ended`
is not reported as failed, since the server may have made it before its output ended. The
band over its repository says the connection ended before the write was confirmed, that
the history or the staging panel shows whether it was made, and that Trunk will not send
it again. It keeps saying so after the machine is connected again, because the viewing
side remakes a connection that ended at once and a note cleared by that would be gone
before it was read, and it offers Retry while the machine is not connected and Dismiss
once it is (`reportWriteFailure` in `src/lib/machines/unconfirmed-writes.svelte.ts`). Every other
write rejected that way is still a toast.

When the window closes its last repository on a machine that is not connected, the
viewing side forgets the machine and emits `connected: true`, which here says that
nothing the window has open is out of reach. The window stops trying, and the next
command for that machine connects as a first one does.

A connection made with no command waiting, by the reading thread or by
`reconnect_machine`, is not replaced at once if it ends before the window has sent a
command on it: the machine is not connected, with a null `reason`, since no try was
made. Otherwise a server that ends as soon as it starts would be started over and over
with nothing between two starts.

The viewer checks each serialized request against the server's `maxRequestBytes`
before writing it. The count excludes the terminating newline. An oversized
request fails locally with `machine_refused` because the server would reject it
without an id, leaving the viewer unable to tell which request failed.

The viewing side does not yet do the rest of this page. The ten seconds of a try end
with the first message, so a server that writes it and then goes on beating without
answering keeps the try waiting ten seconds more for each repository it opens again, and
a command sent on a connection that still beats waits for its answer without limit. It
also bounds neither the length of a line it reads nor the number of bytes in a raw reply
it was waiting for, which need one limit between them, as a file read on the viewing
machine has none either.

## Trying it

The tests are `src-tauri/tests/suite/serve.rs`, which drives the built binary on its
standard streams and through `--port`, and `src-tauri/tests/suite/serve_session.rs`, which
runs one session inside the test with a clock the test drives.
