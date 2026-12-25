# Live refresh, and one event loop the editor can borrow the terminal from

Date: 2026-12-04. Status: accepted.

## The problem

trunk-tui read the repository once, at start. Someone who edits in Neovim in the next
tmux pane, commits in a shell, or checks out a branch saw none of it until they restarted
the app. The feature after it, `e` to open a file in their editor, needs
the terminal handed over and taken back, and the loop's shape decides whether that can
work at all.

## What was measured, and where it was read

- A full reload (refs, the history snapshot and its layout, then a draw) of Trunk's own
  history, 4,451 commits, takes 0.06 to 0.07 s warm across five runs of the release
  `frame` example, process start included. The first, cold run took 0.36 s.
- On 2026-12-25, on an M5 Pro, a refresh of 5,877 commits took 72 ms. Git's scan of the
  working tree was 32 ms of it, and the layout, the rows and the rails 3 ms. At 300,000
  commits a refresh took 0.42 to 0.47 s, 0.3 s of it for those three.
- crossterm 0.29 reads the terminal through mio, edge-triggered, 1,024 bytes at a time,
  and returns at the first event it parses (`event/source/unix/mio.rs`). Bytes left
  past that read, or input whose notice arrived in the same wake as a resize, wait for
  the next notice, that is the next key. Its `EventStream` reads on a thread of its own
  and calls a `std::task::Waker` when an event is ready (`event/stream.rs`).
- ratatui 0.30 asks the terminal for the cursor position, through crossterm's reader,
  only in `Terminal::clear` and for inline viewports; a fullscreen resize clears without
  asking (ratatui-core 0.1.2 `terminal/buffers.rs`, `terminal/resize.rs`).
- Trunk's GUI watcher (`src-tauri/src/watcher.rs` at 259699f) settles which file system
  events mean the repository changed, and how to batch them. Its rules, and the failures
  each one fixed, are summarized below where this design takes them.

## Decisions

### 1. A refresh reloads everything and keeps the reader's place

Any relevant change reloads the refs, the history and its layout, and re-reads the
uncommitted changes and their open diff when the WIP row is selected. A commit's detail and
diff stay as they were read, since a commit never changes, unless the history now gives it
other parents, as `git fetch --deepen` does. Reading a commit of 537 files again would add
126 ms to each refresh. The app keeps what the reader was doing:
the focused pane, which panes show, the selected row by what it is (the WIP row, or a
commit by id), the selected file and the open diff by path, the scroll positions, and the
sidebar's selected ref by its full name, or a stash by its commit.

A scrolled graph or sidebar keeps its selection on the same line of the screen, so the
rows around it stay where the reader was looking when commits or refs arrive above it. A
view at its top stays at its top: new commits land there, and a reader at the top is
watching them arrive.

Selection follows identity rather than position because the WIP row comes and goes as the
working tree turns dirty or clean, which moves every commit one row. When the selected
commit is gone (amended, rebased, dropped), the selection keeps its place among the
commits, not among the rows: an amend that also cleans the working tree removes the WIP
row and replaces the commit, and the replacement is what takes that place. When the WIP
row was selected and is gone, the selection moves to the first commit. When the
selection moves to another row this way, or the open diff's file is no longer among the
row's files, the diff closes to the file list. A
label is not an identity in the sidebar: remote branches show their bare names, so
`origin/main` and `upstream/main` share one, and a stash's label carries its position in
the stash list, which every new stash shifts.

Each reload opens the repository again, because libgit2 reads the graft files
(`info/grafts`, `shallow`) once, as a handle opens, and a `git fetch --deepen` would
otherwise leave the detail pane reading parents from before it. The history is captured
through trunk-git's `capture_remembering`, which keeps the commits one capture walked
and reads only the new ones the next time; Trunk measured the rebuild after a commit, at
30,000 commits, falling from about 95 ms to 7.4 ms with it (Trunk's
`docs/interaction-performance.md`, E11). The layout still runs whole, about 160 ms at
300,000 commits there (E13).

Rejected: Trunk's split between a cheap refs-only reconcile and a full refresh. It exists
because the GUI's graph capture is costly; with the capture remembered, the split would
add a second path to keep correct for the cost of the layout alone.

### 2. Which changes count, and how they are batched: as Trunk decides

