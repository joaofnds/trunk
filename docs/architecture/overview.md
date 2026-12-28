# Architecture

Trunk is a window drawn by Svelte in a WebView, over a Rust application that Tauri hosts. The
window never reads Git. It asks the application by calling a command, and the application tells
it of changes by emitting an event. A terminal app and the `trunk` command line share the Rust
crates underneath.

This page says what each part owns and how the parts work together. The commit graph, the diffs,
the scrollbars, the updater and the link to another machine each have a page of their own, listed
in [the index](../README.md).

## The crates

Dependencies go one way, down this table. Only `trunk` depends on Tauri.

| Crate | What it owns |
|-------|--------------|
| `src-tauri/` | `trunk`: the desktop app, the `trunk` command line and `trunk serve`, which are one program |
| `src-tauri/tui/` | `trunk-tui`: the terminal app, over `trunk-git` and `trunk-watch` |
| `src-tauri/review/` | `trunk-review`: the store of reviews, the document a review is sent as, and where a comment sits in the repository now |
| `src-tauri/watch/` | `trunk-watch`: what changed in a repository on disk, handed on in paced batches |
| `src-tauri/git/` | `trunk-git`: what Trunk reads from a repository and writes to it, through libgit2 or by running the user's git, the commit graph's layout, and the one way a git process is started |
| `src-tauri/update-release/` | `trunk-update-release`: the file that tells installed copies about a release, shared by the app that reads it and the script that writes it |
| `src-tauri/fixtures/` | `trunk-fixtures`: the repositories Trunk is tested against. Only tests depend on it: the test repositories of `trunk-git`, for its `one_pack`, and the app's check of rendered documents |

## The application

These are the folders of `src-tauri/src/`. A module that is one file beside its tests is not
listed. Modules import each other one way, and `src-tauri/tests/suite/module_layering.rs` fails
when an import closes a ring, among a crate's modules or among those of one folder, in this
crate or in another.

| Folder | What it owns |
|--------|--------------|
| `desktop/`, `application/` | Building the Tauri application: its plugins, the state every command shares and its start. `desktop` runs it in a window. `headless.rs` runs the same application without one, for the tests and for `trunk serve` |
| `commands/` | What the window can ask for, one file for each command, in a folder named for its noun. A command reads its arguments, calls the module that does the work and answers. Only `application` uses it |
| `remote/` | What talks to a remote by running the user's git: fetching, pulling, pushing, and the branches and tags there |
| `merge_editor/` | The colors and the changed words of a conflicted file's two sides. `trunk-git` reads the sides and saves a resolution |
| `file_diff/`, `word_spans/`, `syntax/`, `markdown/` | A file's change as the window draws it: hunks and lines, the words that changed in them, their colors, and a rendered document |
| `history/` | Who wrote a line and which commits changed a file or a range of lines, read by running git |
| `user_git/` | Every git the application starts, on the PATH of the user's login shell |
| `state/` | The open repositories, the graph published for each, which refs are hidden, and the review store |
| `remote_ops/`, `background_fetch/` | Which remote operation holds a repository, and the automatic fetch |
| `watcher/` | Following each open repository with `trunk-watch` and telling the window what changed |
| `repo_path/` | What the window calls a repository it opened, which names the machine where that is another one |
| `machines/`, `serve/`, `sharing/`, `tailscale/` | Repositories on another machine: the client's end, the server's end, the settings that turn the server on, and finding the machines |
| `asset/` | The images a diff or a document shows |
| `preferences/` | The settings and the tab session kept on disk |
| `updates/`, `activity/` | Installing a new version, and the work a restart waits for |
| `cli/` | `trunk review` and the other subcommands |
| `drive/` | Letting an agent drive a debug build, compiled only with the `drive` feature |
| `traffic_lights/` | Where macOS draws the window's buttons |

## The window

A feature is a folder of `src/components/` for what is drawn and one of the same name in
`src/lib/` for what is decided. Some have only one of the two. A name stands for one thing across
the pair, which `scripts/shared-names.test.ts` checks. What several features use sits at the root
of each, and `scripts/one-feature-files.test.ts` fails a file there that one feature alone reads.
`src/App.svelte` puts the window together and `src/components/repo/RepoView.svelte` one repository.

