# A repository on another machine is served by Trunk running beside it

Status: accepted 2026-12-02 (TRUNK-546), before any of it was built. João asked for
the outcome in the first paragraph. Three choices here were made without his direction
and stay unsettled until he rules: serving writes as well as reads, requiring the same
Trunk version on both machines, and using the Trunk installed on the other machine as
the server.

`2026-12-03-machines-reach-each-other-through-tailscale-serve.md` replaces its section
"The transport is the user's own ssh" and its bound on what the server gives a caller,
and amends its section "When the connection ends" for a server that outlives a
connection.

Agents write code in repositories on several of the user's machines, reached over
their tailnet. The user sits at one machine and wants Trunk there to show, live, a
repository on another: its graph, its uncommitted changes, its diffs, and the review
threads an agent on that machine answers with `trunk review`.

This record holds the decisions about how, with the measurements behind them. The
last section lists what no measurement covers yet. A build step that depends on one of
those items proves it first.

Words used here: the **viewing machine** is where the window runs, the **repository's
machine** is the other one, and the **server** is the Trunk process started there.

## The backend runs on the repository's machine

Every command that reads or changes a repository runs in a Trunk process on the
repository's machine. Three facts force it:

- The review store is per machine. It is a SQLite file in the app's data directory,
  and `trunk review watch` is rung over a local socket. A comment written into the
  viewing machine's store never reaches an agent on the other machine.
- Git operations the user starts run the user's git with the repository's hooks and
  that machine's configuration (the git rule in `AGENTS.md`), and those live there.
- The watcher needs that machine's file events to keep the window live.

Sharing the other machine's screen needs no code, but it streams pixels, and it has
nothing to show on a machine nobody is logged in to. Two cheaper shapes were set aside
for the three reasons above, not by experiment. Mounting the
repository over the network puts the store and git on the wrong machine. Relaying the
agent's work as commits on a ref, fetched by the viewing machine, gives a read-only
view and needs a second design to carry comments back.

## A tab on another machine offers what a local tab offers

The server answers every repository command, including staging, commit, push and
rebase. What the user asked for is review: reading, live updates and comments. The
writes come along because leaving them out costs more than serving them. Serving a
command takes no code per command, while a read-only tab needs a second state for
every control that stages, commits, pushes or moves a ref, and each one is a place for
the window to look broken. Destructive actions keep the confirmations they have in a
local tab.

The server gives a caller nothing an SSH login as that user did not already give.

## The transport is the user's own ssh

The viewing Trunk starts the server by running the user's `ssh` with the host they
named, and talks to it on that process's standard input and output. Nothing listens on
a port. Authentication, encryption, host names, keys and jump hosts are whatever the
user's SSH configuration says. The repository's machine must accept SSH logins, which
on a Mac means Remote Login is on.

- The host the user typed is passed to `ssh` after `--`, so a name that starts with a
  dash is never read as an option.
- The stream starts at a marker line the server writes. A shell startup file that
  prints on a non-interactive login would otherwise corrupt the first message, so the
  viewing side discards everything before the marker.
- The two ends exchange a heartbeat on the stream. A viewing side that hears none
  treats the link as down without waiting for the next click, and a server that hears
  none exits, so a link that died without closing does not leave a server running.
  `sshd` does not do this by default (`ClientAliveInterval` is 0).

One connection per host stays open for as long as a tab on that host is open.
Measured on an Apple M5 Pro through a local `sshd`: an established stream adds
0.04 ms to a 120-byte round trip and 1.2 ms to a 256 KB one, and opening a connection
costs 58 to 63 ms before any network distance, so a connection per call would add a
round trip of its own.

## The server is the Trunk installed on the repository's machine

The viewing Trunk runs the Trunk that is installed on the other machine, at the path
the installer puts it (`/Applications/Trunk.app/Contents/MacOS/trunk` on a Mac). It
does not look on `PATH`: a non-interactive SSH command gets a minimal one, where the
installed `trunk` is not found even on a machine that has it (checked with a stripped
environment on a Mac with the Homebrew cask, whose `trunk` is a link to that path).

The agent on that machine answers review threads with that same installed binary, so
the server and `trunk review` always agree about the review store. Run against the
built binary (`src-tauri/tests/suite/serve.rs`): a comment written through the server
is listed by `trunk review threads`, a reply made with `trunk review reply` is pushed
to the viewer as `reviews-changed`, and each of two servers on one repository and one
store hears and lists a comment written through the other. Uploading the
viewing machine's own binary was the first design and was dropped for this reason:
the store migrates on open and an older binary refuses a newer store
(`docs/review-cli.md`), so a newer uploaded server would have upgraded the store and
locked out the agent's `trunk review`. The store's schema changed nine times between
2026-09-23 and 2026-11-11.

