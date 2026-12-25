# Architecture

**Analysis Date:** 2026-05-14

> Most sections retain the May analysis. The startup-restoration, dirty-badge, automatic-fetch, graph-publication and
> remote-ownership sections were checked against source on 2026-10-11, and the pull's
> safety copy on 2026-10-28; this is not a
> fresh audit of the whole system. Trust `docs/architecture/commit-graph.md` and the
> source where an older section disagrees.

## System Overview

```text
┌──────────────────────────────────────────────────────────────────────┐
│                        Svelte 5 Frontend (WebView)                   │
│                                                                      │
│  App.svelte — tab manager, layout state, global event listeners      │
│    └── RepoView.svelte — per-repo orchestrator (all per-repo state)  │
│          ├── CommitGraph.svelte — graph + SVG overlay                │
│          ├── BranchSidebar.svelte — refs / branches                  │
│          ├── StagingPanel.svelte — working tree status               │
│          ├── DiffPanel.svelte — diff viewer                          │
│          ├── Toolbar.svelte — fetch/pull/push/undo controls          │
│          ├── RebaseEditor.svelte — interactive rebase UI             │
│          └── MergeEditor.svelte — three-way merge conflict editor    │
│                                                                      │
│  src/lib/ — pure utilities, Svelte $state stores, IPC wrapper        │
└───────────────────────────────┬──────────────────────────────────────┘
                                │  invoke("command_name", args)
                                │  Tauri IPC bridge
                                │  events: "repo-changed"
┌───────────────────────────────▼──────────────────────────────────────┐
│                          Rust Backend (Tauri 2)                       │
│                                                                      │
│  src-tauri/src/application.rs: plugins, window hooks, state, setup   │
│  src-tauri/src/commands/ — one file per command, in a folder by noun │
│  src-tauri/git/src/ — git2-based logic (graph, repository, types)    │
│  src-tauri/review/src/ — review store, document, comment resolution  │
│  src-tauri/watch/src/ — what a changed path is to the repository     │
│  src-tauri/src/state/ — Tauri-managed shared state (Mutex-wrapped)   │
│  src-tauri/src/watcher/ — notify-based fs watcher                    │
│  src-tauri/src/shell_env.rs — macOS PATH resolution                  │
│  src-tauri/src/user_git.rs: git binary runner, returns at its exit   │
└───────────────────────────────┬──────────────────────────────────────┘
                                │  git2 (libgit2 bindings)
                                │  subprocess: git remote ops, merge, rebase, cherry-pick, revert, reset
┌───────────────────────────────▼──────────────────────────────────────┐
│                      Git Repository (disk)                            │
│  All reads: git2::Repository opened fresh per command in             │
│  spawn_blocking. Automatic fetch uses an isolated git2 worker.        │
│  Foreground remote operations use Git subprocesses.                  │
└──────────────────────────────────────────────────────────────────────┘
```

## Component Responsibilities

