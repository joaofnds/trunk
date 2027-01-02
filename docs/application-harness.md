# The application harness

A test drives the real Svelte component tree in a headless DOM, `invoke` reaches the real
`#[tauri::command]` functions, and those run against a real git repository on disk. No Tauri
IPC mock sits anywhere in the path.

```bash
just app-test
```

The recipe builds `src-tauri/examples/app_host` and the `trunk` binary, which the agent driver
runs as the CLI, and runs `vitest.app.config.ts` over `tests/app/`. It is part of `just check`
and mirrored by the `Application Harness` job in CI, a required check on `main`. The files
named in the justfile's `file_event_app_tests` wait on a real watch on the other machine, and
fseventsd falls behind on a Mac that has just built, so they run apart, in
`just app-test-file-events`, which `just file-events` and the same CI job run. It is
deliberately not inside the `vitest` recipe: `just front` and `just quick` are the tiers run
most, and neither should wait on a Rust artifact.

Name test files to run only those, as in `just app-test tests/app/file-history.test.ts`. The
build still runs first, because a host left from before a Rust edit answers with the old code,
and a test then fails for a reason the source no longer holds.

## How it fits together

```
tests/app/setup.ts           gives each test file's page what jsdom lacks
tests/app/*.test.ts          the tests
  └─ harness/index.ts        setup() / teardown()
       ├─ harness/host-client.ts   one host process per test, newline-delimited JSON
       │    ├─ other-machines.ts   the machines that host reaches, and the network between
       │    ├─ stalled-host.ts     the record of a host that stopped answering
       │    └─ cli-runs.ts         the `trunk` runs a test starts
       ├─ harness/internals.ts     window.__TAURI_INTERNALS__, the invoke router
       ├─ harness/routed-fakes.ts  the fakes a page is given, here and on the measurement page
       ├─ fakes/                   menu, dialog, clipboard, opener, window, webview, path,
       │                           scheduler, host channel
       └─ drivers/                 repo, branches, staging, remote, review, comment composer,
                                   thread cards, commit notes, file finder, diff pane,
                                   search, recent picker, connection band, machines,
                                   toolbar, rebase editor, merge editor, message editor, dom,
                                   events, agent
```

`setup()` spawns a host, seeds a repository, installs the transport seam, lays the lists
out, and mounts the same root `src/main.ts` mounts with the same two side effects. `teardown()`
unmounts, lets go of every command the test still held back, waits until the application's
last commands are answered, ends any `trunk` run `HostClient.cli` started that has not
exited, reaps the process and removes its tempdir. The application queues its saves in
module state, which every test of a file shares, so a save cut off by the end of one test
would hold back the same save in the next. The host exits by itself when asked, in
milliseconds, and leaves the commands still running unanswered. One that has not exited after
5 s is killed. A host whose input ends before it is asked to shut down ends at once with
status 1, so it does not outlive a runner that died.

**The host** (`src-tauri/examples/app_host/main.rs`) builds the real application on
`tauri::test::MockRuntime` from `trunk_lib::configure`, with the real capability set from
`trunk_lib::context()`. `src-tauri/src/headless.rs` owns that build, the one `main` webview and
the delivery of a command to it. The host reads one request to a line on stdin, which `Verb`
in `src-tauri/examples/app_host/protocol.rs` names, and answers a command when it finishes, so
the requests after it are served meanwhile, as the application serves them.
One host process is one application is one test, and each gets a fresh tempdir
`HOME`, so every managed state and the resolved `app_data_dir` isolate without
a reset step. The repositories a host seeds are in that `HOME` too and go with it, once the
host and the programs it left running have ended, since a git it was starting aborts when
its folder goes first. Writing to the installed app's data directory is
structurally impossible.

The host injects a `ReleaseSource` returning a stable `v0.0.0` GitHub response,
so release checks report no newer version without contacting GitHub. The real
`updates_check` command still performs admission, parsing, state transitions and
event delivery, with cancellation and a deadline around the injected source.
The GUI composition uses the real GitHub source.