Trunk's watcher decides them, in the `trunk-watch` crate both apps follow a repository with
(`src-tauri/watch/src/watch.rs`), for these reasons:

- An `Access` event other than a write-close is dropped (Linux inotify reports opens and
  reads while git reads metadata).
- Inside the git directories, bookkeeping is dropped: `FETCH_HEAD`, `ORIG_HEAD`,
  `objects/`, `logs/`, `worktrees/`, any `.lock` file, and, from a linked worktree, the
  primary worktree's private files. `refs/stash` and its log count.
- A worktree path that git ignores is dropped, unless the index tracks it, tracks
  something under it, or it lies inside a submodule. The index is kept across batches and
  re-read only when its file changed, because parsing it is what an answer costs.
- A backend error or a rescan request means "something changed, unknown what".
- A batch that changes the worktree's index and nothing else that counts is reported as
  the index alone. The app stages by writing the index and reads it again itself, so the
  loop reads on such a report only when the index file is not the one it last read, by
  inode, length and modified time. Git replaces the index whole on every write, so
  another git's write leaves another file in its place. Before this, every stage read
  the repository twice, at about 67 ms a read on a 4,463-commit repository (release
  build).
- The first change after a quiet spell waits 25 ms for the writes that come with it, so an
  editor's write-and-rename is one refresh. A change after a refresh waits until 300 ms
  have passed since it, which bounds the refreshes a checkout or a build causes. A change
  never moves a deadline already set.
- A batch that falls due while git holds `index.lock` waits for the lock to go, up to 1 s,
  so a checkout or rebase shows its result rather than a state halfway through it. The
  limit covers a lock a crashed git left behind.
- Once the watch is registered, one "unknown" change follows, so nothing that changed
  between the first read and the registration is missed.
- The worktree is watched together with its git directories where they lie outside it,
  as a linked worktree's and a submodule's do, in one registration. A path the watch
  reports is matched against the worktree's path both as given and resolved, because
  macOS reports `/var` as `/private/var`.
- A symlink to a directory is watched as the link git tracks, and not followed into
  what it points to, which could be any directory up to the reader's home. FSEvents never
  follows one; inotify and kqueue do unless told not to (notify 8.2, `Config`).
- Registering a watch has taken FSEvents 20 to 36 s while fseventsd was busy, and
  stopping one waits on it too, so the watch is registered on a thread of its own that
  nothing waits for. It stops on that thread at its first report after the app stopped
  listening, and otherwise ends with the process.
- A watch that cannot start says so in the footer, rather than leave a view that has
  quietly stopped following the repository. `R` reloads on demand, for that case and for
  a change the rules above drop that the reader wants to see.

Left out, because they serve the GUI's own writes and its frontend: pull's pending-batch
cover and the frontend's coalescer. The app never takes Trunk's write gate, which holds
the watch's reports while the GUI writes, so the gate the watch asks through trunk-watch's
`Writers` never names the app as a writer. The index comparison above stands in for it: a
gate holds back whatever another git writes during the app's write too, and the
comparison tells the two apart by the file on disk.

The batching is a state machine that takes the time as an argument, so its tests drive a
clock rather than wait on one. A clippy `disallowed-methods` rule refuses the reads of the
real clocks (`Instant::now` and `elapsed`, `SystemTime::now` and `elapsed`) and
`thread::sleep` everywhere but `src/clock.rs`, which wraps them, and the loop in `trunk-watch`
that drives the state machine.

### 3. The loop waits on one channel, and crossterm's event stream reads the terminal

The loop blocks on a channel. crossterm's `EventStream` sends to it, through the waker
the loop gives the stream, when terminal input is ready, and the watcher's thread sends
when the repository changed. The wait ends at the next minute at the latest, when the
rows' relative dates change. On each wake the loop takes one event from the stream,
applies it and reads the detail and the diff the app then wants shown, so a key typed
ahead acts on where the keys before it moved; then it takes the next, until the stream
has none ready; then it reloads if the repository changed, and draws once.

The stream's thread reads the terminal only between a poll that found nothing ready and
the wake that follows it. The loop hands the terminal to the editor while it applies an
event, which a poll found ready, so no read is pending then and every key typed in the
editor reaches the editor. Taking every ready event before applying any would break this:
the take that finds none ready sets the thread reading. Keys crossterm read in the same read as `e`, which a paste or
a program sending keys produces and typing does not, are applied after the editor exits.