| Component | Responsibility | File |
|-----------|----------------|------|
| `App.svelte` | Tab lifecycle, global layout state, keyboard shortcuts, window events, dirty tracking for unvisited tabs | `src/App.svelte` |
| `RepositoryTabs` | Active-first restoration, preparation queue and visited-view lifetime | `src/lib/tabs/repository-tabs.svelte.ts` |
| `LazyView.svelte` | Optional module loading, readiness, retry and cancellation | `src/components/LazyView.svelte` |
| `RepoView.svelte` | Lays out one repository: sidebar, graph or open file, side panes and dialogs. Its selection, diff, staging and the changes its parts follow are in `src/lib/repo/repo-workspace.svelte.ts` | `src/components/repo/RepoView.svelte` |
| `CommitGraph.svelte` | Renders the 4-layer graph pipeline. Paging, change counts, search, scrolling and the menus are in `src/lib/graph/graph-pages.svelte.ts`, `graph-diff-stats.svelte.ts`, `graph-search.svelte.ts`, `graph-scroller.svelte.ts` and `graph-menus.svelte.ts` | `src/components/graph/CommitGraph.svelte` |
| `BranchSidebar.svelte` | Lists local/remote branches, tags, stashes, one component per section in `src/components/sidebar/`. The repository's view reads the refs and holds the hidden ones, in `src/lib/refs/repo-refs.svelte.ts` and `hidden-refs.svelte.ts`, and acting on them is in `sidebar-ref-actions.svelte.ts` | `src/components/sidebar/BranchSidebar.svelte` |
| `StagingPanel.svelte` | Shows working tree status, stage/unstage/discard per file and hunk | `src/components/staging/StagingPanel.svelte` |
| `DiffPanel.svelte` | Orchestrates diff view mode (inline/split, hunk/full) | `src/components/diff/DiffPanel.svelte` |
| `Toolbar.svelte` | Fetch/pull/push buttons, undo/redo buttons | `src/components/toolbar/Toolbar.svelte` |
| `RebaseEditor.svelte` | Interactive rebase todo list UI | `src/components/rebase/RebaseEditor.svelte` |
| `MergeEditor.svelte` | Three-way merge conflict editor | `src/components/merge/MergeEditor.svelte` |
| `invoke.ts` | Wraps `@tauri-apps/api/core invoke`, parses JSON error strings into `TrunkError` | `src/lib/invoke.ts` |
| `preferences.ts` | Reads and saves one preference by its key, and saves the latest of each again before an update restarts the app. Each setting is declared beside the code that uses it, with the check its saved value passes when read | `src/lib/settings/preferences.ts` |
| `toast.svelte.ts` | Global toast notification state using module-level `$state` | `src/lib/toast.svelte.ts` |
| `remote-state.svelte.ts` | Per-tab remote operation state (`isRunning`, `error`) | `src/lib/remote/remote-state.svelte.ts` |
| `undo-redo.svelte.ts` | Undo and redo history for each repository, shared by every tab on it: the branches deleted in Trunk, newest first, and the steps Redo can take again, each naming where HEAD was left. Decides whether Undo puts back a delete or takes back a commit. The backend keeps each delete's settings under the number the history holds | `src/lib/refs/undo-redo.svelte.ts` |
| `commands/repo/` | `open_repo`, `close_repo`, `force_close_repo` — loads cache, starts watcher | `src-tauri/src/commands/repo/` |
| `commands/history/` | `get_commit_graph`, `get_graph_prefix`, `refresh_commit_graph`, `search_commits` — reads from `CommitCache` | `src-tauri/src/commands/history/` |
| `commands/staging/` | Full staging surface: status, stage/unstage/discard file/hunk/lines | `src-tauri/src/commands/staging/` |
| `commands/diff/` | `diff_unstaged`, `diff_staged`, `diff_commit_file`, `file_version`, `list_commit_files`, `list_compare_files`, `diff_compare_file`, `compare_stat`, `get_commit_detail`, `list_tracked_files`, `open_current_file`. Each reads through `file_diff/` | `src-tauri/src/commands/diff/` |
| `commands/blame.rs` | `line_credits`: who wrote each line one side of a view shows, the uncommitted change that wrote it or the commit the user's `git blame` names, or why no line of the file can be credited | `src-tauri/src/commands/blame.rs` |
| `commands/file_history/` | `file_history`: the commits that changed a file from a revision back, through its renames, a page at a time, read by running the user's `git log --follow`. `line_history`: the commits that changed a range of a file's lines from a revision back, through its renames, a page at a time, each with the lines as it left them, read by running the user's `git log -L`. `history_press`: what a press on lines one side of a view shows follows, the uncommitted changes that wrote or replaced them with their hunks and the commits their history starts from, or why the file's lines have no origin to follow. `file_history_starts`: the commits and paths a side's File history reads from, HEAD for a commit HEAD's history lists, each with the change that commit made. | `src-tauri/src/commands/file_history/` |
| `commands/branches/` | `list_refs`, `resolve_ref`, `resolve_commit_hashes`, `checkout_branch`, `fast_forward_to`, `create_branch`, `checkout_remote_branch`, `branch_hold`, `commits_only_on_branch`, `delete_branch`, `restore_branch`, `redo_branch_delete`, `rename_branch` | `src-tauri/src/commands/branches/` |
| `commands/remote/` | `git_fetch`, `git_fetch_background`, `git_pull`, `git_push`, `git_push_force`, `git_push_publish`, `get_push_target`, `push_branch`, `publish_branch`, `delete_remote_branch`, `list_remotes`, `push_tag`, `delete_remote_tag`, `cancel_remote_op`: foreground subprocess, background git2 worker. What runs git against a remote is in `remote/` | `src-tauri/src/commands/remote/` |
| `commands/commit/` | `create_commit`, `amend_commit`, `get_head_commit_message`, `get_user_name` | `src-tauri/src/commands/commit/` |
| `commands/commit_actions/` | `checkout_commit`, `create_tag`, `delete_tag`, `cherry_pick`, `revert_commit_begin`, `cherry_pick_continue/abort`, `revert_continue/abort`, `reset_to_commit`, `undo_commit`, `redo_commit`, `check_undo_available`, `head_oid`. What runs the user's git is in `operation/` | `src-tauri/src/commands/commit_actions/` |
| `commands/stash/` | `list_stashes`, `stash_save`, `stash_pop`, `stash_apply`, `stash_drop` | `src-tauri/src/commands/stash/` |
| `commands/operation_state/` | `get_operation_state`, `get_merge_message`, `merge_branch_begin`, `merge_continue/abort`, `rebase_branch`, `rebase_continue/skip/abort` | `src-tauri/src/commands/operation_state/` |
| `commands/interactive_rebase/` | `get_rebase_todo`, `start_interactive_rebase` | `src-tauri/src/commands/interactive_rebase/` |
| `commands/merge_editor/` | `can_take_sides`, `get_merge_sides`, `get_merge_base`, `highlight_merge_output`, `save_merge_result`, `prepare_mark_resolved`, `mark_conflicts_resolved`. What reads, writes and stages a resolution is in `merge_editor/` | `src-tauri/src/commands/merge_editor/` |
| `git/graph.rs` | `snapshot()` captures the repository, filters hidden refs/stashes and lays out the observed worktree state's placement in a `GraphSnapshot`. It and `graph/` hold commit ordering and every git2 read the pipeline makes | `src-tauri/git/src/graph.rs` |
| `git/placement.rs` | `assign_lanes()` — the pure lane assignment algorithm, columns, colours and edges | `src-tauri/git/src/placement.rs` |
| `git/graph_input.rs` | `layout()` — page slice and row hydration, and the committed capture format the golden suite reads | `src-tauri/git/src/graph_input.rs` |
| `git/ref_map.rs` | `build_ref_map()`, each commit's branches, tags and stashes as the graph labels them | `src-tauri/git/src/ref_map.rs` |
| `git/head.rs` | HEAD's commit and tree, with a branch that has no commit yet told apart from a HEAD that will not read | `src-tauri/git/src/head.rs` |
| `git/mid_operation.rs` | Whether a merge, a rebase or a conflict is unfinished | `src-tauri/git/src/mid_operation.rs` |
| `git/repository.rs` | Opening a repository: `validate_and_open()`, `enclosing_repository()`, and the user name it signs with | `src-tauri/git/src/repository.rs` |
| `git/branch/` | Local branches: `check_out`, `check_out_remote`, `create`, `rename`, `delete` with its undo and redo, each moving the branch's own settings with it, and `commits_only_on` | `src-tauri/git/src/branch/` |
| `git/checkout.rs` | The one way the working tree moves to another commit, keeping every uncommitted change it can and refusing otherwise | `src-tauri/git/src/checkout.rs` |
| `git/fetch.rs` | Native noninteractive fetch policy, applicable remotes, preflight, credential/ref safety and metadata receipts | `src-tauri/git/src/fetch.rs` |
| `git/ref_state.rs` | Lightweight ref/HEAD/upstream/stash identity used to decide whether graph capture is needed | `src-tauri/git/src/ref_state.rs` |
| `git/commit.rs` | A commit's own record read as text: its summary, body and message, its author and committer, and its parents | `src-tauri/git/src/commit.rs` |
| `git/diff.rs` | How every diff is built: the base options, the view's `DiffRequestOptions` layered on them, the commit, staged and one-file unstaged diffs built from them, a patch's hunks and lines read as the bytes git holds, and `Hunk::is_shown_as`, which finds the hunk a view showed in the diff as it is now | `src-tauri/git/src/diff.rs` |
| `git/diff/renames.rs` | `paired_diff`: the diff between two trees or a tree and the index with each rename paired into one delta, split into parts where many files moved | `src-tauri/git/src/diff/renames.rs` |
| `git/status.rs` | The one definition of a dirty working tree, and `working_tree()`: each changed file on the side it changed on, staged, unstaged or conflicted, a staged rename paired into one | `src-tauri/git/src/status.rs` |
| `git/staging.rs` | `stage_paths()` and `unstage_paths()`: a file's changes moved between the working tree and the index in one index write, refusing a conflicted file or one whose staging would drop another path from the index. `stage_lines()`, `unstage_lines()` and `discard_lines()`: chosen lines of the hunk a view showed applied alone, refusing a hunk the file no longer holds | `src-tauri/git/src/staging.rs` |
| `git/patch.rs` | The patch text that takes chosen lines of one hunk in either direction, the rest of the hunk kept as context or dropped | `src-tauri/git/src/patch.rs` |
| `git/index_change.rs` | `change_index()`: one change to the index, made again on what another git wrote meanwhile, which staging, unstaging and the stash write through | `src-tauri/git/src/index_change.rs` |
| `git/stash.rs` | The stash list, and saving, applying, popping and dropping an entry. Saving takes only what is staged, and applying keeps what is staged (`stash/save.rs`, `stash/apply.rs`) | `src-tauri/git/src/stash.rs` |
| `git/undo.rs` | Which commit Undo takes back and Redo restores, and when each may, read from HEAD and its log. The app runs the reset | `src-tauri/git/src/undo.rs` |
| `git/refs.rs` | `list()`: the refs the sidebar lists, the local branches with their upstream and tip, the remote-tracking branches with their remote, the tags and the stashes | `src-tauri/git/src/refs.rs` |
| `git/remote_tracking.rs` | `Remotes`: which remote a remote-tracking ref belongs to and which branch there it stands for, read through the fetch refspecs | `src-tauri/git/src/remote_tracking.rs` |
| `git/search.rs` | `Query` and `search()`: which commits a reader's query matches, by SHA prefix, message, ref name or author | `src-tauri/git/src/search.rs` |
| `background_fetch.rs` | Freshness/backoff, worker deadlines, metadata repair and shared-worktree reconciliation | `src-tauri/src/background_fetch.rs` |
| `fetch_worker.rs` | Private executable entry point and serialized native fetch receipt | `src-tauri/src/fetch_worker.rs` |
| `remote_ops.rs` | Labeled worktree/common-directory targets, operation identities and process ownership | `src-tauri/src/remote_ops.rs` |
| `git/types.rs` | The commit graph's DTOs (`GraphCommit`, `GraphEdge`, `RefLabel`), owned, with no git2 types | `src-tauri/git/src/types.rs` |
| `file_diff/` | A file's diff as the views receive it, built for a commit, the working tree, a current file or a `Comparison` of any two commits (no ancestry required; no base means an empty tree). Highlighting parses a bounded window above each cluster of displayed lines, with no cache and no warming | `src-tauri/src/file_diff/` |
| `operation/` | What moves a repository's history by running the user's own git: commit and amend, cherry-pick and revert with their continue and abort, merge, rebase and interactive rebase, reset, undo and redo, and reading which of them is in progress. Each change waits for its turn at the repository | `src-tauri/src/operation/` |
| `diff_stat.rs`, `file_status.rs`, `shown_hunk.rs`, `git_path.rs` | What several commands send or take: a change's size, a row of a list of changed files, the hunk a view showed and a path as git holds it. A reply only one command builds is declared beside that command | `src-tauri/src/` |
| `state/` | `RepoState` (open paths, each with the commit memo its graph captures reuse), `CommitCache` (versioned worktree graphs), `RunningOp` (shared-repository reservations); `GraphRebuild` owns checked capture and publication under current visibility | `src-tauri/src/state/` |
| `watcher/` | `watch_in_background` / `stop_watcher`: follows each open repository with a `trunk-watch` watch and publishes its batches as `"repo-changed"` events; `RepoChanged` carries changed paths, an optional checked graph revision, a refs-only marker, a completed-command marker and a replaced-server marker; `WatcherState::disabled()` turns the watch off | `src-tauri/src/watcher/` |