`seedRepo` builds through `TestContext::builder` with `packed()`: the objects stay in memory
while the steps run and land in the seeded repository as one pack. The bare remote a `remote`
step creates is a repository of its own and outside that pack. Only what a commit reaches is
packed, so a packed build panics when a ref or the index names anything else, such as an
annotated tag or the content a stopped merge combined from both sides. Built loose, the 441- and 450-commit histories of
`rebuilt-graph-depth.test.ts` and `graph-paging.test.ts` took 9 to 12 s inside the full suite
against 3.3 s alone, because their thousands of small file writes slow down while other
processes write to the disk. On a busy machine that pushed rebuilt-graph-depth's `beforeAll`
past the 20 s hook limit and graph-paging's one test, which seeds inside itself, past its 60 s
limit. Packed, the same seeds measured 2.5 to 4.1 s in five full runs (2026-10-30).
The builder writes the index once, after the last step, in both modes.

**The seam is the global, never a module.** `@tauri-apps/api` reaches the runtime only through
`window.__TAURI_INTERNALS__`. Installing that before the root mounts means no `vi.mock`, no
hoisting, and nothing in `tests/app/harness/`, `tests/app/drivers/` or `tests/app/fakes/`
imports vitest — which is what makes the harness usable from another runner. A test asserts
that by inspection.

**Trunk's commands and the two event-registration commands go to the host.** The ACL check,
the event id allocation and the Rust registration are all real. Only the delivery hop is the
harness's: Tauri delivers an event by evaluating a script this side cannot observe, so the
host mirrors each emit onto stdout and the harness dispatches from its own id map. That map is filled on the registration's reply line itself, through the channel's
`onReply` hook, not in a `.then` on the reply promise: the stdout reader fires every line of
one chunk before a microtask runs, so a listener filled by promise callback lost any event
that shared a chunk with its own registration reply, with the host having answered everything.
The window listens and never emits. The host's own `emit` verb, which `driver.events` uses to
mirror the menu and the review poll, calls `app.emit` directly.

**Every other `plugin:` command goes to its Fake**, and one with no Fake and no host route
throws naming itself. That branch is load-bearing: nine commands answered `undefined` over the
old mocked transport with nothing noticing.

The menu Fake is the one worth knowing about. `@tauri-apps/api/menu` keeps no JavaScript
state — `isEnabled()` is an `invoke` — and it replaces every item's action with a `Channel`,
so a Fake that stored the action and called it would fire nothing. The Fake serializes the
argument object it is handed, decodes the `__CHANNEL__:` reference, and dispatches through
`runCallback`. That is what makes `driver.contextMenu.choose("Interactive Rebase…")` a
gesture, and what lets a test read an item's `enabled` flag by its label.

## Finding a scenario

`tests/app/` holds one workflow to a file, and a file's name says which. A repository that
several files seed is in `tests/app/histories/`, and a gesture several files make is in
`tests/app/drivers/`. Run git in a test through `git` in `tests/app/harness/git.ts`, which
keeps the developer's own configuration out, since a commit signed by it or a diff it
reorders passes on one machine and fails on the next.

What the app does with its panes shapes three gestures:

- Opening a file through the finder takes the center pane from the review panel, so a test
  that reads a thread card afterwards opens the panel again first. `app.openTrackedFile(query)`
  is the finder gesture.
- A file no change touches opens as a full file, so `driver.review.selectLine` and
  `driver.review.commentOnSelection` reach its lines without a mode switch.
- The diff can show a card for the thread the review panel shows, so scope a card query to the
  panel when the panel is the subject.

A Markdown paragraph that is only reworded renders as marks inside one block. A test that
expects a red block and a green one needs the deleted and the added paragraph apart.

The injected scheduler stays frozen for exact deadline assertions. An eventual-state `waitFor`
advances virtual time by its 5 ms polling interval, so ordinary gestures can observe scheduled
application work while longer interaction timers keep their ordering. Use `app.advanceBy(ms)`
when the deadline itself is the assertion; the condition is checked before `waitFor` advances
anything.

## Driving a repository on another machine