| Folder | What it owns |
|--------|--------------|
| `tabs` | The tab strip, its groups, the saved session and what each tab keeps |
| `repo` | One open repository: its panes, what is selected in it, its unsaved text and its shortcuts |
| `graph` | The commit list and the graph beside it |
| `sidebar`, `refs` | The branches, tags and stashes: the list, and acting on them, undoing and redoing included |
| `staging`, `commit` | The working tree's changes with the commit form, and one commit's details |
| `files` | A list of changed files, flat or as a tree |
| `diff` | A file's change, by hunks, whole or rendered, inline or side by side |
| `history` | A file's or a line's history, and who wrote each line |
| `merge`, `rebase` | The merge editor, and planning an interactive rebase |
| `review` | Comments on changes, and the reviews that hold them |
| `toolbar`, `remote` | Fetching, pulling and pushing, and the automatic fetch's timing |
| `machines` | Connections to other machines, and sharing this one |
| `picker` | Choosing a repository to open |
| `settings` | The settings, and reading and saving a preference |
| `updates` | Checking for and installing a new version |
| `scroll` | Scroll positions, scrollbars and what the wheel moves |
| `tooltip` | The app's own tooltip: when it opens, where it stands and what it says |
| `ui` | The primitives the rest is built from, which `docs/design-system.md` owns |

## What holds between the parts

**A command is typed once, in Rust.** `src-tauri/src/commands/registry.rs` lists every command.
Each type it takes or answers with derives `ts_rs::TS`, and `just command-types` writes
`src/lib/command-arguments.ts`, `src/lib/command-replies.ts` and, for the events,
`src/lib/event-payloads.ts`. The Rust tests fail while one of the files disagrees with Rust. The
window calls a command only through `safeInvoke` in `src/lib/invoke.ts` and hears an event only
through `src/lib/app-event.ts`, which take their types from those files, and the linter refuses
Tauri's own functions elsewhere.

**One error crosses to the window.** A command answers `Result<T, TrunkError>`. The error, in
`src-tauri/git/src/error.rs`, holds a code from one list and a message in words a user is shown.
`safeInvoke` throws every rejection as a `TrunkError`, one that another machine wrote as JSON in a
string included, which is the only form v0.85 and older read a message from.

**No Git handle is kept.** `git2::Repository` cannot be shared between threads, so `RepoState`
holds where each open repository is, and each command opens its own handle on a blocking thread.

**Git runs as the user's own git where their setup must count.** Remote commands and the automatic
fetch, commit and amend, the undo and redo of a commit, switching branches, merge, rebase,
cherry-pick, revert and reset, with their continue, skip and abort steps, run the git binary. So do
blame, file history and line history, for the reasons in
`docs/decisions/2026-12-18-blame-runs-the-git-binary.md`, and staging a file with a filter driver
or a working-tree encoding, which libgit2 cannot convert. Pull, push and blame read the user's
settings through `git config`, because libgit2 skips `GIT_CONFIG_GLOBAL`. Everything else goes
through libgit2.
AGENTS.md says when a new git process is allowed. In the application each one starts through
`UserGit` in `src-tauri/src/user_git.rs`, whose `output` and `spawn` return when git exits and
not when its output closes, because a process that a hook leaves in the background holds that
output open. What `trunk-git` runs takes that git as a `UsersGit`, so the crate never asks where
the PATH came from. `git_process::refusal` reports a failure with git's stderr, else its stdout, else its
exit status, since a hook can refuse without printing anything.

**An app opened from the Dock has a short PATH**, so `src-tauri/src/shell_env.rs` asks the user's
login shell for its own, with `/usr/libexec/path_helper` as a fallback.

**State belongs to a worktree and remote work to a repository.** Open repositories, published
graphs and tabs are kept by the worktree's path. A remote operation holds the Git directory that
linked worktrees share, so two of them cannot fetch at once.

**The tests run the same application.** `configure` in `src-tauri/src/application.rs` is generic
over Tauri's runtime, so a test host builds it on a mock one. The host passes in the parts it
replaces, because `Builder::manage` panics when a type is registered twice.
`WatcherState::disabled()` makes the watch register nothing.

**Imports go from `src/components/` to `src/lib/` and never back.**
`scripts/biome/lib-imports.grit` refuses the way back, `noImportCycles` in `biome.json` refuses
two files that import each other, and `scripts/folder-rings.test.ts` two folders that do.

**Only errors are logged**, with `eprintln!` in Rust and `console.error` in the window.

## The published graph

`GraphRebuild` in `src-tauri/src/state/` is the one way a graph is published. It keeps, for each
repository, the history it read, which refs are visible and the lanes for a clean and for a dirty
working tree, each laid out on first use. The window asks for rows a page at a time.
`docs/architecture/commit-graph.md` follows the data from the repository to the SVG.