## Pattern Overview

**Overall:** Event-driven desktop app with strict frontend/backend separation via Tauri IPC.

**Key Characteristics:**
- Frontend is stateful (Svelte 5 `$state`/`$derived`) but never touches git directly — all git operations are `invoke(...)` calls
- Backend is stateless per-command: each command receives Tauri-managed state via `State<'_, T>` and opens a fresh `git2::Repository` inside `spawn_blocking`
- `git2::Repository` is not `Sync` — it is NEVER stored in `RepoState`. Only `PathBuf` is stored. Every command calls `git2::Repository::open(path)` fresh.
- Events flow backend→frontend, each an `Event` (`src-tauri/src/event.rs`) declared beside the type of what it carries: `"repo-changed"` (fs watcher + after write ops)
- Automatic fetch uses git2 in a private worker. Foreground remote commands run Git subprocesses.

## Layers

**Frontend UI Layer:**
- Purpose: User interaction, state display, keyboard shortcuts, layout management
- Location: `src/components/`
- Contains: Svelte 5 components, each co-located with a `.test.ts` file
- Depends on: `src/lib/` utilities, `invoke()` for all data
- Used by: Nothing (top of stack)

**Frontend Library Layer:**
- Purpose: Pure utilities, IPC wrapper, Svelte reactive stores
- Location: `src/lib/`
- Contains: `invoke.ts`, `command-arguments.ts` and `command-replies.ts` (what every command takes and answers with, written from Rust by `just command-types`), `event-payloads.ts` (what every event carries, written the same way), `preferences.ts`, `toast.svelte.ts`, `remote-state.svelte.ts`, `undo-redo.svelte.ts`, graph pipeline utilities
- Depends on: `@tauri-apps/api/*` plugins
- Used by: `src/components/`