The files are `tests/app/remote-*.test.ts`.
`app.openByName("tailnet://delta<path>")` answers the folder
dialog with that name, and the tab shows that repository's commits, read by a
session of the `trunk serve --port 0` listening for that machine, which the harness
started. `app.openOnDelta(subject)` opens the seeded
repository that way and returns once the tab lists the commit with that subject, which is
how a scenario that is about something else gets there. `setup({ otherMachines: true })` puts
the host on a tailnet of stand-ins, in `tests/app/harness/tailnet.ts`. The host is given
`tests/support/tailscale-stand-in` as its Tailscale client, which prints a status the harness
writes, and every machine it dials reaches one stand-in for Tailscale Serve on a loopback port,
through `TRUNK_TAILNET_AT`. That stand-in holds a certificate for every name on the tailnet,
signed by a root the harness makes for the run and the host trusts through
`TRUNK_TAILNET_ROOT`, and forwards each request with the login header Serve sets to a
`trunk serve --port 0` it starts for that machine on its first connection. Each of those runs
on this machine, under a home of its own inside the host's tempdir, so it is the built `trunk`
and its review store is never the user's. The harness records each session's process from what
the server prints, and `teardown()` waits for every session to end and every connection the
host made to close before it removes the tempdir, so a test that leaves either fails in its
teardown. `setup({ otherMachines: true, reachedAs: "another login" })` has the stand-in say
each request comes from a login other than the machine's own, and `reachedAs: "a tagged
device"` has it say no login at all, as Serve does for a tagged device. What the tab says
when the machine refuses either is in `tests/app/remote-another-login.test.ts` and
`tests/app/remote-tagged-device.test.ts`.
`app.machines.endServers()` ends each session running from outside the application, the
way a crash does, and returns once those have gone. What the tab asks for next is served by a
session the application has to begin, and a tab still asking when its session ends may have
that session before the call returns. The machine named `unreachable` is the one the stand-in
drops every connection to during its TLS handshake. Without the option the host is given no
Tailscale client and reaches no machine. The host watches no repository, but a server it starts does,
so a file `app.repo.writeWorkingTreeFile` writes in a repository open on delta reaches the
tab with no call to `app.events.externalChange`, and so does the report each server makes of
the whole repository once its watch has begun. A test there waits for what the tab shows.

Opening a repository on another machine from the recent picker, in
`tests/app/remote-recent-picker.test.ts`: `app.machines.listRecent(paths)` writes the
preferences the Trunk there keeps, so delta lists those paths as recent, and
`app.machines.addWorktree(below)` adds a linked worktree of the seeded repository at that
path under delta's home, as an agent there makes one, where the Trunk there never opened it. `app.recentPicker.open()` presses Cmd+R,
`app.recentPicker.enterMachine("delta")` goes into delta once the picker says it shares, and
`app.recentPicker.choose(words)` clicks the option whose words start with `words`, as a repository
among delta's folders reads "<folder> Repository". `app.recentPicker.showHiddenFolders()` presses
Cmd+Shift+. in the field while the picker browses a machine's folders.

A machine that stops answering, one scenario to a file: what the tab says of it, in
`tests/app/remote-not-connected.test.ts`, a commit selected meanwhile, in
`tests/app/remote-not-connected-call.test.ts`, the machine answering again, in
`tests/app/remote-reconnect.test.ts`, Retry, in `tests/app/remote-retry.test.ts`, and a
server that ends while its machine still answers, which the tab says nothing of, in
`tests/app/remote-server-replaced-quietly.test.ts`.
`app.machines.deltaStopsAnswering()` takes delta off the network: it signs the machine
`not-answering`, which makes the stand-in for Serve drop each connection to it during the
TLS handshake, as for `unreachable`, and then ends its sessions. `app.machines.deltaAnswersAgain()`
takes the sign away. `app.machines.loseDelta()` does the first and returns what the tab then says,
which `app.connectionBand.notConnected()` reads: the sentence, the reason and the buttons offered, or null
while the tab says nothing of the machine.
`app.toasts()` leaves that band out. The window's tries at reconnecting are timers of
the injected scheduler, armed as background timers, so `app.settled()` does not wait for
one, no wait fires one however long it takes, and a scenario makes one fall due with
`app.advanceBy(LONGEST_WAIT_MS)`, the longest wait between two tries, which is enough
whatever the schedule has reached. `app.connectionBand.retry()` presses Retry, and
`app.triesAtReconnecting()` counts the tries the window asked for, which is how a
scenario tells a try the press made from one a timer made, and how the last scenario
knows the tab never heard of a lost connection.