The two ends must be the same Trunk version, checked in the first message. The window
depends on the exact arguments and replies of 141 commands, so any other rule is a
compatibility promise across all of them. Trunk has shipped more than one release a
day (43 tags between 2026-11-01 and 2026-12-02), so the two machines will disagree
often. When they do, the tab names both versions and which machine is behind. Bringing
the other machine up to date from the viewing machine is wanted and not designed.

A development build names the server binary it talks to, since a development build's
version and data directory are not the installed app's.

## The server runs the existing commands on Tauri's mock runtime

`trunk serve` builds the repository commands the desktop app builds, and none of the
app commands, on `tauri::test::MockRuntime`, and never opens a window. The two sets
are named once, in `src-tauri/src/commands/registry.rs`, and the state behind them
comes from the same function for both applications (`backend` in
`src-tauri/src/lib.rs`, which is generic over the runtime). The release build
therefore enables Tauri's `test` feature. The messages the two ends exchange are in
`docs/architecture/serve-wire.md`.

What was measured, at tauri 2.12.5:

- The feature is `test = []` in Tauri's manifest and gates one module. `cargo tree`
  prints the same dependency tree with it and without it.
- One binary holding both the windowed app and a mock-runtime server links and runs on
  macOS and Linux. The second copy of the command layer adds 10.4 MB to the stripped
  macOS binary and 10.6 MB on Linux. On Linux, turning the feature on without using it
  adds 0.16 MB. The macOS binaries were built as release-profile examples, which also
  receive the `test-util` feature, so the macOS size is close, not exact.
- The server answered `open_repo`, `get_commit_graph` and `get_status` and pushed
  `repo-changed` from the real watcher, on Linux with no display variables set and on
  macOS with lookups of WindowServer and LaunchServices denied by a sandbox profile.
  First answer 49 to 99 ms on Linux, 71 to 88 ms on macOS, and 116 ms on macOS under
  the sandbox profile. Resident memory with one repository open: 55 MB on Linux, 26 MB
  on macOS. The Linux numbers are from an aarch64 container on a Mac.

Three rules follow from reading the mock runtime's source:

- The server never calls `App::run`. The mock runtime's loop sleeps one second per
  turn, so a task sent to the main thread would wait up to a second. Without `run`,
  such a task executes inline.
- Because `run` is skipped, the `.setup` hook never fires. The server starts what it
  needs from `setup_app` itself: the shell PATH lookup, the review-store poll, and
  following publications. Menu and window setup do not apply.
- The mock runtime leaves 19 calls unimplemented: monitors, themes, native window
  handles, exiting, and a few platform calls. A served command that reaches one
  panics. The commands that could are app-level ones (installing an update, the
  traffic-light zoom), which stay on the viewing machine.

Tauri calls the module unstable, and `Cargo.toml` accepts any 2.x. The project
already carries that risk: the application harness that CI requires
(`docs/application-harness.md`) is built on the same module, so a break shows on the
upgrade commit either way.

### What was ruled out

- The real runtime with no window. On Linux it panics when the event loop is created,
  because tao initializes GTK before any window exists. On macOS it never became ready
  with WindowServer denied. With zero windows there is also no webview to deliver a
  command to, and a hidden window starts WebKit: 117 MB plus three helper processes
  on macOS, 511 MB under a virtual display on Linux.
- Calling the generated command handler with no runtime. Its input holds a webview
  whose constructor is private to Tauri.
- Owning a copy of the mock runtime. It works with the `test` feature off, at the
  price of 1,425 copied lines, five new direct dependencies and four traits of an
  explicitly unstable crate to keep in step. It remains the way out if Tauri removes
  the module.

### What this does not give: a Linux machine with no desktop libraries

Any binary that links Tauri needs GTK and WebKit's shared libraries to load on Linux,
whichever runtime it then uses. The released AppImage (v0.73.2, amd64), unpacked with
`--appimage-extract` in a plain `ubuntu:22.04` container, fails to start even for
`trunk review --help`: it does not bundle fontconfig, X11, Wayland, GL or harfbuzz. So
the server runs on a Mac, and on a Linux machine that has a desktop's libraries.

The path to a bare Linux machine is a command core with no Tauri in it: one context
value in place of the managed state, an event sink in place of `AppHandle::emit`, and
a server crate that does not depend on Tauri. A count of the command layer says it is
smaller than it looks (98 of 106 `*_inner` functions already take no Tauri type, and
for 89 of the 96 commands that take a handle it stands for an event sink, a state
lookup and the data directory), but nothing has built it. The machines this was
written for are Macs, so it is not the first step.