**Commit Graph Pipeline (TypeScript, 4 layers):**
- Layer 1 (Rust): `graph::capture_remembering()` reads the repository and `GraphSnapshot` assigns columns, colors, edge types → `GraphCommit[]`
- Layer 2 (TS): `buildGraphData()` in `src/lib/graph/active-lanes.ts` → `OverlayGraphData` (nodes + connections)
- Layer 3 (TS): `buildOverlayPaths()` in `src/lib/graph/overlay-paths.ts` → SVG path strings; `wipMarkerPath()` there draws the WIP marker's ring
- Culling (TS): `getVisibleOverlayElements()` in `src/lib/graph/overlay-visible.ts` drops off-screen paths, dots and pills
- Hover naming (TS): `laneRefForRow()` in `src/lib/graph/lane-ref.ts` reads the hovered row's `lane_ref` — the ref that opened its lane, recorded by placement — drawn as a dimmed ref pill
- Layer 4 (Svelte): `GraphOverlay.svelte` renders SVG dots, paths, ref pills, placed over the rows by `VirtualList.svelte`
- Binding rules for this pipeline: `.claude/rules/commit-graph.md`

**Tauri Command Layer:**
- Purpose: Receive IPC calls, validate state, dispatch to git layer
- Location: `src-tauri/src/commands/`
- Contains: one file per command in a folder named for its noun, each a thin coordinator (open repo from state, call git fn, update cache, emit events)
- Depends on: `src-tauri/git/src/`, `src-tauri/review/src/`, `src-tauri/src/state/`
- Used by: Frontend via `invoke()`