A machine that never answers, one scenario to a file: what the tab says once the try at
connecting again has had its time, in `tests/app/remote-never-answers.test.ts`, a first
open of a repository there, in `tests/app/remote-never-answers-open.test.ts`, the machine
answering again after tries it never answered, in
`tests/app/remote-never-answers-comes-back.test.ts`, Retry, in
`tests/app/remote-never-answers-retry.test.ts`, a repository opened on another machine
while the try waits, in `tests/app/remote-never-answers-other-machine.test.ts`, and the
connection of a try that was given up, in
`tests/app/remote-never-answers-closes-connection.test.ts`.
What the tab says, and answers a pressed commit with, once a try at connecting again
has gone on for longer than goes unsaid and is still under way is in
`tests/app/remote-outlasts-grace.test.ts`.
`app.machines.goesSilent(machine)` signs the machine `hanging` and ends its sessions. The stand-in
for Serve then finishes the TLS handshake of each connection to that machine and never
answers its request: it counts the connection as never answered and reads it to the end,
which comes when the host closes it or exits, so `teardown()` waits for those connections
as it does for the sessions. `app.machines.deltaAnswersAgain()` takes that sign away too.

A link that goes quiet without closing, as one to a machine whose lid was closed does,
is in `tests/app/remote-goes-quiet.test.ts`. `app.machines.deltaGoesQuiet()` signs delta
`quiet`: the stand-in for Serve stops carrying anything either way on each link it
holds to delta and ends the session behind it, while the link stays open, and treats
every new connection as it treats one to a `hanging` machine.
`app.machines.linkSilenceRunsOut()` cuts every link the host holds, as three beats with nothing
arriving do by the clock, and fails when the host held none.

What the application leaves running on another machine, one scenario to a file: after it
quits with a repository open there, in `tests/app/remote-quit-connected.test.ts`, after it
quits during a try at a machine that never connects, in
`tests/app/remote-quit-connecting.test.ts`, and after the link is cut, in
`tests/app/remote-link-cut.test.ts`. What a host ended by a signal leaves is
`tests/app/host-ended-by-signal.test.ts`, with no window: `host.endedBy(signal)` sends the
host the signal and returns once its process has gone.
`app.quit()` sends the host the `shutdown` verb, on which the application does what it does
as it exits, and returns once the host's process has gone. `app.machines.leftRunning()`
gives each session and each unanswered connection the time of a wait to end and returns the
ones still running, so a scenario expects none. `app.machines.deltaNeverConnects()` signs the machine
`connecting` and ends its sessions. The stand-in for Serve then never finishes the TLS
handshake of a connection to that machine, as when what it is sent is dropped on the way,
and holds it open until the host closes it, or `teardown()` closes the stand-in.

The host gives the application a grace and a time for a try that no clock moves
(`src-tauri/tests/common/deadlines.rs`). `app.machines.connectingTakesTooLong()` waits for a
connection the stand-in left unanswered, sends the host `connectDeadlinePasses`, which
gives up every try being made, and returns once the connections they waited on have closed
and the window is settled. A try given up runs
out of grace first, as it does by the clock, so the tab of a machine that went silent says
it is not connected before it says why. The window has then heard how a try it asked for
went. A try the app made by itself when a connection ended is told to the window later, so
a scenario waits for the tab to say why, with `app.connectionBand.saysWhyNotConnected()`, as
`app.machines.loseDeltaToSilence()` does. The verb answers with how many tries began since it was
last sent, and the driver fails when that is none, which says the time ran out with no try
to give up. `app.machines.connectingOutlastsItsGrace()` does the same with `connectGracePasses`,
which has every try being made run out of grace and gives none up, so the try is still
under way when it returns. What a command for a machine sees while a try at it waits and
its grace has not run out is tested in `src-tauri/tests/suite/machines/`.
`app.machines.loseDeltaToSilence()` takes delta away this way and returns what the tab says,
`app.machines.connectionWaits()` returns once a try waits, `app.machines.connectionsLeftWaiting()` lists the
unanswered connections still running, and `app.machines.connectionsNeverAnswered()` lists them all.
`app.newTab()` adds an empty tab beside the ones open, which is where the scenario about
another machine opens its repository.

What the tab changes in a repository on another machine, one scenario to a file: an Undo
of its newest commit and the Redo that puts it back, in `tests/app/remote-undo.test.ts`,
and a file staged and committed, in `tests/app/remote-commit.test.ts`. The commit scenario
also reads the repository with `git` where the stand-in keeps it. The application has no
repository open at that path, so a commit found there is one the server made.