## What goes to which machine

- **Repository commands** go to the server that holds the repository. 141 commands
  take the repository path. The window's name for a repository on another machine
  carries the host, and routing reads the host from that name. The path alone cannot
  route, because two machines with the same user have the same paths.
- **App commands** stay on the viewing machine: updates, preferences, tabs,
  performance logging, the traffic-light zoom, the file-label style, merge-output
  highlighting and the comment preview. Listening for an event is local too.
- **Events** from a server are delivered to the window marked with the connection
  they came from.
- **Assets.** The window loads images, in previews and in rendered markdown, from
  `trunk-asset://` URLs that the local process resolves against its own open
  repositories. For a tab on another machine those bytes come from that machine's
  server. Resolving such a URL locally would show nothing, or the wrong machine's file
  when the same path is open in a local tab.
- **What the viewing machine remembers about a repository** is keyed by host and path,
  never by path alone: recent repositories, tabs, hidden refs, column widths and
  commit-message drafts. The same path on two machines is two repositories.

## A server is not trusted with the window

A reply from a server is data from another machine, one where the code under review
runs. The window injects the markup a reply carries.

What that markup can do, observed on 2026-12-04 in a hidden drive build, which serves
the window as a release does under the policy in `src-tauri/tauri.conf.json`: script
does not run. An `onerror` attribute was refused as `script-src-attr`, a
`javascript:` link ran nothing, and a `style` attribute did not apply. The policy
names `'unsafe-inline'`. Why it has no effect was not checked: the likely cause is
that Tauri adds hashes to the policy, and a policy with a hash ignores
`'unsafe-inline'`. A class does apply: `fixed inset-0` laid an element over the
whole window. So the markup can draw over the app, as a dialog or a button that is
not Trunk's. That is reason enough on its own, and the policy is one setting away
from letting script through.

- Markup a server returns is sanitized on the viewing machine before the window
  injects it, with the policy Trunk's own rendering is sanitized with: the tags,
  attributes, classes and URL schemes in `src-tauri/src/markup.rs`.
- A server may send only repository events. An event name that belongs to the app,
  such as an update notice, is dropped when it arrives from a server.

### Where the markup is sanitized again

Markup crosses to the window as an object, `{"markup": "<p>…</p>"}`, the `Markup`
type on both sides. Every answer a request waits for is walked when it arrives on
the connection, and each `markup` field in it, at any depth, is sanitized again. An
answer with a `markup` field that holds anything but text is refused as a
misanswer, as an answer of the wrong kind is: no Trunk sends one, so the window
says the other machine answered wrongly instead of drawing an empty comment. The
window injects markup only through `markup()` in `src/lib/markup.ts`, which reads a
`Markup` and nothing else. A `Markup` there is a branded type that no object the
window builds satisfies, so markup assembled in the window fails the type check, and
`src/markup-classes.test.ts` fails on a `{@html}` that injects anything but that
`markup()`, imported under its own name and handed a value it did not build in place.
No other way into the page is open: `scripts/biome/html-sinks.grit` fails script
under `src/` that writes HTML through `innerHTML`, `insertAdjacentHTML`, a parser or
`document.write`, and the same test fails a `bind:innerHTML` or a `srcdoc` in a
component. The two ends meet in one shape, so no list of commands or
fields says what carries markup:

- A command added later that returns markup is sanitized without being named anywhere,
  because the only way Rust renders markup is `Markup::sanitized`.
- A reply that sends markup under another shape renders nothing, because `markup()`
  reads only the `markup` field.

Two other places were weighed:

- **One component in the window with a sanitizer of its own.** It would
  cover every `{@html}` by construction. It was ruled out because it needs a second
  policy, in JavaScript, beside ammonia's, plus a new dependency to run it. The two
  policies would drift, and only the visual suite would see it.
- **Sanitizing the fields of each command's reply by name.** This is a list. A command
  added later and missing from it is not sanitized, and nothing fails.

This was decided in the TRUNK-546.4 follow-up from the sources above. No independent
advisor checked it.

## The wire

- Requests are answered concurrently, and any number are in flight on the one stream.
  The window sends its calls in waves, and a wave costs one round trip only if nothing
  queues it. The spike's server answered one call at a time, so this is a rule for the
  server, not a measurement of one.
- Events are pushed down the stream. Polling for them every 100 ms added a median of
  31 to 164 ms to a working-tree change becoming visible.