A graph read before a change must never replace one read after it. Each opening of a repository,
each publication and each change of visibility has a number, and a result that carries an old one
is dropped. A reply carries its revision, and a request for rows of a revision that has been
replaced is refused. A read that saw the repository change under it is tried again, and if the
repository will not hold still, the graph already published stays.

Changing which refs are hidden lays out the history already read, without opening the repository.

Each publication of newly read history also moves review threads off commits that a rebase or an
amend replaced, onto the new copies (`follow_on_publication` in
`src-tauri/src/commands/review/rewrites.rs`). It writes nothing when a newer history has been
published meanwhile.

## Data flow

### Opening a repository

1. The window calls `open_repo` through `src/lib/tabs/repository-backends.ts`, and
   `src/lib/tabs/repository-opens.svelte.ts` decides which open wins where the user chose twice.
2. `open_repo` reads the history and publishes its graph on a blocking thread, then registers the
   repository.
3. It starts the watch on a thread of its own and answers without waiting for it, because
   registering an FSEvents stream waits on fseventsd and has taken 20 to 36 s while that was busy.
   The watch starts under the lock that registers the repository, and `close_repo` stops it under
   the same lock, so a watch is recorded only when no close or later open of that path came after
   its start. Once live it reports the whole repository as changed, since it missed anything
   earlier. If it cannot start, the window says so in a toast and the repository stays open.
4. The window draws the repository and asks for the first page of the graph.

### Restoring the tabs at startup

The tab strip is drawn before any repository is opened. `src/lib/tabs/repository-tabs.svelte.ts`
opens the active tab's repository first, and once its view has drawn, the others one at a time. A
tab the user chooses meanwhile goes next. A view is built when its tab is first chosen and stays
from then on, so its selection, scroll and unsaved text survive a change of tab.

The diff, the merge and rebase editors, the review and the commit details load their code when
they are first shown, through `src/components/repo/LazyView.svelte`, which offers a retry when that
fails.

### A change on disk

1. `trunk-watch` hands on a change 25 ms after it was reported, so an editor's write and rename
   arrive as one batch. A change that follows a delivery waits until 300 ms have passed since it,
   which bounds what a checkout or a build costs.
2. A batch waits while git holds the worktree's `index.lock`, for up to a second, so an operation
   run in a terminal shows its result and not a state halfway through it. It also waits, with no
   limit, while a command of the application's own is writing the repository.
3. `repo-changed` says what changed. `files` carries the paths. `unscoped` means that anything may
   have, and every view reads again. `refs` carries the revision of the graph published for them,
   and the views of the working tree stay idle unless `worktree_context_changed` says that HEAD
   or a stash changed too.
4. A view that listens through `src/lib/repo-change-subscription.ts` reads at once when its last
   read ended at least 200 ms ago, and otherwise 200 ms after it ended. It has one read running and
   at most one waiting, so a burst of events costs no more reads.
5. `src/lib/repo/repo-workspace.svelte.ts` holds one status of the working tree, which the staging
   lists, the graph's uncommitted row, the sidebar and the tab's badge all read. The selected
   file's diff is read again only for a change to that file or under `.git`, since the index and
   HEAD move what a staged diff compares against.

The system can drop a report, and a network drive may send none for what another machine wrote. So
once the window is back in front, the repository on show reads everything again (`missed` in
`src/lib/repo/announced-changes.svelte.ts`), and one in another tab does when that tab is shown.
Where the refs still match, this costs a status and a check of the refs, and no history walk.

The watch drops the paths git ignores before anything refreshes. It never drops a tracked or
conflicted path, a path inside a submodule, a `.gitignore`, a path under `.git` or one that climbs
out with `..`, and it drops nothing while the repository, its index or `core.ignoreCase` will not
read. Each watch keeps the index it parsed, because parsing it for every batch took about 39% of a
core in a debug build with 20,000 tracked files while a build wrote ignored output every 10 ms.
Every batch still opens the repository afresh, so the settings and ignore files it reads are the
present ones.

### A command that changes the repository

A command that changes refs runs through `on_repository::change` in
`src-tauri/src/commands/on_repository.rs`. The work runs with nothing about the graph held, since
its git may run hooks for as long as they take. `src-tauri/src/completed_change.rs` then publishes
the graph the change left and emits `repo-changed`. Staging, unstaging and discarding change no
ref, so they run through `run` beside it, the window reads the status again when they answer, and
the watch tells the other views.