That thread holds crossterm's reader lock while it waits, so while it waits nothing else
may read the terminal through crossterm: `Terminal::clear`'s cursor query would wait two
seconds for the lock and fail. A clippy rule refuses `Terminal::clear`; a full redraw
resizes the terminal instead, which clears without the query.

Rejected:

- `poll(2)` on the terminal and on a wake pipe, draining crossterm without waiting after
  each wake. `poll(2)` is level-triggered and crossterm's reader edge-triggered, so when
  crossterm leaves bytes unread, `poll(2)` reports the terminal readable while crossterm
  reports nothing, and the loop spins until the next key. A resize during typing or a
  paste over 1,024 bytes reaches that state.
- crossterm's `use-dev-tty` reader, which is level-triggered: a poll with no wait never
  reads there (`event/source/unix/tty.rs`), and macOS `poll(2)` does not support
  `/dev/tty`.
- A thread blocked in crossterm's `read`, sending keys to the loop: nothing can stop it,
  so it would take the editor's keys.
- Polling crossterm with a timeout and checking for changes in between: it adds the
  timeout's latency to every refresh and wakes the process for nothing while idle.
- An async runtime to drive the stream: the stream needs a waker and nothing else, and
  the standard library makes one from `std::task::Wake`.

### 4. `e` opens the file in the reader's editor, as git would choose it

The editor is the one git uses: `GIT_EDITOR`, then `core.editor`, then `VISUAL`, then
`EDITOR`, then `vi` (git-var(1)). It runs as git runs it, through
`/bin/sh -c '<editor> "$@"' '<editor>' <path>`, so an editor setting with arguments
works. The shell is `/bin/sh`, git's default `SHELL_PATH`, rather than whichever `sh`
comes first on the path.
The path is absolute, the worktree's path joined with the file's: a file name is
untrusted input, and an absolute path cannot start with the `+` vi reads as a command or
the `-` every editor reads as an option, and it names the right file wherever the app
was started.

The app leaves the alternate screen and raw mode, waits for the editor, then takes the
terminal back and redraws whole. While the editor runs, SIGINT and SIGQUIT do nothing to
the app, as git ignores them while it waits for an editor, so a Ctrl-C meant for the
editor does not end the app. The app handles them rather than ignore them: a child keeps
an ignored signal ignored, and returns a handled one to its default, so the editor still
ends on Ctrl-C. Outside the editor the handler does what the default would. The terminal
settings the app found at start are put back before it takes the terminal again, so an
editor killed with echo off does not leave the app to save, and on quit restore, a broken
terminal. They are put back at once rather than after a flush, which would drop the keys
typed ahead for the app. An editor that cannot start, or ends with a failure, leaves its
status in the footer. So does a configuration that will not read, as git stops rather
than choose an editor without it. The configuration is read from a snapshot, because
libgit2 1.9.7 faults reading a live configuration whose file stopped parsing after it
loaded, where a snapshot returns the parse error. A clippy rule refuses
`Config::get_string`, the read that faults; `get_str` reads the snapshot instead, and
refuses a live configuration on every read rather than only when its file breaks.

With the diff open, the file opens at the line under the diff's cursor, passed in the form
the editor understands: `+N` for the vi family, Emacs, nano, micro and kakoune,
`file:N` for Helix, `--goto file:N` for VS Code and its forks. An editor outside the table
opens the file without a line, rather than receive an argument it might read as a file
name. The line is numbered in the version the diff shows, so for a commit's diff it is a
line of that commit's file, which the working tree may have moved since. A path that is
no file in the working tree, deleted since or never checked out, has nothing to open, and
the footer says so. Nothing opens in a bare repository, which has no working tree: the
files at its root are the git directory's own.

`e` opens a new editor in the app's terminal, not the one in the next pane: reaching a
running Neovim needs its server address, which nothing standard publishes.

The app never runs the editor itself: a key returns a request to the loop, which
carries it out through an `Editor` port, so the request and the loop's part of the
hand-over are tested without a terminal, against an editor that stands in for one. The
adapter that runs a real editor on the terminal has no automated test, as `main` has
none: a run on a pseudo-terminal, with a script standing in for the editor, checked it
when it was written.