- Large replies are compressed. With the downlink held to 10 Mbit/s and a 20 ms round
  trip, the next page of history took 324 ms uncompressed and 138 ms with zstd (the
  machine was under less load during the zstd run, which flatters it by an unknown
  amount). Whether a large reply must also be cut into pieces so that it does not
  hold small ones behind it is left to a measurement on a real link.

## When the connection ends

- The tab keeps what it last showed, says it is disconnected, and reconnects on its
  own. A request in flight fails with an error the window can tell from a git failure.
- A tab put back at launch, or by reopening its group, while its machine is away waits
  the same way with nothing to show yet, and opens once the machine is connected. A
  machine asleep or on another version of Trunk is away for a while, so closing the tab
  would lose it at every update, and only a repository that is gone closes its tab.
- After a reconnect the window opens the repository again and re-reads everything. A
  new server holds none of the old one's state, and events sent while the link was
  down are gone. Lost with the old server: the branch a delete could have put back,
  and the hold on a running fetch, pull or push, so the new server can neither show
  nor cancel one the old server started.
- A git operation the server started keeps running when the connection drops, because
  the server waits for it. However the stream ends (its input closes, a signal
  arrives, it hears nothing for its silence limit, or a write fails), the server takes
  no more requests and lets each command it has taken finish before it exits, so the
  repository is not left mid-write by a closed laptop lid. A process group does not
  give this: only the remote operations and the merge editor's save start git in a
  group of their own, and a commit, merge or rebase runs in the server's.

## What a round trip costs the window

Measured by holding every request, reply and event between the real window and the
headless backend for half the stated round-trip time each way, on a clone of this
repository (4,304 commits), seven runs per cell. Times are medians from the gesture to
the result being on screen.

| Step | Round trips | 20 ms round trip | 100 ms round trip |
|------|-------------|------------------|-------------------|
| Open a repository | 3 | 348 ms | 563 ms |
| Scroll to the next page of history | 1 | 79 ms | 156 ms |
| Select a commit | 1 | 42 ms | 130 ms |
| Open a file's diff (222 KB reply) | 1 | 300 ms | 380 ms |
| Open the uncommitted changes | 1 | 68 ms | 151 ms |
| Open an uncommitted file's diff | 1 | 84 ms | 166 ms |
| A file changes on disk | 1.5 | 77 ms | 195 ms |
| Stage a file | 1 | 37 ms | 117 ms |

The backend was a debug build answering one call at a time. The large diff takes
296 ms with no delay at all, about 260 ms of it in the backend. A release build was
not measured.

The harness delayed every call, including the two that stay local under the routing
above. Opening a repository shows three round trips because the first graph page
waits for a preference read and an event-listener registration that both wait for
`open_repo`. With those two local, the chain is `open_repo` then `get_commit_graph`:
two round trips. A repository with stored hidden refs adds a third, since the window
sends `set_ref_visibility` before it reads the first page, and the measured clone had
none.

The file-change row starts when the backend publishes the change. The harness had the
watcher off, so the watcher's own delay (a 25 ms gather window and a 300 ms pacing
interval in `src-tauri/src/watcher.rs`) is on top of it.

The bar is relative: a step in a tab on another machine costs what it costs in a local
tab plus one round trip. Absolute times are the local tab's business, where opening
this repository already took 259 ms and the large diff 296 ms with no delay at all.
Three rules follow:

- A step the user waits on costs one round trip. Opening a repository is the one step
  that does not meet this today.
- A change on disk does not resend what the window already has. One new untracked
  file re-sent 572 KB, almost all of it every loaded graph row, and that reply grows
  with how far the user has scrolled.
- Follow-up reads that do not depend on each other are sent together. Commit stats go
  out in serial chunks of 32 rows today, and a stage is followed by two more serial
  round trips before the counts settle.

## Not measured yet

- Anything across a real link between two machines: jitter, loss, relayed paths, real
  bandwidth.
- An SSH login to a Mac. A process started by `sshd` is outside the GUI login session,
  so the login keychain, the agent socket and a graphical passphrase prompt may not be
  there. Push, pull and signed commits from a tab on another machine may then fail
  where the same command works in that machine's terminal.
- The desktop app open on the repository's machine, on the same repository and store
  as a server: whether a server session raises it, and whether its preferences and
  window state are left alone.
- A release build of the backend, and a server answering calls concurrently.
- The watcher's delay, and whether staging in the shipped app triggers the full
  572 KB refresh through the watcher.
- The measurement harness is not in the repository, so none of the numbers above can
  be reproduced from a clone.

## Not decided here

How the user picks a repository on another machine, how the other machine's Trunk is
brought up to date from the viewing machine, a browser or phone client over HTTP, a
view across all machines, and the Linux machine with no desktop libraries.
