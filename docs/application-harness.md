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
tests/app/*.test.ts          the tests
  └─ harness/index.ts        setup() / teardown()
       ├─ harness/host-client.ts   one host process per test, newline-delimited JSON
       ├─ harness/internals.ts     window.__TAURI_INTERNALS__, the invoke router
       ├─ harness/dom.ts           the jsdom polyfills
       ├─ fakes/                   menu, dialog, clipboard, opener, window, webview, path,
       │                           scheduler, host channel
       └─ drivers/                 repo, branches, staging, remote, review, diff pane, search,
                                   toolbar, rebase editor, merge editor, message editor, dom,
                                   events, agent
```

`setup()` spawns a host, seeds a repository, installs the transport seam, runs the polyfills,
and mounts the same root `src/main.ts` mounts with the same two side effects. `teardown()`
unmounts, ends any `trunk` run `HostClient.cli` started that has not exited, reaps the
process and removes its tempdir. The host exits by itself when asked, in milliseconds. One
that has not exited after 5 s is killed, because a host stuck in a command never reaches the
request to shut down and would otherwise outlive the run. A host whose input ends before
it is asked to shut down, or with another request still unanswered when it has been, ends
at once with status 1, so one stuck in a command does not outlive a runner that died. With
the request to shut down alone unanswered it shuts down in order all the same.

**The host** (`src-tauri/examples/app_host/main.rs`) builds the real application on
`tauri::test::MockRuntime` from `trunk_lib::configure`, with the real capability set from
`trunk_lib::context()`. `src-tauri/src/headless.rs` owns that build, the one `main` webview and
the delivery of a command to it. The host answers nine verbs on stdin: `seedRepo`, `invoke`,
`emit`, `worktreeChange`, `watcherCount`, `asset`, `connectGracePasses`, `connectDeadlinePasses` and `shutdown`. One host process is one application is one test, and each gets
a fresh tempdir `HOME`, so every managed state and the resolved `app_data_dir` isolate without
a reset step — and writing to the installed app's data directory is structurally impossible.

The host injects a `ReleaseSource` returning a stable `v0.0.0` GitHub response,
so release checks report no newer version without contacting GitHub. The real
`updates_check` command still performs admission, parsing, state transitions and
event delivery, with cancellation and a deadline around the injected source.
The GUI composition uses the real GitHub source.

`seedRepo` builds through `TestContext::builder` with `packed()`: the objects stay in memory
while the steps run and land in the seeded repository as one pack. The bare remote a `remote`
step creates is a repository of its own and outside that pack. Only what a commit reaches is
packed, so a packed build refuses a conflict step, whose merged index names blobs no commit
holds; a new `SpecStep` that leaves other objects outside every commit, such as an annotated
tag, needs the same care. Built loose, the 441- and 450-commit histories of
`rebuilt-graph-depth.test.ts` and `graph-paging.test.ts` took 9 to 12 s inside the full suite
against 3.3 s alone, because their thousands of small file writes slow down while other
processes write to the disk. On a busy machine that pushed rebuilt-graph-depth's `beforeAll`
past the 20 s hook limit and graph-paging's one test, which seeds inside itself, past its 60 s
limit. Packed, the same seeds measured 2.5 to 4.1 s in five full runs (TRUNK-409, 2026-10-30).
The builder writes the index once, after the last step, in both modes.

**The seam is the global, never a module.** `@tauri-apps/api` reaches the runtime only through
`window.__TAURI_INTERNALS__`. Installing that before the root mounts means no `vi.mock`, no
hoisting, and nothing in `tests/app/harness/`, `tests/app/drivers/` or `tests/app/fakes/`
imports vitest — which is what makes the harness usable from another runner. A test asserts
that by inspection.

**Trunk's commands, the two event-registration commands and the frontend's own emits go to
the host.** The ACL check, the event id allocation and the Rust registration are all real. Only
the delivery hop is the harness's: Tauri delivers an event by evaluating a script this side
cannot observe, so the host mirrors each emit onto stdout and the harness dispatches from its
own id map. That map is filled on the registration's reply line itself, through the channel's
`onReply` hook, not in a `.then` on the reply promise: the stdout reader fires every line of
one chunk before a microtask runs, so a listener filled by promise callback lost any event
that shared a chunk with its own registration reply, with the host having answered everything
(TRUNK-159, the stash flake). A frontend `emit` travels as the `plugin:event|emit` command rather than through
the host's own `emit` verb, so the plugin and the ACL are the real ones; the verb, which
`driver.events` uses to mirror the watcher, calls `app.emit` directly and skips both.

**Every other `plugin:` command goes to its Fake**, and one with no Fake and no host route
throws naming itself. That branch is load-bearing: nine commands answered `undefined` over the
old mocked transport with nothing noticing.

The menu Fake is the one worth knowing about. `@tauri-apps/api/menu` keeps no JavaScript
state — `isEnabled()` is an `invoke` — and it replaces every item's action with a `Channel`,
so a Fake that stored the action and called it would fire nothing. The Fake serializes the
argument object it is handed, decodes the `__CHANNEL__:` reference, and dispatches through
`runCallback`. That is what makes `driver.contextMenu.choose("Interactive Rebase...")` a
gesture, and what lets a test read an item's `enabled` flag by its label.

## What it covers today

The five interactive-rebase workflows that forced TRUNK-32's manual QA round
(doc-17 on the maintainer's board), in `tests/app/interactive-rebase.test.ts`: a reordered base commit,
a no-edit rebase that must not rewrite a hash, a rebase from the repository's root, a rebase
that stops with the toast it owes the user, and the fork-point entry point. Case 6 of that
document, the greyed-out menu item, stays deliberately outside: it is a predicate over
already-loaded data that crosses no boundary.

The stopped-rebase recovery workflow, in `tests/app/stopped-rebase.test.ts`: a drop that leaves the next commit
unappliable, the Abort that returns HEAD to `main` with the graph it started from, and the
same rebase retried and resolved — the conflicted file rewritten on disk, Mark All Resolved,
Continue Rebase — landing the graph with the dropped commit gone. Skip is offered on the
banner and deliberately not pressed; it is the same join as Continue with nothing staged.

The commit-actions workflow, in `tests/app/commit-actions.test.ts`: a revert whose message
rides the host-owned MessageEditor, the undo that removes it, and the redo that restores it
with the message it had. The Redo stack holds the undone commit itself, so the message never
has to survive in the commit form.

The diff surfaces, in `tests/app/diff-surfaces.test.ts`: an unstaged edit read from the
panel, then a second file staged and its staged side read back. The two files carry different
edits, so the runtime choice between `diff_staged` and `diff_unstaged` cannot drift and still
show the right lines.

Branch mutation, in `tests/app/branch-mutation.test.ts`: a branch created through the
sidebar's + input lands as a graph pill with HEAD on it, and deleting it through the
confirmation dialog removes the row and the pill.

Stash, in `tests/app/stash.test.ts`: the toolbar stash clears the WIP row into a graph
stash and restores the committed file on disk; the pop reverses all three observations.

The rendered markdown diff, in `tests/app/markdown-diff.test.ts`: a deleted and an added
paragraph read from the plain diff, then the rendered toggle, and the same paragraphs read
back from the red and green blocks. A paragraph merely reworded would collapse to word-level
marks inside one block, so the fixture keeps the two changes structurally apart.

The rendered markdown diff side by side, in `tests/app/markdown-diff-split.test.ts`:
a paragraph with one word rewritten, read back as a del mark in the before column and
an ins mark in the after one, with no block left carrying the full wash. Its own file
because the inline scenarios already fill one.

The merge editor, in `tests/app/merge-editor.test.ts`: a rebase conflict opened from the
conflicted row, the incoming side taken whole, and the save that leaves that side's content
on disk with the file in the resolved section.

History search, in `tests/app/history-search.test.ts`: the search bar opened through the
accelerator's `search-toggle` event (the host makes the same emit the native menu item
does), a query typed, and the match count and auto-selected first match read back.

The remote workflow, in `tests/app/remote.test.ts`: a push refused by a remote that has moved,
the recovery prompt it raises, and the pull (rebase) and second push that leave the branch
level with its upstream. Force Push is offered there and deliberately not pressed — the lease
refuses it in that fixture, which is a second scenario the budget has no room for.

The hunk-and-line staging workflow, in `tests/app/staging.test.ts`: staging one hunk of a
two-hunk file and reading the partial state back from the panel, then discarding two of three
inserted lines and reading the working-tree file back from disk. It runs in the default inline
hunk mode; the split and full-file views render the same four buttons and reaching either
costs a mode switch no criterion needs.

The review workflow, in `tests/app/review.test.ts`: a comment left on a hunk of a commit's
diff, the thread the review panel shows for it, the publish that keeps the thread and drops its
Delete action, the Mark done that only a human can give it, and the copied review doc carrying
the thread's heading and its state. Scope card queries to the Review panel when checking
that it opens: the inline diff can show a card for the same thread.

The current-file comment workflow, in `tests/app/current-file-comment.test.ts`: reaching a
file no pending change touches through the finder, selecting a line in it, commenting, and
reading the thread back off the panel; then rewriting that file on disk, firing the watcher's
event, and watching the separate "code gone" and "stale" markers arrive. A current-file view
forces full-file content mode, so the line-selection gestures `driver.review.selectLine` and
`driver.review.commentOnSelection` reach the affordance without a mode switch. Opening a file
through the finder swaps the centre pane away from the review panel, so a test that wants to
read a thread card afterwards reopens the panel first.

The snapshot stale-marker workflow, in `tests/app/stale-marker.test.ts`: commenting on an
uncommitted hunk creates a fresh snapshot thread with no marker; replacing the anchored content
on disk makes the visible card show "stale", and restoring that content clears the marker. The
test drives both repository changes through `driver.events.externalChange`, so it covers the
frontend recomputation request, the backend stale transition, the `reviews-changed` refresh,
and the card that renders the result.

The current-file refresh workflow, in `tests/app/current-file-refresh.test.ts`: an outside
edit that moves and rewords a block while the file is open in the pane, the new content and
the same selected path read back without reopening it, the block selected by what the pane
shows and the excerpt the submitted comment pinned, and an open composer left holding the
text and range it captured. Its two siblings cover the read's edges: reads held under a burst
of events in `current-file-refresh-lifetime.test.ts`, and a file deleted under the open pane
in `current-file-refresh-error.test.ts`. `app.openTrackedFile(query)` is the finder gesture
all three open with. The split keeps their nine app boots on parallel workers instead of
making one serial file the suite's critical path.

Repository refresh backpressure, in `tests/app/repo-change-backpressure.test.ts`: an outside
change refreshes without the clock advancing, and events that arrive inside the 200 ms after a
refresh produce one more refresh at its end. Command barriers hold graph, status and dirty-count reads while more events arrive,
proving each owner admits one active read and one catch-up. The staging case also records the
new status read owed after a mutation rather than accepting the older in-flight read as its
completion.

A repository on another machine, in `tests/app/remote-repository.test.ts`,
`tests/app/remote-diffs.test.ts`, `tests/app/remote-changes.test.ts` and
`tests/app/remote-server-replaced.test.ts`:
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
`app.endServersOnOtherMachines()` ends each session running from outside the application, the
way a crash does, and returns once those have gone. What the tab asks for next is served by a
session the application has to begin, and a tab still asking when its session ends may have
that session before the call returns. The machine named `unreachable` is the one the stand-in
drops every connection to during its TLS handshake. Without the option the host is given no
Tailscale client and reaches no machine. The host watches no repository, but a server it starts does,
so a file `app.repo.writeWorkingTreeFile` writes in a repository open on delta reaches the
tab with no call to `app.events.externalChange`, and so does the report each server makes of
the whole repository once its watch has begun. A test there waits for what the tab shows.

Opening a repository on another machine from the recent picker, in
`tests/app/remote-recent-picker.test.ts`: `app.listRecentOnOtherMachines(paths)` writes the
preferences the Trunk there keeps, so delta lists those paths as recent, and
`app.addWorktreeOnOtherMachines(below)` adds a linked worktree of the seeded repository at that
path under delta's home, as an agent there makes one, where the Trunk there never opened it. `app.openRecentPicker()` presses Cmd+R,
`app.enterMachineInPicker("delta")` goes into delta once the picker says it shares, and
`app.chooseInPicker(words)` clicks the option whose words start with `words`, as a repository
among delta's folders reads "<folder> Repository". `app.showHiddenFoldersInPicker()` presses
Cmd+Shift+. in the field while the picker browses a machine's folders.

A machine that stops answering, one scenario to a file: what the tab says of it, in
`tests/app/remote-not-connected.test.ts`, a commit selected meanwhile, in
`tests/app/remote-not-connected-call.test.ts`, the machine answering again, in
`tests/app/remote-reconnect.test.ts`, Retry, in `tests/app/remote-retry.test.ts`, and a
server that ends while its machine still answers, which the tab says nothing of, in
`tests/app/remote-server-replaced-quietly.test.ts`.
`app.deltaStopsAnswering()` takes delta off the network: it signs the machine
`not-answering`, which makes the stand-in for Serve drop each connection to it during the
TLS handshake, as for `unreachable`, and then ends its sessions. `app.deltaAnswersAgain()`
takes the sign away. `app.loseDelta()` does the first and returns what the tab then says,
which `app.notConnected()` reads: the sentence, the reason and the buttons offered, or null
while the tab says nothing of the machine.
`app.toasts()` leaves that band out. The window's tries at reconnecting are timers of
the injected scheduler, armed as background timers, so `app.settled()` does not wait for
one and a scenario makes one fall due with `app.advanceBy`. Thirty seconds, the longest
wait between two tries, is enough for one whatever the schedule has reached, since the
waits in `waitFor` also move that clock. `app.retryConnection()` presses Retry, and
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
`app.goesSilent(machine)` signs the machine `hanging` and ends its sessions. The stand-in
for Serve then finishes the TLS handshake of each connection to that machine and never
answers its request: it counts the connection as never answered and reads it to the end,
which comes when the host closes it or exits, so `teardown()` waits for those connections
as it does for the sessions. `app.deltaAnswersAgain()` takes that sign away too.

A link that goes quiet without closing, as one to a machine whose lid was closed does,
is in `tests/app/remote-goes-quiet.test.ts`. `app.deltaGoesQuiet()` signs delta
`quiet`: the stand-in for Serve stops carrying anything either way on each link it
holds to delta and ends the session behind it, while the link stays open, and treats
every new connection as it treats one to a `hanging` machine.
`app.linkSilenceRunsOut()` cuts every link the host holds, as three beats with nothing
arriving do by the clock, and fails when the host held none.

What the application leaves running on another machine, one scenario to a file: after it
quits with a repository open there, in `tests/app/remote-quit-connected.test.ts`, after it
quits during a try at a machine that never connects, in
`tests/app/remote-quit-connecting.test.ts`, and after the link is cut, in
`tests/app/remote-link-cut.test.ts`. What a host ended by a signal leaves is
`tests/app/host-ended-by-signal.test.ts`, with no window: `host.endedBy(signal)` sends the
host the signal and returns once its process has gone.
`app.quit()` sends the host the `shutdown` verb, on which the application does what it does
as it exits, and returns once the host's process has gone. `app.leftRunningOnOtherMachines()`
gives each session and each unanswered connection the time of a wait to end and returns the
ones still running, so a scenario expects none. `app.deltaNeverConnects()` signs the machine
`connecting` and ends its sessions. The stand-in for Serve then never finishes the TLS
handshake of a connection to that machine, as when what it is sent is dropped on the way,
and holds it open until the host closes it, or `teardown()` closes the stand-in.

The host gives the application a grace and a time for a try that no clock moves
(`src-tauri/tests/common/deadlines.rs`). `app.connectingTakesTooLong()` waits for a
connection the stand-in left unanswered, sends the host `connectDeadlinePasses`, which
gives up every try being made, and returns once the window is settled. A try given up runs
out of grace first, as it does by the clock, so the tab of a machine that went silent says
it is not connected before it says why. The window has then heard how a try it asked for
went. A try the app made by itself when a connection ended is told to the window later, so
a scenario waits for the tab to say why, with `app.saysWhyNotConnected()`, as
`app.loseDeltaToSilence()` does. The verb answers with how many tries began since it was
last sent, and the driver fails when that is none, which says the time ran out with no try
to give up. `app.connectingOutlastsItsGrace()` does the same with `connectGracePasses`,
which has every try being made run out of grace and gives none up, so the try is still
under way when it returns. The host serves one request at a time and the command that
waits for a try is unanswered until the grace or the time passes, so the thread that reads
the host's input answers these two verbs itself. For the same reason a scenario cannot
send a command for a machine while a try at it waits and its grace has not run out: what
such a command sees is tested in `src-tauri/tests/test_machines/`.
`app.loseDeltaToSilence()` takes delta away this way and returns what the tab says,
`app.connectionWaits()` returns once a try waits, `app.connectionsLeftWaiting()` lists the
unanswered connections still running, and `app.connectionsNeverAnswered()` lists them all.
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

The injected scheduler stays frozen for exact deadline assertions. An eventual-state `waitFor`
advances virtual time by its 5 ms polling interval, so ordinary gestures can observe scheduled
application work while longer interaction timers keep their ordering. Use `app.advanceBy(ms)`
when the deadline itself is the assertion; the condition is checked before `waitFor` advances
anything.

doc-26 on the maintainer's board ranks what still has no end-to-end test and is the queue new
scenarios come off. Its §2 table carries the driven-command count and how to re-derive it.

## What it does not cover

The filesystem watcher is off — `WatcherState::disabled()`, so `open_repo` runs unchanged while
no watch is created — and `driver.events.externalChange(path)` fires the identical
`app.emit("repo-changed", payload)` call `watcher/repo_changed.rs` makes, defaulting to the unscoped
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
`src-tauri/tests/test_cli/app_binary.rs` pins against a mock context instead.

A headless DOM cannot observe layout and paint, WKWebView-specific rendering, native OS chrome,
or real pointer gestures. Those still need a human or a render golden.

Scroll and virtualization it *can* observe, since `harness/dom.ts` began measuring by role.
jsdom lays nothing out, so the harness supplies the layout — but a stub that answers one height
for every element conflates the scroll viewport with the rows inside it, and a virtual list then
measures a row as tall as the whole viewport. One row fills the viewport, the visible range never
leaves 0, and nothing can be scrolled however short a viewport the test asks for. Both harnesses
share `src/__tests__/helpers/virtual-list-layout.ts` instead: the viewport measures the height the
test asked for, the mounted rows measure the real row height each, and the list's own arithmetic
decides the rest.
That module also installs a `ResizeObserver` that reports the first observation of each element,
without which the list is never told its rows have a size and never measures them at all. It reports
that one and nothing after it: nothing watches for a later resize, so a test that changes an
element's size and waits for a callback waits forever.

`harness/dom.ts` also installs `FakeIntersectionObserver`
(`src/__tests__/helpers/fake-intersection-observer.ts`) as the `IntersectionObserver` jsdom
lacks. It reports every element outside its root until the test places it:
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

The spec's steps map onto `TestContextBuilder` in `src-tauri/tests/common/builder.rs`; add a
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
timer (`GLOSSARY.md`) lands in the same scheduler. Release polling is marked as
background work: future polls do not keep an interaction unsettled. The driver
advances through foreground deadlines, firing any background deadline reached
along the way. No wall-clock window outlasts it, so a test advances it deliberately:

- `app.elapse()` fires the foreground deadlines armed so far. Use it after a gesture that
  produces one `repo-changed` emit. A reader that finished 200 ms or more of virtual time ago
  starts at once and arms nothing, so there may be nothing to fire, and the assertion after it
  waits on the state it expects.
- `app.advanceBy(ms)` advances virtual time and fires only deadlines reached in that span.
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
wrote to stderr, and what the window says in its toasts, bands and notices, since a command
the host answered with a failure leaves nothing outstanding. The two readings differ: a command with a large age means the host never
answered, and no outstanding command means it answered and the frontend did not act on the
reply. Those want different fixes, and until this existed a red run could not tell them apart
(TRUNK-62). The accounting starts when `invoke` is entered rather than when the request is
sent, so a command the stall knob is deliberately starving still reads as outstanding.

A hook that expires, such as a `beforeAll` whose spawn or seed never returns, fails in vitest
and never reaches a wait, so it prints none of that. The host client covers it separately.
When the host has not printed its ready line, or has not answered a request, 4 000 ms after it
was asked, the client runs macOS's `sample` on the host process once. It writes the stacks and
the outstanding list to `trunk-app-host-stall-<pid>.txt` in the system temp directory and
names that file on stderr. A healthy round trip takes milliseconds, so that line appears only
when something stalled (TRUNK-413). Each report is a few hundred kilobytes and nothing else
removes it, so writing one first removes the reports older than a day.

`app.events.externalChange()` waits for the application's in-flight `listen` calls before it
emits, because registering a listener costs a host round trip. In the pre-TRUNK-130 harness,
two of the four measured `repo-changed` registrations in RepoView and StagingPanel had still
not landed when `repo.open()` returned, by a margin of one to four milliseconds. The real watcher
emits over and over and never notices a lost first event, so nothing in the product cares; a
test emits once, so the listener that missed it never hears about the change and the wait that
follows times out five seconds later saying only that the state never arrived (TRUNK-45).

## Budget

Before TRUNK-130, `just app-test` ran in **5.9 s** of wall time against a 10 s ceiling; the end of this
section carries that measurement, and the paragraphs between it and here hold the
cost model and its corrections. The pool measurement first. 7.5 s with the host binary
already built was the median of twelve runs, each alternated against a run on the `forks` pool so
machine drift hit both arms. The same twelve runs on `forks` measured 9.4 s, and one of them
came in at 10.25 s — the ceiling was already being breached occasionally before the pool
changed. That is the recipe's own wall clock, not the `Duration` vitest prints, which comes out
about half a second smaller.

**Scenario count is not the budget term, and the cost is not per scenario.** Two things set the
wall clock:

1. **The Svelte compile, once per worker.** A single app-mounting test file costs 5.2 s on its
   own: 3.75 s of transform and 4.11 s of import for the application tree, against 240 ms of
   actual test. `tests/app/host-client.test.ts`, which never imports the app, costs 554 ms all
   in. This floor is most of the budget and no vitest setting removes it; `pool: "threads"`
   shares it between files where `forks` recompiles per worker, which is the 1.8 s that change
   bought.
2. **App boots**, at roughly 0.15 s each beyond the first few, running as wide as the machine
   has cores. One `it` that calls `setup()` is one boot.

File count is nearly free on a machine with cores to spare. Measured on `forks`, one
app-mounting file cost 5.16 s, two 5.96 s, four 6.26 s and six 8.71 s — the jump at the end is
the two files carrying nine and six boots, not the two extra files. Adding the review workflow,
a whole new file with a 335 ms scenario, moved the median by 0.05 s, which is smaller than the
spread of either arm it was measured against.

So the question to ask of a new scenario is how many application boots it adds, not how many
milliseconds its assertions take. Splitting a file to spread its scenarios does not help: boots
already run in parallel.

Two limits on every number here. They come from an 18-core machine, where six workers have
cores to spare; on a smaller machine the boots stop being free and file count starts costing
real time. And CI wall time is a different number (the job runs about six minutes) on a
2-core runner, and is not what this budget measures.

The boot count is not the whole marginal cost when a scenario is long. The stopped-rebase
recovery scenario (TRUNK-41.4) runs two full rebases and an abort, about 4.5 s
of in-test time, and it moved the suite's wall clock to roughly 9 s: measured 2026-08-31 as an
8.9 / 9.0 / 9.2 s cluster across six runs on a machine at load average 8, with 16–21 s
outliers that are the contention, not the suite. A quiet-machine median was not obtainable
that day.

With all eleven TRUNK-41 workflows in, the quiet-machine measurement (2026-08-31, eight
serial runs) came to 10.2 s median — over the ceiling. The owner chose to bring the number
down rather than raise it (TRUNK-63), and the fix followed from a correction to the model:
**with cores to spare, the wall clock is the import floor plus the slowest file's serial
test time**, not the boot count. `interactive-rebase.test.ts` had accumulated 5.3 s of
serial tests against every other file's ≤2.1 s; moving the stopped-rebase scenario into its
own file put the halves in parallel and brought the suite to **9.2 s median** (9.2 / 9.2 /
8.9, same day, same machine). Keep workflow files small: a file's tests run serially, so a
file that collects scenarios becomes the critical path. Two negative results from the same
investigation: `isolate: false` is *slower* (12.5 s — the shared module graph buys nothing
when each file already gets its own core, and contention costs), and the 19–29 s outliers
seen once that day did not repeat (TRUNK-44 territory).

The import floor itself then fell (TRUNK-65). `@lucide/svelte`'s barrel re-exports every
icon — about 3,700 modules — and seventeen source files imported it, so every worker loaded
the entire icon set to render a dozen icons. Rewriting those imports to deep per-icon paths
(`@lucide/svelte/icons/git-branch`) took the suite from 9.41 s ± 0.66 to **5.90 s ± 0.26**
(hyperfine, 5 runs each, same machine, same day). Import the barrel again and the floor
comes back: new icon imports use the deep path.

One more balance pass (TRUNK-66) moved the two base-resolution tests (root and fork point)
into `tests/app/rebase-base-resolution.test.ts`: 5.60 s ± 0.22. Two negatives from the same
round: dropping the Tailwind/PostCSS block from the test config changes nothing measurable
(5.55 s vs 5.57 s vitest-only — vitest does not process the CSS import by default), and the
`waitFor` poll is already 5 ms. The critical path is now `interactive-rebase.test.ts` at
about 3.2 s including its import; the next split would buy under half a second and was not
taken. About 4.4 s of headroom remains. The measured rules distilled from all of this live
in `docs/performance-patterns.md`.

The deep-history files (TRUNK-409) arrived after that measurement (2026-09-03 and
2026-09-04). On 2026-10-30, at load average 7 to 13 rather than on a quiet machine, vitest's own start-to-end
span for the full suite was 11.6 to 11.8 s on the loose seeds in three runs, over the 10 s
ceiling, and 7.4 to 7.9 s with the packed seed in five. The critical path is now
`graph-paging.test.ts`, whose one test took 4.2 to 5.0 s packed against 10.7 to 10.8 s loose.
A quiet-machine median after the change has not been taken.

## Measuring the rendered DOM

The harness runs in jsdom, which computes no layout: every rect is zero, so it cannot answer
how tall anything renders. The Tauri window cannot be driven from a tool session either. So
pixel questions used to be settled by argument, and were wrong repeatedly.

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