**Git Abstraction Layer:**
- Purpose: All git2-based logic — pure functions operating on `git2::Repository`
- Location: `src-tauri/git/src/`, the `trunk-git` crate
- Contains: `graph.rs` (the repository read), `placement.rs` (the pure lane algorithm, with its lanes and the HEAD lane's members under `placement/`), `graph_input.rs` (page hydration), `repository.rs` (opening a repository), `head.rs` (what HEAD names), `ref_map.rs` (the refs at each commit), `commit.rs` (a commit read as text), `diff.rs` (how diffs are built), `diff/renames.rs` (deleted and added files paired into renames), `status.rs` (the working tree's changed files), `staging.rs` (stage and unstage a file or lines of a hunk), `index_change.rs` (one change to the index), `git_path.rs` (a path checked to name a file of the repository, and how one is shown), `patch.rs` (the patch for chosen lines), `refs.rs` (the ref listing), `remote_tracking.rs` (remote-tracking refs), `search.rs` (history search), `types.rs` (the commit graph's DTOs), `error.rs` (`TrunkError`)
- Depends on: `git2` crate. Not on Tauri or the review domain, which its manifest does not list
- Used by: `src-tauri/src/commands/`, `src-tauri/review/src/`

**Review Domain Layer:**
- Purpose: The code review store and the review document, shared by the review commands and the `trunk review` CLI
- Location: `src-tauri/review/src/`, the `trunk-review` crate
- Contains: `reviewdb/` (the SQLite store), `doc.rs` (the review document renderer), `resolution.rs` (whether a comment still resolves against the repository), `commit_set.rs` (the commits a review is about, in graph order), `range.rs` (the run of history a review can be started on), `snapshot.rs` (the dangling commit a review of uncommitted work is made against, and the ref that pins it), `anchor.rs`, `content_pin.rs` and `target.rs` (what a comment is left on), `thread_state.rs` (the states a thread moves between and who may move it)
- Depends on: `trunk-git`, `rusqlite`. Not on Tauri or syntax highlighting, which its manifest does not list
- Used by: `src-tauri/src/commands/review.rs`, `src-tauri/src/cli/`

**Watch Layer:**
- Purpose: Following a repository on disk, from registering its paths to handing on paced batches of what changed, shared by the app and trunk-tui, which each decide only what a batch means to their own views
- Location: `src-tauri/watch/src/`, the `trunk-watch` crate
- Contains: `watch.rs` (`Watch`, which registers a repository's paths and then hands its owner each batch on its own thread, and `Requests`, which asks it to catch up, to drop what a refresh covers, or to stop), `follower.rs` (which batches go out and when, with the time as an argument), `batch.rs` (what of a change a view shows, each path with its kind), `error.rs` (why a watch could not start), `git_dirs.rs` (a worktree's git directories and what a changed path under them is: refs, the index, git state, the worktree, or nothing a view shows), `ignores.rs` (which worktree paths git ignores, with the index kept between batches), `roots.rs` (the paths a watch registers and the forms its reports name the worktree by), `changes.rs` (what a `notify` event changed), `pacer.rs` (when a batch of changes goes out), `writers.rs` (who is midway through writing the repository)
- Depends on: `git2`, `notify`, and `trunk-git` for the write gate. Not on Tauri, which its manifest does not list
- Used by: `src-tauri/src/watcher/` and `src-tauri/tui/src/watch.rs`

**Managed State Layer:**
- Purpose: Cross-command shared state, Tauri-managed singletons
- Location: `src-tauri/src/state/`, `src-tauri/src/watcher/`
- Contains: `RepoState` (path registry, each open repository owning the `CommitMemo` its graph captures reuse and the `AheadBehindMemo` its ref listings reuse), `CommitCache` (one `GraphSnapshot` per repo: capture, visibility and clean/dirty lane placements, the unobserved one laid out in the background), `RunningOp` (operation reservations and process identity for cancel), `WatcherState` (fs watchers)
- Repository and graph entries use worktree paths. Remote reservations use operation identities and canonical common directories. `WatcherState::disabled()` makes the watch register nothing, which is how a test host runs `open_repo` unchanged with no filesystem watch
- Used by: All command modules via `State<'_, T>` injection

## Data Flow

### Primary Request Path: Open Repository

1. `WelcomeScreen.svelte` calls its `onopen` → `App.svelte`'s `openRepository` asks for a folder through `tauri-plugin-dialog`, or takes the path of the recent repository the user clicked, and opens it with `safeInvoke("open_repo", { path })` (`safeInvoke` in `src/lib/invoke.ts`)
2. Rust `open_repo` (`src-tauri/src/commands/repo/open_repo.rs`) captures the graph through `GraphRebuild::rebuild`, whose closure runs `repository::validate_and_open()` and `OpenRepo::read_graph()` on a blocking thread through `Activity::spawn_blocking`
3. Graph result cached in `CommitCache`, repo path registered in `RepoState`, then `watch_in_background()` starts the watch on a thread of its own and `open_repo` returns without waiting for it, because registering an FSEvents stream waits on fseventsd and has taken 20 to 36 s while it was busy. It starts under the lock that registers the repository, and `close_repo` stops it under the same lock, so a watch is recorded only if no close or later open of that path came after its start. It registers the worktree and any Git directory outside it with one stream start, reports the whole repository as changed once it is live (it misses anything earlier), and emits `"watch-unavailable"` if it cannot start, which `App.svelte` shows as an error toast while the repository stays open
4. Frontend receives `Ok(())`, updates `tabs` state in `App.svelte`, renders `RepoView.svelte`
5. `RepoView` → `CommitGraph` calls `safeInvoke("get_commit_graph", { path, offset: 0 })` → returns first 200 `GraphCommit` rows from cache
6. `CommitGraph` runs `buildGraphData()` → `buildOverlayPaths()` → renders SVG overlay via `VirtualList`

### Startup Restoration

Saved sessions restore the tab strip before opening repositories. `RepositoryTabs`
opens the saved active repository first; App mounts its view. After its graph or
alternate diff, merge, rebase or review view renders,
it prepares the remaining backends one at a time, yielding between repositories.
Selecting a pending tab takes priority after the current open completes. Inactive
views mount on first selection and stay mounted thereafter to preserve selection,
scroll and editor state. Diff, merge, rebase, review, commit-detail and comparison
views load their JavaScript on first use; a failed module load offers a retry.
The rebase editor, its diff previews, commit details and comparisons also permit
cancellation while their modules load or after a load failure. The tab strip loads
SortableJS asynchronously when more than one tab exists, so a single-tab session
needs no drag handler.

### Filesystem Change Path

1. `notify` reports a change in the watched repository, and `trunk-watch`'s pacer releases
   it 25 ms later, so an editor's write and rename arrive as one batch. A change that
   follows a delivery waits until 300 ms have passed since it, which bounds the refreshes a
   checkout or a build causes; a batch that refreshes nothing, such as ignored build output,
   starts no interval. While Git holds the worktree's `index.lock` a due batch waits, for up to
   a second, so an operation run in a terminal shows its result rather than a state halfway
   through it. While a writer in the app holds the repository's write gate, such as a pull
   running git, a due batch waits until the gate is free, with no time limit. When Git exits
   successfully after a pull, Trunk can cover the queued batch with the completion refresh
   before it reads the graph. The watcher still reports changes it receives after that
   handoff. A rescan or a backend error, where events may be lost, is unscoped
2. The watch `watcher/start.rs` starts emits Tauri event `"repo-changed"` with a `RepoChanged`
   payload: the repo path plus the changed paths relative to it. The write sites in
   `commands/` emit the same event with an empty path list, meaning the extent is
   unknown and every subscriber refreshes. Reconciled ref changes additionally carry
   a graph revision and distinguish refs-only changes from worktree context changes
3. Path-scoped frontend consumers start their read at once when their last read finished at
   least 200 ms ago, and otherwise 200 ms after it finished; more events do not move that
   deadline.
   `subscribeToRepoChanges` hands each event's changed paths to its subscriber, so a
   subscriber whose work depends on particular files can skip a write naming none of them.
   Refs-only events reach only subscribers that opt into ref changes
4. Each consumer admits one active read and one pending catch-up, so status, graph, review,
   toolbar and tab badge work complete independently without growing with the event count
5. A repository's workspace holds one status of its working tree, which the staging lists,
   the graph's uncommitted row, the sidebar and the tab's badge all read. `App.svelte` asks
   whether the tree is dirty for prepared repositories whose views have not mounted. The
   workspace notifies its graph, refs, recovery prompt and rendered working-tree diff while
   separately refreshing that status and the selected file. The branch sidebar publishes the HEAD branch from
   its refs response. Status, refs and the change notification
   refresh for worktree events, while the selected file's diff refetches only for a change
   naming that file or anything under `.git`, since the index and HEAD move what a staged
   diff compares against. Refs-only events update refs and consume the published cached
   graph without refreshing status, dirty badges or file diffs
6. Post-mutation status and review callers enter the same guard and wait for a run admitted
   after the active read rather than returning its older completion

The watcher drops a batch's ignored untracked paths before anything refreshes, so ignored
build output emits no change. A tracked or conflicted path, a path inside a submodule, a
`.gitignore`, a path under `.git` and one that climbs out with `..` are never dropped, and
nothing is dropped from a batch while the repository, its index or `core.ignoreCase` will
not read. Each watcher keeps the index it parsed and libgit2 rereads
it only when the file changed, since parsing it for every batch took about 39% of a core in
a debug drive build at 20,000 tracked files while ignored output was written every 10 ms. The
cost is that parsed index held in memory for each watched repository. Every batch still
opens the repository afresh, so config and ignore files read as they are now, and the index
is parsed again when `core.ignoreCase` changed or its file is gone. The event names the
changed paths, so a subscriber that depends on particular files skips a write naming none of
them, and the frontend bound limits the rest. No build-time CPU target is established.

### Staging a File

1. User clicks stage button in `StagingPanel.svelte` → calls `safeInvoke("stage_file", { path, filePath })`
2. Rust `stage_file` (`src-tauri/src/commands/staging/stage_file.rs`) opens the repository on a blocking thread (`on_repository::run`) and calls `trunk_git::staging::stage_paths`, which writes the index
3. Returns `Ok(())` → the watcher emits `repo-changed` naming the written path (or the frontend refreshes directly)
4. `StagingPanel` re-fetches status; `DiffPanel` re-fetches diff

### Remote Operation (Fetch/Pull/Push) Path

1. User clicks Fetch in `Toolbar.svelte` → `safeInvoke("git_fetch", { path })`
2. Rust `git_fetch` (`src-tauri/src/commands/remote/git_fetch.rs`) runs through `RemoteCommand` (`remote/command.rs`), which takes the repository's remote slot and spawns `git fetch --all` subprocess
3. The command reserves the shared repository before spawning; `RunningOp` attaches its owned process group for cancellation. The reservation lasts through exit and graph refresh. Git's stderr goes to a file, read once git exits, for the error message.
4. On subprocess exit: cache refreshed via `refresh_graph()`, `"repo-changed"` event emitted
5. Frontend graph auto-refreshes via step 3-5 of Filesystem Change Path

A pull runs the same `git pull` under the user's configuration, with a step on each side of
it. Where that configuration sets neither `pull.ff` nor an autostash key, the pull adds
`--ff` to the main button's pull and `--autostash` to every pull (`pull_args`), so a
diverged branch merges and uncommitted changes ride across it, as in GitKraken, where git
alone would refuse. After the reservation and before the spawn, `remote::pull::run` saves a pull safety copy
(`trunk_git::pull_safety`) of the tracked changes with `StashFlags::KEEP_ALL`, which leaves
the index and tree as they were, and records which mid-operation markers the repository
holds. After git exits, on every path including cancel and while the reservation is still
held, the copy is kept when a marker appeared that was not there before, and is otherwise
dropped at the position its oid has at that moment. A kept copy travels on the error as
`pull_safety_copy`, a pull git finished that still kept one returns `pull_kept_copy`, and
`remoteErrorMessage` names it. A copy that cannot be saved leaves the pull to run as git
alone would run it, and the reason travels as `pull_safety_copy_refused`, on a
`pull_without_copy` error when git finished. The copy is taken before git's fetch, so an edit made while
the fetch runs is not in it.

### Background Periodic Fetch

1. `App.svelte` owns `AutofetchScheduler`: one completion-based deadline for prepared repositories. Repositories added together are staggered across the configured interval (default 60 seconds; `0` disables). Restored tabs join individually after their backends open, each with a full interval before its first fetch (about 60 seconds by default). Focus loss and manual remote work disarm it. The active tab gets preference while overdue inactive tabs retain fairness.
2. `git_fetch_background` acquires an atomic reservation keyed by canonical Git common directory. One complete background job, including graph reconciliation, can run application-wide; a manual operation on the same shared repository waits for it to end, and no new background job starts while one waits. The operation identity controls cleanup after execution exits.
3. A private worker entry point in the Trunk executable runs git2 before GUI/runtime startup. The worker downloads, then asks its parent before it moves the first branch, because git leaves a branch locked when the process moving it is killed and then refuses every later fetch of it. The parent kills the owned process group on cancellation until it has said yes, and on a deadline at any time, and joins it before releasing exclusion. A worker whose parent is gone gets no answer and moves nothing. Foreground fetch/pull/push retain their existing Git subprocess path.
4. The worker checks configured remotes with all tags and pruning, honors `skipFetchAll`, guards checked-out destinations across linked worktrees, preserves accumulated per-worktree FETCH_HEAD metadata and creates a missing remote HEAD. The parent compares lightweight ref state and reconciles successful updates even after a later remote fails.
5. Unchanged input causes no history capture or repository event. Changed refs build one graph per affected open worktree and publish a path-scoped revision. The active view consumes its cached head at the loaded depth; inactive views retain the newest revision until activation. Ref-only events leave status, WIP and file-diff readers idle. Index, HEAD, config, stash and local file events retain their worktree refresh path.
6. Typed per-remote results keep last success separate from attempt and graph publication. Transient failures double their retry ceiling up to 15 minutes (or the configured interval, if longer), with jitter between 80% and 100% of the ceiling and never below the configured interval. Unsupported configurations use the same capped jittered retry or retry after a configuration change. Manual checks clear backoff and defer automatic checks for the remotes checked. Repeated manual checks can keep postponing the background tag/prune check; manual and background fetch scope is not identical. Pull exposes freshness, failure and retry through its accessible description.

Cancellation and timeout remain the primary terminal result if restoring earlier
FETCH_HEAD bytes fails. The report exposes that repair error separately. Cancellation
starts no later remote. The parent passes the login shell's PATH to the worker in
`TRUNK_RESOLVED_PATH` (`fetch_worker::RESOLVED_PATH_VARIABLE`) once the app has resolved it.
Before then the worker resolves it itself, so a stuck startup script remains cancellable and
bounded by its deadline. Worker input,
output and exit-observation failures have distinct
codes. One deadline of 60 seconds covers a remote's download, including its credential
descendants, and a second one covers moving its branches. Neither is a whole-job budget.
Several stalled remotes can therefore hold the reservation for several deadlines, followed
by reconciliation. Ownership lasts until process exit and publication.

The libgit2 worker supports local, unauthenticated HTTP(S) and SSH transports, SSH agent
authentication, simple OpenSSH Host/IdentityFile settings, URL rewrites and native HTTPS
CONNECT proxy settings. Authenticated HTTP(S) returns `unsupported_transport` before
running a credential helper or supplying credentials. URLs containing user information
are refused before network access. The pinned libgit2 can replay credentials across
redirects without another credential callback, and its redirect setting does not block
same-host port changes. The worker therefore cannot safely authenticate HTTP(S) through
that API. Foreground Fetch remains available for these repositories.

Nonempty global `http.extraheader` settings are also refused before network access because
the native HTTP stack can replay them across redirects; an empty reset remains supported.
Native host/certificate verification remains enabled. Other inspectable capability
refusals include negative refspecs, shallow repositories, plain HTTP proxies, partial-clone
filters and custom SSH commands, proxy jumps or trust/algorithm policies. Refused
repositories receive no automatic remote updates until their configuration is supported.

Git normally considers submodule fetching without an explicit recursion setting. The
worker conservatively refuses repositories containing `.gitmodules` or any effective
`submodule.*` configuration unless `remote.<name>.fetchRecurseSubmodules=false` or
`fetch.recurseSubmodules=false` disables recursion. That setting enables background checks
of the parent repository; fetching submodules still requires foreground Fetch.

The watcher filters fetch bookkeeping (FETCH_HEAD, objects, ordinary reflogs and lock files),
watches shared Git directories for linked worktrees and compares ref input stamps rather
than dropping notifications for a time window. Ref reconciliation waits for an automatic
owner and holds an admission guard through capture and publication, excluding a new
automatic fetch on that shared repository. Foreground ownership does not block independent
terminal ref reconciliation. Session/generation checks fence closed or
superseded graph publications. A background job reconciles only the worktree opening
sessions it admitted; completion cannot begin reconciliation for a reopened session.
Graph page/stat requests name the revision they index and
reject a replacement that happened before notification delivery.

Ref reconciliation waits for an automatic owner, whose transport has a deadline. It does
not wait for a foreground owner: terminal ref changes still pass through the capture and
publication fences while a foreground network command is held. Changed refs update graph
and branch projections on activation of an inactive tab. Both review refreshes first move threads off commits that left the published graph
onto their rewritten copies, and a failure there leaves the refresh running. Review
refreshes check commit
anchor availability and resolve anchors only; they preserve current-file results and
snapshot supersession markers. File/index/HEAD/config/stash events keep the full local
staleness path. Local and ref observations have separate generation fences, so a partial
ref refresh cannot discard an in-flight local observation. Ref-derived staleness writes
are quiet for the database revision poll; the scoped caller refreshes its projection
directly. Primary review writes retain broad notifications. Each app instance observes
its own repository ref events, so these derived writes do not announce an external
store revision.

**State Management:**
- `App.svelte` owns: tab array, active tab, layout dimensions (pane widths, zoom) — all `$state`
- `RepositoryTabs` tracks backend readiness and whether each restored repository has been visited, separately from App's persisted tab list
- `RepoView.svelte` owns: per-repo selection state (selected commit OID, selected file, working-tree status, head branch) — all `$state`
- `App.svelte` creates a per-tab `RemoteState` through a factory function and passes it as a prop to `RepoView` and `Toolbar`
- `toast.svelte.ts` keeps module-level `$state` as a lightweight global store, and `undo-redo.svelte.ts` keeps module-level `SvelteMap`s holding one history for each repository path
- Preferences are saved in `trunk-prefs.json` through `src/lib/settings/preferences.ts`

## Key Abstractions

**`TrunkError` (Rust, with a TypeScript type written from it):**
- Purpose: Typed error transport across IPC boundary
- Rust: `src-tauri/git/src/error.rs` holds a `code`, one of the `Code` variants in `error/code.rs`, and a `message` in words a user is shown. Tauri serializes it as the rejection
- TypeScript: `safeInvoke` in `src/lib/invoke.ts` rethrows every rejection as a `TrunkError`, whose codes `just command-types` writes from `Code`, so a code the backend never sends does not compile
- Pattern: Commands return `Result<T, TrunkError>`. `trunk serve` writes the error to another machine as JSON in a string, the only form v0.85 and older read a message from

**`GraphCommit` DTO:**
- Purpose: Complete per-commit graph data crossing the IPC boundary
- Rust: `src-tauri/git/src/types.rs`, `GraphCommit` — owned types only, no git2 lifetimes
- TypeScript: `GraphCommit` in `src/lib/command-replies.ts`, which `just command-types` writes
- Contains: OID, summary, author, column assignment, color index, edges, ref labels, flags (is_head, is_merge, is_stash)

**`CommitCache`:**
- Purpose: One `GraphSnapshot` per repository: shared captured history, visibility and clean/dirty lane placements, each laid out once on first use; rows are hydrated in requested pages
- Location: `src-tauri/src/state/`
- Populated: commands that rebuild the graph go through `GraphRebuild`. Its capture closures return a checked `GraphRead` containing the capture and ref input stamp. The publisher applies the current `RefVisibility`, rechecking it before publication. `set_ref_visibility` usually re-lays out the cached capture without opening the repository, through `GraphRebuild::publish_relayout`; its uncached path uses the same checked capture producer.
- Consumed: `get_commit_graph` uses `CommitCache::read_versioned` to hydrate a page from the requested offset. A jump can extend that page to a deeper target. When the target is absent, the lookup returns `null` without hydrating rows. `get_graph_prefix` and refreshes read from the top to the caller's loaded depth, with a one-page minimum.
- Observed: each publication of a new capture, never a relayout or a visibility change over the same one, notifies the review follow (`follow_on_publication` in `src-tauri/src/commands/review/rewrites.rs`), which moves threads off commits that left the published history onto their rewritten copies. A follow writes nothing once the cache holds a newer history than the one it decided on.
- Opening sessions, publication generations, visibility checks and per-worktree capture gates prevent an older result from replacing a newer graph. Responses carry a revision; graph-indexed reads reject stale revisions.
- `CommitCache`'s fields are private to `state/`. Commands publish through `GraphRebuild` and use named read accessors. A command that changes a repository runs through `on_repository::change` (`src-tauri/src/commands/on_repository.rs`), which does its work off the async runtime with nothing about the graph held, then hands over to `completed_change::publish` (`src-tauri/src/completed_change.rs`), as a remote command does. That publishes the graph the change left under the worktree's opening session, publication generation and latest visibility, and emits `repo-changed`. A change that landed is answered as landed whatever its graph does: where the graph will not read, the event carries no revision and each window reads for itself. A command that failed is announced that way too, since git can have changed the repository before it stopped, as a pick does on a conflict. Input invalidation clears the fresh publication stamp without superseding a capture already in progress, retaining the captured reference identity for checked worktree reuse. Worktree refresh checks refs around a dirtiness observation and selects that state's layout; an epoch raced by a local write is retryable. A capture that observes concurrent input changes is retried; if it remains unstable, the publisher retains the cached graph. The next refresh can reuse matching history or capture changed refs. Completed commands request frontend reads immediately and reuse checked published revisions; watcher bursts retain their coalescing deadline.

**`RepoState` (path registry):**
- Purpose: Maps repo path strings to `OpenRepo`, the repository's location and the commits its graph captures have read, as proof that a repo is "open"
- Location: `RepoState` in `src-tauri/src/state/open_repos.rs`
- Note: NEVER stores `git2::Repository` handles (not Sync). Every command opens fresh.

**`safeInvoke`:**
- Purpose: Single IPC call site that normalizes error handling
- Location: `safeInvoke` in `src/lib/invoke.ts`
- Pattern: All frontend→backend calls go through this. Do not call `invoke()` directly.

## Entry Points

**Rust binary:**
- Location: `src-tauri/src/main.rs` (4 lines) — delegates to `trunk_lib::run()`
- Actual startup: `run()` in `src-tauri/src/lib.rs` calls `desktop::run`, which hands `tauri::Builder::default()` plus `tauri_plugin_single_instance` to `configure<R>` in `src-tauri/src/application.rs`. That adds every other plugin, the managed state and the command handler from `src-tauri/src/commands/registry.rs`, then calls `.run(generate_context!())`. `configure` is generic over the runtime so a test host can build the same application on `tauri::test::MockRuntime`

**Frontend HTML:**
- Location: `index.html` — loads `src/main.ts`

**Frontend TypeScript:**
- Location: `src/main.ts`, which starts the window's services and calls `mountApp` in `src/mount-app.ts` with the page's own clock and timers. That mounts `App.svelte` in `#app` and hands them on, since no component reaches for them itself

**Frontend root component:**
- Location: `src/App.svelte` — tab manager, layout, global listeners

**Tauri command surface:** `src-tauri/src/commands/registry.rs` lists every command Trunk
answers, each in the repository set or the app set.
What a command takes and what it answers with are typed once, in Rust. Each type derives
`ts_rs::TS` and is listed in `arguments.rs` or `replies.rs` under
`src-tauri/src/commands/registry/typescript/`, and `just command-types` writes
`src/lib/command-arguments.ts` and `src/lib/command-replies.ts`, reading each parameter's name
and type out of the command's signature. The Rust tests fail while either file disagrees with
Rust, and `safeInvoke` takes both types from them, so a call that misnames or leaves out an
argument does not compile. `events.rs` there lists each event Trunk emits, and the same recipe
writes `src/lib/event-payloads.ts`, from which `onAppEvent` and `subscribeToAppEvent` take what
a listener hears.

## Architectural Constraints

- **Threading:** Tauri uses tokio async runtime. Repository mutation/capture work runs in `spawn_blocking`; automatic transport work runs synchronously in its isolated worker. Foreground remote subprocesses use `tokio::process::Command`, waited on until git exits.
- **git2 not Sync:** `git2::Repository` cannot be stored in shared state. Each command opens its own fresh handle, as `state::RepoState` documents.
- **Git execution:** Foreground remote commands, merge, rebase, cherry-pick, revert and reset run the git binary, as do the commits that conclude a merge, cherry-pick or revert. Staging runs it for the files libgit2 cannot convert, those with a filter driver or a working-tree encoding, and the terminal app then starts the git on its own PATH. Other local operations and automatic fetch use git2. AGENTS.md states which operations may run the binary and why. In the window, every one of those runs starts through `UserGit` in `src-tauri/src/user_git.rs`, whose `output` and `spawn` return when git exits rather than when git's output closes, because a process a hook leaves in the background holds that output open. `spawn` serves the remote commands, which the user can cancel while they run. A refusal is reported through `user_git::refusal`: git's stderr, else its stdout, else its exit status, since a hook can refuse without printing anything.
- **Global state:** Tauri manages `RepoState`'s path registry, `CommitCache`'s graph/session/revision maps, `RunningOp`'s identity-based remote reservations and `WatcherState`'s watchers/pending ref reconciliations. Worktree UI/cache entries use repository paths; remote exclusion uses canonical common directories. `WatcherState.enabled` lets the App harness disable filesystem watching, and the state is passed into `configure` because `Builder::manage` panics on a duplicate type.
- **Circular imports:** The modules at the root of each Rust crate import each other one way, and `src-tauri/tests/suite/module_layering.rs` fails when an import closes a ring. No two frontend files import each other, a type included, which `noImportCycles` in `biome.json` refuses. Neither do two folders at the root of `src/lib` or of `src/components`, where a file at the root counts as a folder of its own, and `scripts/folder-rings.test.ts` names the imports that close such a ring. The frontend goes `components/` → `lib/` → `@tauri-apps/`, and `scripts/biome/lib-imports.grit` refuses an import of `components/` from `lib/`.
- **One name for one thing:** A folder of `src/lib` and the folder of `src/components` named after it are one feature, and no name there stands for two things, a type that comes from Rust included. `scripts/shared-names.test.ts` names the files that break this.
- **macOS PATH:** `src-tauri/src/shell_env.rs` reads the user's login-shell PATH, with `/usr/libexec/path_helper` as a fallback, because GUI apps inherit a minimal launchd PATH.
- **Multi-tab:** Repository/cache state uses worktree paths, and remote exclusion resolves their common Git directories. Per-tab frontend state (`RemoteState`, `UndoRedoManager`) is created in `App.svelte` via factory functions and passed as props.

## Anti-Patterns

### Bypassing `safeInvoke`

**What happens:** Calling `invoke()` from `@tauri-apps/api/core` directly in a component.
**Why it's wrong:** A rejection may be a `TrunkError`, one written as JSON in a string by another machine, or bare words. Direct `invoke()` calls have to tell them apart.
**Do this instead:** Always use `safeInvoke()` from `src/lib/invoke.ts`. It throws a typed `TrunkError` for all three.

### Storing git2 Types in State

**What happens:** Storing `git2::Repository`, `Commit<'repo>`, or any lifetime-bearing git2 type in `RepoState` or another `Tauri::State`.
**Why it's wrong:** `git2::Repository` is not `Sync` — the compiler will reject it.
**Do this instead:** Store only `PathBuf` in `RepoState`. Call `git2::Repository::open(path)` fresh inside `spawn_blocking` in each command.

### Fixing Graph Layers Cross-Layer

**What happens:** Post-processing `buildGraphData()` output in `GraphOverlay.svelte` to compensate for something `graph.rs` should have done (or vice versa).
**Do this instead:** Fix the stage that owns the data. The prohibition and its reasoning are a binding rule in `.claude/rules/commit-graph.md`; `docs/architecture/commit-graph.md` has the stage ownership.

## Error Handling

**Strategy:** One typed error crosses the IPC boundary.

**Patterns:**
- Rust commands return `Result<T, TrunkError>`
- `TrunkError` has a `code` from one list both sides share (e.g., `"not_open"`, `"auth_failure"`, `"dirty_workdir"`) and a human-readable `message`
- `safeInvoke` on the frontend rethrows every rejection as a `TrunkError` object
- Components `catch` the typed error and either show a toast (`showToast(e.message, "error")`) or display inline error state
- Remote op errors are classified by `classify_git_error()` in `src-tauri/src/remote/git_error.rs`, which maps stderr substrings to error codes

## Cross-Cutting Concerns

**Logging:** No structured logging framework — Rust uses `eprintln!` sparingly; frontend uses `console.error` for non-fatal catch blocks.
**Validation:** Input validation in Rust commands (repo path must be in `RepoState`, OIDs parsed via `git2::Oid::from_str()`). No frontend validation layer.
**Authentication:** No app-level auth. Foreground Git subprocesses use the user's existing authentication configuration. The background libgit2 worker supports the documented SSH policies and unauthenticated HTTP(S); HTTP(S) authentication challenges return a capability result for manual Fetch.
**Persistence:** `trunk-prefs.json` via `src/lib/settings/preferences.ts` and the `prefs_get` and `prefs_set` commands. Covers: recent repos, open tabs, zoom level, pane sizes, column visibility/widths, diff preferences, fetch interval.

---

*Architecture analysis: 2026-05-14*