A comment the agent on that machine reads and answers, in `tests/app/remote-review.test.ts`.
`app.agentOnDelta` is that agent. It runs `trunk review` in the repository's directory
under the home the stand-in gives a server, so it reads and writes the review store that
server uses, with the verbs the agent's guide names: `list`, `threads --json` and `reply`.
`app.agent` reads the host's own store, which the scenario finds empty. A server runs the
review store poll the host leaves off, so the reply reaches the tab the way it does in the
app, and the scenario waits for what the tab shows. It never calls
`app.events.reviewStoreChanged()`: that emit is the host's own, and the tab reads its
reviews again for it whether or not anything the server pushed reached the window.

The images of a repository on another machine, one scenario to a file: an image changed
since its commit, read on both sides of its diff, in `tests/app/remote-image-diff.test.ts`,
and the images a Markdown file refers to, read from the rendered view, one of them a file
its commit does not hold, in `tests/app/remote-markdown-images.test.ts`.
jsdom loads no image, so an `<img>` in the page says only which address it names.
`app.imageAtRaw(src)` asks the host for that address through the `asset` verb, which calls
the function the `trunk-asset://` protocol answers the webview with, and returns the status,
every header and the bytes. `app.imageAt(src)` throws when nothing is served there, and
returns the bytes with the type the answer declares. A scenario compares the bytes with the
ones it seeded. A `binaryFile` step writes a file into the seeded repository from its bytes,
since a `file` step writes text, and the image holds other bytes at each revision, so a view
that read the wrong revision fails on them. The stand-in keeps the repository on this
machine, so the scenario never opens it by its local path: an address the viewing Trunk
could read for itself would pass without the server. The headers that keep a served file
from running as a document are the same for every image, so one scenario asserts them, on
an image of a repository on this machine in `tests/app/image-diff.test.ts`.

## What it does not cover

The filesystem watcher is off — `WatcherState::disabled()`, so `open_repo` runs unchanged while
no watch is created — and `driver.events.externalChange(path)` calls the
`publish_worktree_change` in `repo_changed.rs` that the watcher calls, defaulting to the unscoped
payload the write commands emit; pass changed paths as its second argument to emit a scoped one. What that gives up is one link:
whether the watcher itself fires.

The macOS traffic-light reposition is off too, through `TrafficLights::disabled()`.
`WebviewWindow::ns_window()` under `MockRuntime` is built from a dangling `NSView*`, so asking
for the native window there segfaults the process. The command still runs; only the AppKit call
is skipped.

The review store poll is off, because the app's `.setup()` starts it and the host never runs
`.setup()`, which reaches the same dangling `NSView*`. A store write from outside the app, such
as `trunk review reply` from the CLI, reaches the page only on a read the app makes for its own
reasons: mounting the review panel, selecting a review, or an app write that emits
`reviews-changed`. To deliver one when the poll would, call `driver.events.reviewStoreChanged()`,
which has the host emit `reviews-changed` with a `null` payload the way
`driver.events.externalChange` emits `repo-changed`. The listener only arms a coalesced refresh
on the harness's scheduler, so wait on the state the refresh brings with `app.elapseUntil`.
`driver.agent.reply(thread, text)` runs `trunk review reply` in the host's environment.
`HostClient` sets `TRUNK_DATA_DIR` there for every host and every CLI run, so both open one
store inside the scenario's home whatever the shell exports, even when `target/debug/trunk` was
last built by `just dev` or `just dev-app`, which give it the dev identifier and its own
directory. `tests/app/unread-reply.test.ts` drives that route through the panel's mark of a
shown reply. Two links are given up: whether the poll notices the write, and the branch that
derives the store's directory from the identifier, which `data_dir_matches_the_app_handles` in
`src-tauri/src/data_folder/tests.rs` pins against a mock context instead.

### What a headless DOM cannot see

A headless DOM cannot observe layout and paint, WKWebView-specific rendering, native OS chrome,
or real pointer gestures. Three tools see them:

- `just visual` renders the application in WebKit, to measure where things sit or to compare a
  picture. It runs in `just check` ([visual-regression.md](visual-regression.md)).
- `just measure` serves the application to a browser for a question asked once, under Measuring
  the rendered DOM below.
- The drive route runs the real app, with the system's own webview, menus, mouse and keys
  ([build-environment.md](build-environment.md)).

