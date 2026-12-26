# Blame and line history run the git binary behind a typed interface

Trunk's blame, line history and rename-following file history read their answers from
the git binary, through a Rust interface that hands its callers typed results and keeps
the process and git's output format out of their sight. Everything else that reads the
repository stays on git2.

## Why not libgit2

git2 0.21 vendors libgit2 1.9.7. Its `include/git2/blame.h` marks all four
`GIT_BLAME_TRACK_COPIES_*` flags "not yet implemented", so it cannot find a line that
moved inside a file or came from another file (git's `-M` and `-C`). It has no option to
skip listed revisions, so it cannot honor `blame.ignoreRevsFile` or
`.git-blame-ignore-revs`. It has no incremental output and no counterpart of
`git log -L`.

It is also slower. Measured on 2026-12-18 on the trunk repository (4,984 commits), on
an Apple Silicon MacBook with a warm cache, one run each:

| File | lines / commits | libgit2 `blame_file` | `git blame` | `git blame -M -C` |
|---|---|---|---|---|
| src/components/repo/RepoView.svelte | 3066 / 266 | 0.74 s | 0.09 s | 0.37 s |
| src-tauri/src/commands/diff.rs | 2805 / 94 | 0.65 s | 0.04 s | 0.18 s |
| src/components/CommitGraph.svelte | 3379 / 321 | 0.86 s | 0.07 s | 0.36 s |

git 2.56.1 ran each plain blame about ten times faster than libgit2, and ran blame with
move and copy detection faster than libgit2 ran it without. The libgit2 tracker reports
the same gap and attributes it to repeated tree diffs for rename detection
(https://github.com/libgit2/libgit2/issues/3027), and gitui measured 197 s against git's
14 s on a Linux kernel file (https://github.com/extrawurst/gitui/issues/673). gitoxide's
`gix-blame` was rejected for the same reasons: its own status page says it is not yet
competitive with git and lists rename tracking and commits to ignore as open work
(https://github.com/GitoxideLabs/gitoxide/blob/main/crate-status.md).

## Why this fits the rule on the git binary

AGENTS.md runs the git binary where the user's own git has to behave as it does in
their terminal. Blame is such a case. A user who sets `blame.ignoreRevsFile`,
`blame.markIgnoredLines`, `blame.markUnblamableLines` or a mailmap expects every blame
they read to apply them, and users of other clients complain when one does not: Fork
ignored `blame.ignoreRevsFile` (https://github.com/fork-dev/TrackerWin/issues/1104), and
VS Code's maintainers point users to that setting rather than reading the file
themselves (https://github.com/microsoft/vscode/issues/255167).

The binary runs through `UserGit` in `src-tauri/src/user_git.rs`, like the other
operations the rule names, so it inherits the same process handling.

## The interface

Callers ask who wrote lines of the file one side of a view shows, with options
(ignore whitespace, ignore revisions, detect moves and copies), and receive typed
runs: a line range with the commit, the path and line the text came from and whether
the line was ignored, or the uncommitted change that wrote it, or why no line of the
file can be credited. Above the newest commit Trunk names each line's origin with
libgit2 from the diffs the views draw, and git blames only commits. Line history returns typed commits with
the lines' range in each. No caller builds an argument list or parses git's output, so
the engine behind the interface can change without touching them, for instance to
libgit2 if it gains move detection and closes the speed gap.

## What every run reads

Every run names the commit it reads by id and passes `--literal-pathspecs` and
`--no-replace-objects`, because a path is a file name and a replace ref would
credit text the commit does not store. `git log -L` also passes `--no-textconv`,
since a textconv driver rewrites the patch lines the history shows. Rename
pairing in `git log --follow` compares stored blobs whatever textconv says, so
file history leaves that flag off. In a partial clone a run passes
`--no-lazy-fetch` and answers `not_downloaded` rather than fetch from the remote
behind the user's back. A git too old for that flag answers `needs_newer_git`.
`src-tauri/src/history/git.rs` holds these rules for all three runs.

## What is remembered

A commit never changes, so neither does the blame of a file in it. Trunk keeps each
blame in memory under the commit that last changed the file, which means going back to
a file, or opening it at a later commit that left it alone, runs no `git blame`. It asks
git only for the lines no earlier blame covered.

What can change the answer is part of the key: the options, the git configuration blame
reads, the ignore lists, the mailmaps, and where a shallow or grafted history ends.
Reading those takes one `git config` run, and that run is what a remembered blame still
costs. `src-tauri/src/history/blame/settings.rs` names each one, and an option added to the blame
command that reads something new has to be added there.

Git's changed-path index (`git commit-graph write --changed-paths`) also makes blame
faster. Trunk does not write it, because it would add files to the user's repository.

## What the established clients do

Checked 2026-12-18 for the feature set this engine serves:

- GitKraken colors blame by author and opens blame and file history from a file's diff
  (https://help.gitkraken.com/gitkraken-desktop/diff/).
- Fork added rename-following file history in 1.0.52, back and forward in blame in 2.11,
  and history for a selected piece of code in 2.59 (https://git-fork.com/releasenotes).
- JetBrains exposes ignore whitespace, moves within a file and moves across files, and
  offers Annotate Previous Revision and Show History for Selection
  (https://www.jetbrains.com/help/idea/investigate-changes.html).
- GitHub web offers blame prior to a change and honors `.git-blame-ignore-revs`
  (https://docs.github.com/en/repositories/working-with-files/using-files/viewing-and-understanding-files).
- VS Code shows inline blame on the current line (https://code.visualstudio.com/updates/v1_96),
  and GitLens follows a file or a line across renames
  (https://github.com/gitkraken/vscode-gitlens).
- Zed shows inline blame and a file history panel (https://zed.dev/docs/git).
- GitHub Desktop has no blame (https://github.com/desktop/desktop/issues/2310).

JetBrains is the one client found to expose move detection, and the clients that skip
ignore-revs draw complaints. The libgit2 engine could offer neither.

## What would reopen this

libgit2 or gitoxide shipping move and copy detection and ignore-revs at a speed within
reach of git's on the files above.
