# Trunk

A fast, native desktop Git GUI. Open any repository, read its history as a commit graph, stage work, and commit without touching the terminal.

![Trunk's commit graph, branch sidebar, and commit panel](docs/screenshot.png)

## Why

Most Git GUIs feel heavy or hide what Git is doing. Trunk renders the full commit graph with virtual scrolling, so a 50k-commit history scrolls as smoothly as a tiny one. The graph topology gets computed in Rust through libgit2, not pieced together from CLI output.

## Features

- **Commit graph** with branch, tag, and stash labels and distinct merge dots
- **Staging** files or everything, then commit with a message and body
- **Diffs** for any commit, staged change, or working-tree change
- **Branches** checkout, create, merge, and rebase
- **Merge editor** compare both sides of a conflict, edit the result, and stage it
- **Remotes** pull, push, and fetch
- **Stashes** create and pop
- **Interactive rebase** with a reorder-and-edit editor
- **Code review** with inline comments anchored to diff lines
- **Live updates** from a filesystem watcher that refreshes status when files change on disk

## Install with Nix

On Apple Silicon and x86 Linux, run the latest release with:

```sh
nix run github:joaofnds/trunk/nix
```

To stay on one release, name its tag, as in `nix run github:joaofnds/trunk/nix-v0.87.0`.

On macOS, the Sharing setting does not work from a Nix install, because it needs Trunk directly in an Applications folder.

## Find and filter

Press **⌘F** on macOS or **Ctrl+F** on Windows and Linux to find text in the commit graph, a source diff, the selected commit message, or an interactive rebase plan. Click the commit message to search its subject and body while a diff is open. Enter and Shift+Enter step through matches. Escape closes Find.

In Commit, Compare, or the working tree, focus the file list and press **/** or click the filter icon. The filter uses fzf syntax. Type `ntv` to find `native.ts`. The matching letters light up in the filename, its folders, or both. A lowercase term ignores case. An uppercase letter makes that term case-sensitive. Combine terms to narrow a search, for example `drive .ts$ !test` for TypeScript paths matching `drive` that exclude `test`. Either name of a rename can match.

The working tree shows how many files match in each section. A button such as **Stage 3 matches** acts on those files, and **Commit** includes the entire index. In the sidebar, **/** focuses the branch, tag and stash filter. In Review, it filters threads by path or discussion text within the selected state preset.

To see how a file came to be, right-click it in any list of changed files, or press **Shift+F10** on its row, and choose **Show file history**. The list follows the file through its renames. Pick a commit to see the file as that commit left it.

## Code review

Review changes with comments on diff lines, current file content, or whole files. The review pane keeps feedback and replies together, with filters for threads that need your attention.

Send feedback to a coding agent as you go or in a batch. Agents can reply and mark fixes addressed through the [`trunk review` CLI](docs/review-cli.md); you decide when a thread is done.

![Trunk's review pane with inline comments, agent replies, and thread statuses](docs/review.png)

## Recover a merge edit on macOS

When **Save and Mark Resolved** replaces a working file, Trunk keeps the original in that worktree's Git directory. If another editor still has the original open and writes through that handle, its edits land in the retained file. Once Save succeeds, the working file contains your resolution and Git has staged it.

From the affected worktree, run this command to open the recovery folder in Finder.

```sh
open "$(git rev-parse --absolute-git-dir)/trunk-merge-recovery-$(id -u)"
```

Each save has its own folder. The `path` file names the repository-relative path. After a successful Save, `original` contains the displaced file. Finish saving in the other editor and close the file there. Copy `original` to a separate location, compare it with the resolved file, and stage any edits you want to keep.

If Trunk quit during Save, compare the working file and `original` first. Either can hold the proposed resolution with mode `000`. Its owner can grant themselves read access to that file before comparing. If Git reports an index lock, `git rev-parse --git-path index.lock` gives its location. Close Trunk and check that no Git operation is using this worktree. Remove the lock only after confirming it is stale, then stage the resolution.

Each macOS account has its own recovery folder. Recovery files stay in the worktree's Git directory until you remove them. To reclaim space, move the individual save folders you have finished with to the Trash, then delete those items from the Trash. If another program also replaced the working file, use the `path` files to find the saves for that file. A file named `withdrawn` holds the version removed while restoring the working path.

If the working file and its Git directory are on different volumes, Trunk cannot move the original into recovery. Use **Copy draft** to copy Output with its line endings. Save it in your editor, then use the **+** (Stage file) beside that file in Trunk.

In a shared checkout, macOS can refuse to give a replacement file the original owner or group. If Trunk reports that it cannot preserve ownership, have the owner perform the save or staging step.

## Stack

Tauri 2 shell, Svelte 5 frontend (runes, Tailwind CSS 4), Rust backend. Trunk uses libgit2 for repository access and invokes Git for operations that depend on the user's configuration, including clean filters when staging a merge resolution.

## Develop

[mise](https://mise.jdx.dev) installs the Rust, Node, Bun, just and test runner versions the project pins. Install your system's [Tauri prerequisites](https://tauri.app/start/prerequisites/) and Python 3.11 or newer yourself. Then, in a clone:

```bash
mise trust && mise install
bun install
bunx playwright install webkit   # the browser that draws the visual baselines
```

```bash
just          # list every recipe
just dev      # run Vite + Tauri in watch mode
just build    # production build
just check    # all checks, from formatting to the visual baselines
```

Run `just check` before you commit.

Architecture notes, decision records, and known issues live in [`docs/`](docs/README.md).

## License

Apache-2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