Scroll and virtualization it *can* observe, since it measures by role.
jsdom lays nothing out, so the harness supplies the layout — but a stub that answers one height
for every element conflates the scroll viewport with the rows inside it, and a virtual list then
measures a row as tall as the whole viewport. One row fills the viewport, the visible range never
leaves 0, and nothing can be scrolled however short a viewport the test asks for. Both harnesses
share `src/__tests__/helpers/virtual-list-layout.ts` instead: the viewport measures the height the
test asked for, the mounted rows measure the real row height each, and the list's own arithmetic
decides the rest.
That module also installs a `ResizeObserver` that reports the first observation of each element,
without which the list is never told its rows have a size and never measures them at all. Nothing
watches for a later resize, so a test that changes an element's size and waits for a callback waits
forever. `reportSizes` in `src/__tests__/helpers/fake-resize-observer.ts`, which it is built on, gives a
component test a `report()` to call instead.

`src/__tests__/helpers/fill-in-platform.ts` gives the page of every test file, here and under `src`,
what jsdom lacks. Among it is `FakeIntersectionObserver`
(`src/__tests__/helpers/fake-intersection-observer.ts`), the page's `IntersectionObserver`. It reports every element outside its root until the test places it:
`FakeIntersectionObserver.enter(element)` puts it in view and `leave` takes it out. A scroll
moves nothing into view, so the review panel marks no reply seen until the test enters the
reply's element. Those two ignore the observer's `rootMargin`. `span(element, { top, bottom })`
places the element by its distance below the root's top edge instead, and each observer clips
it by its own top margin, which is how a test puts a reply under the panel's sticky bars.

The default viewport still fits every fixture unscrolled, so a test that says nothing about scroll
behaves as it always did. Pass `viewportHeight` to `setup()` for one that should scroll.

The same stub answers `clientWidth` as well as `clientHeight`, because the diff pane needs a width
too: `HunkView` withholds its rows entirely until the pane measures wider than zero, so a diff
opened without it renders no hunks at all and says nothing about why.

That width reaches `getBoundingClientRect()` as well, where the stub it replaced reported zero.
Anything measuring text off a rect therefore reads a real number under the harness: `row-metrics.ts`
now reports a `charWidthPx` of 12 where it reported 0, and the diff pane's computed content width
moves with it. Nothing asserts on the old zero, but a test that pins a width is pinning this stub's
arithmetic rather than the application's.

## Writing a test

```ts
const app = await setup({ repo: { steps: [
  { step: "file", path: "a.txt", content: "one" },
  { step: "commit", message: "First" },
] } });

await app.repo.open();

expect(app.repo.commitRows()).toEqual(["First"]);
```

The spec's steps map onto `RepositoryBuilder` in `src-tauri/git/src/test_repo/builder.rs`; add a
variant on both sides to reach a shape it cannot build yet. Commits are day-spaced unless a
step pins `at`, because the graph sorts `TOPOLOGICAL | TIME` and same-second commits sort
arbitrarily.

Repository-change consumers use a paced coalescer backed by the frozen
`FakeScheduler` installed through `mount`'s context option. An invalidation starts the read at
once when the last one finished at least 200 ms ago, and otherwise arms a deadline 200 ms after
it finished; later invalidations do not move it. While its command is active, a consumer
holds one pending catch-up and schedules that catch-up 200 ms after completion, unless an
explicit run is waiting on it, which starts as soon as the command completes. Consumers
remain independent, so a held status read does not hold graph refresh. Every other owned
timer (`docs/development-terms.md`) lands in the same scheduler. Release polling is marked as
background work: future polls do not keep an interaction unsettled. Every wait moves the
clock and fires the foreground timers that come due. A background timer that comes due
during a wait stays armed until the scenario calls `app.advanceBy`, so a host that answers
slowly never starts a poll or a reconnect the scenario did not ask for. No wall-clock
window outlasts the clock, so a test advances it deliberately:

- `app.elapse()` fires the foreground deadlines armed so far. Use it after a gesture that
  produces one `repo-changed` emit. A reader that finished 200 ms or more of virtual time ago
  starts at once and arms nothing, so there may be nothing to fire, and the assertion after it
  waits on the state it expects.
- `app.advanceBy(ms)` advances virtual time and fires the deadlines reached by then,
  background ones included.
  Use it to distinguish a fixed deadline from a trailing debounce.