A change that landed is answered as landed whatever its graph does. Where the graph will not read,
the event carries no revision, and each view reads for itself. A command that failed is announced
too, because git can change the repository before it stops, as a cherry-pick does on a conflict.

### A checkout over uncommitted changes

`src-tauri/git/src/checkout.rs` runs `git switch`, which carries along every change it does not have
to overwrite. When it refuses over a change to a tracked file, the window asks whether to bring the
changes along, and the command runs again with `edits_in_the_way` set to `autostash`.
`src-tauri/git/src/checkout/autostash.rs` then stashes the changes, switches, and applies the stash,
all under one hold of the write gate. The stash entry is dropped once every change is back, and stays
where they conflict or git will not apply it. Trunk runs these steps itself because
`git switch --merge` does so only in a recent git, and merges the changes with no stash before that.

### Fetch, pull and push

`src-tauri/src/remote/command.rs` holds the repository for the whole of a remote command, from
before git starts until the graph it left is published, and the hold is what a cancel stops. Git's
own output goes to a file, which is read for the reason when git fails.

A pull runs `git pull` under the user's configuration, and fills in three settings the user left
unset. The main button's pull passes `--ff` where `pull.ff` is unset, so a diverged branch merges
where git alone would refuse. Every pull sets `merge.autostash` and `rebase.autostash` for itself,
each only where the user set neither value for it, so uncommitted changes ride across the pull, as
in GitKraken. It never passes `--autostash`, which would outrank a setting the user did choose.

Before git starts, `src-tauri/git/src/pull_safety.rs` saves a copy of the uncommitted changes to
tracked files and leaves the index and the working tree as they were. The copy is kept when the
pull stopped in the middle of an operation that was not under way before, whatever ended it, and
the window then says where it is. Otherwise it is dropped. When the copy cannot be saved, the pull
runs as git alone would run it, and the window says why. An edit made while the pull fetches is
not in the copy.

A pull stopped after git set the uncommitted changes aside and before its rebase began leaves a
rebase that git's own abort, continue and skip cannot read. `src-tauri/git/src/operation/rebase.rs`
ends that one itself on Abort and puts the changes back.

### The automatic fetch

`src/lib/remote/autofetch.ts` decides when a repository is due and
`src-tauri/src/background_fetch.rs` does the work.

A repository is fetched a full interval after its last fetch, 60 seconds unless the user chose
another, and 0 turns it off. Repositories opened together are spread over the interval. The active
tab goes first, and no tab waits for ever. Nothing is fetched while the window has no focus. One
automatic fetch runs at a time across the application. A remote command the user starts on that
repository waits for it, and no new one starts while that command waits.

Each remote is checked in turn by the user's own `git fetch`, so its settings, credentials, SSH
setup, submodules, tags and linked worktrees follow git's rules, with these differences:

- A remote with `skipFetchAll` is left out, and so is one whose refspecs write local branches, as a
  mirror's do, since fetching it would drop unpushed commits.
- `--prune` is added only where every refspec writes under `refs/remotes/`, because elsewhere it
  deletes refs only the user has, and `--no-prune-tags` keeps it from taking their tags.
- `--no-write-fetch-head`, which needs git 2.29, keeps what the user fetched last, and
  `maintenance.auto=false` leaves repacking to their own commands.
- Git, SSH and Git Credential Manager are told not to ask for anything. A remote that needs an
  answer fails with git's reason, and the user's own Fetch still asks.

Refs are compared around each remote, so one that fails does not hide what an earlier one brought.
A fetch that changed nothing reads no history and tells the window nothing. One that changed refs
publishes a graph for each open worktree of the repository. The active view draws it at once and
the others when their tab is chosen.

A failed remote is tried again after a wait that doubles up to 15 minutes, or up to the interval
where that is longer, with some of it left to chance. Checking by hand clears the wait. Only the
automatic fetch prunes, so checking by hand again and again puts pruning off.

Each remote has 60 seconds. Then git is asked to stop, and killed 5 seconds later. A cancel asks it
to stop in the same way, because a git killed while it moves a branch leaves it locked and then
refuses every later fetch of that branch. On Windows a stop is a kill. Quitting stops an automatic
fetch and leaves a remote command the user started to finish.

Git runs the programs that a repository's own settings and hooks name, such as `core.sshCommand`,
`remote.<name>.uploadpack` and the `reference-transaction` hook. A clone brings none of them. A
repository unpacked from an archive can, so opening one lets it run a program within a minute.