- `app.elapseUntil(description, condition)` waits for `condition`, advancing through foreground deadlines.
  Use it when one user action produces several emits, such as a revert, an undo or a redo, so the
  test asserts on the state it wants rather than counting emits it does not control.
- `app.settled()` runs every refresh out. Use it before a gesture a re-render would disturb:
  a refresh landing mid-selection discards the selection.
- `app.settledAfterQuestions(count)` waits until the app has asked `count` questions, then
  settles. Use it after a gesture that asks first. The dialog plugin loads on the first
  question, outside any command the harness counts, so `settled()` alone can return before
  the question is asked.

Read a working-tree file only after the write that changes it has settled, never in a poll
waiting for that write. On macOS a discard refuses a file another process holds open, so the
poll's own read can make the discard fail.

A negative assertion that no foreground work was scheduled reads
`app.scheduler.pendingForeground`; `pending` counts background timers too. After
a Copy click, a first End review or Delete click, or a keystroke in the composer, a pending
timer is that affordance's and not a refetch.

`waitFor`'s 5 000 ms deadline is a safety net, not a budget, and it is not the thing to raise
when a run goes red. Measured over 448 waits, 336 on a quiet machine and 112 with the CPU
oversubscribed two to one: the slowest legitimate wait was 849 ms, the mean was 51 ms, and
none reached one second. That slowest wait was the quiet window the harness paid out before
the fake scheduler replaced it. Load did not move those figures — the loaded suite took 23 s
of wall against a 7.4 s median and its slowest wait was 801 ms — because a wait is bounded by
a round trip, not by the clock. So a wait that
reaches 5 000 ms is one whose state never arrived, and a longer deadline only makes the same
failure take longer to report.

A timeout therefore reports what the host was still owed. `setup()` registers
`HostClient.describeOutstanding()` with the wait module, so every expiry prints each
outstanding command with its age, whether the host process is still running, whatever it
wrote to stderr, the application's clock with the times its foreground timers are due, and
what the window says in its toasts, bands and notices with what an open list offers, since a
command the host answered with a failure leaves nothing outstanding. The two readings differ: a command with a large
age means the host never answered, and no outstanding command means it answered and the
frontend did not act on the reply. Those want different fixes, and a red run without this
cannot tell them apart. The accounting starts when `invoke` is entered rather than when the
request is sent, so a command the stall knob is deliberately starving still reads as
outstanding.

A test that reads the window before the reply it depends on passes on a quiet machine and
fails now and then on a busy one. The stall knob makes it fail on every run, by holding
each request of the commands whose name contains a text for a time before it is sent:

```bash
TRUNK_HOST_STALL_MS=600 TRUNK_HOST_STALL_CMD=diff_commit_file \
	mise exec -- bun run test:app tests/app/file-version-way-back.test.ts
```

Name the command a failing assertion depends on, or run the whole suite once for each
command a change touches. A failure under the knob is either a test that has to wait for
what it asserts, or a view that draws something wrong until the reply lands.

A hook that expires, such as a `beforeAll` whose spawn or seed never returns, fails in vitest
and never reaches a wait, so it prints none of that. The host client covers it separately.
When the host has not printed its ready line, or has not answered a request, 4 000 ms after it
was asked, the client runs macOS's `sample` on the host process once. It writes the stacks and
the outstanding list to `trunk-app-host-stall-<pid>.txt` in the system temp directory and
names that file on stderr. A healthy round trip takes milliseconds, so that line appears only
when something stalled. Each report is a few hundred kilobytes and nothing else
removes it, so writing one first removes the reports older than a day.

`app.events.externalChange()` waits for the application's in-flight `listen` calls before it
emits, because registering a listener costs a host round trip, and one can still be on its way when
`repo.open()` returns. The real watcher
emits over and over and never notices a lost first event, so nothing in the product cares; a
test emits once, so the listener that missed it never hears about the change and the wait that
follows times out five seconds later saying only that the state never arrived.

## Budget

`just check` should stay near a minute and takes about two (2026-12-23). On an 18-core Apple M5 Pro
(6 performance cores), 131 files with 464 tests of this suite take 23 to 28 s of wall time and
325 s of CPU time (2026-12-23, load average 13 to 25). The suite keeps every core the machine
gives it busy, so its wall time follows its total work.

Where that work goes:

1. **Every file starts the application's module graph again**, about a third of the total: a
   worker with its own jsdom, the transform and the import. `pool: "threads"` shares the
   compile between files, which `forks` repeats.
2. **Every test boots an application**, 30 to 60 ms to spawn the host, seed and mount.
3. **The test's own gestures**, 290 ms in the median test alone and 390 ms in the full suite.
   Half of it waits for the host's replies.

So a new scenario costs its own body, and a new file costs the import as well. The longest file
decides the wall time only when it outlasts the rest of the suite. Splitting a file of 37 tests
that ran for 22 s, beside six others, moved the median by less than the spread between runs.
Split a file when it holds more than one workflow.

Two settings that look like savings and are not:

- `isolate: false` let files share a module graph and made the suite slower, 12.5 s against
  9.4 s when it was small enough for each file to have a core of its own.
- Removing the `@container` rules, which jsdom computes `container-name` up the tree for and
  never matches, saves a twentieth of the CPU time.

Measured slow patterns and the rules they earned are in
[performance-patterns.md](performance-patterns.md).

## Measuring the rendered DOM

The harness runs in jsdom, which computes no layout: every rect is zero, so it cannot answer
how tall anything renders. A browser can.

```bash
just measure
```

That builds the host, puts it behind HTTP (`scripts/measure/bridge.ts`), and serves
`scripts/measure/index.html`, which mounts the same `App` with the same `TauriInternals` seam
and the same Fakes, pointed at that host. Open it in a browser and every element answers
`getBoundingClientRect()` for real, against a real seeded repository.

Use it before proposing a fix for anything measured in pixels, and again to check the fix. A
census of every distinct chrome height is a few lines in the console, and it finds the
elements nobody thought to look at.

The bridge reaches the real command set, destructive commands included, so it is not open to
whatever else the browser has open. Each run writes a random token to
`scripts/measure/.bridge-token.txt` (gitignored) and rejects every request that does not carry
it in `x-bridge-token`; the page reads the token as a `?raw` import and reaches the bridge
through Vite's `/bridge` proxy, so it is same-origin and there are no CORS headers. The
request handling lives in `scripts/measure/router.ts`, apart from the socket, so
`router.test.ts` can drive it directly — that is where to add a route, and where the
rejection cases are pinned.

## Using the application at random

The tests above each follow one path someone thought of.
[Bombadil](https://github.com/antithesishq/bombadil) takes the paths nobody did: it clicks,
types, scrolls and hovers wherever the page lets it, and checks after every step that nothing
was thrown, rejected or logged as an error.

```bash
just bombadil       # one minute
just bombadil 5m    # as long as you say
```

The recipe serves the measurement page above on a fresh host and hands it to Bombadil in
headless Chromium, at the size the application's window opens with. Install that browser once
with `mise exec -- bunx playwright install --only-shell chromium`. A run stops at the first
violation it finds, exits with status 2 and names the property and the step. Every run's states
are kept, with a screenshot each, in `tests/bombadil/last-run.trace` until the next run replaces
them:

```bash
mise exec -- bunx bombadil browser inspect tests/bombadil/last-run.trace
```

It is not part of `just check`, because every run takes different steps, so one that fails
tells you about a defect and one that passes tells you little. The run prints each step as it
takes it, and Vite prints what the page logs between them, so send the output to a file when
an agent runs it.

`tests/bombadil/specification.ts` holds what Bombadil is told. Beside its own four properties
about errors, the run has to show the repository within thirty seconds and never leave it.
Leaving is a dead end here: the folder dialog is a stand-in that answers nothing, so a closed
repository cannot be opened again, and the run never clicks New tab or Close tab.

What a run cannot reach is the same as for the measurement page, and it is most of what is
destructive. A native menu is a stand-in that draws nothing, so no context menu opens, and a
native question is dismissed, so nothing behind a confirmation runs. Chromium is not the
webview the application ships in, so a run says nothing about WebKit either.

A run cannot be replayed yet. Bombadil's `--reproduce` gave up at the first step of the one
replay tried, where the page offered other actions than it had in the recorded run. Two things
differ from one host to the next: how far the page has mounted when Bombadil first looks, and
the random name the repository is seeded under, which the page shows.

The page and its bridge use fixed ports, so a run started beside `just measure` or another run
refuses to start.
