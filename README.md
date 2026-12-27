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

## Install

On a Mac, with [Homebrew](https://brew.sh):

```sh
brew install --cask joaofnds/tap/trunk
```

Installers for macOS, Windows and Linux are on the [releases page](https://github.com/joaofnds/trunk/releases/latest).

### Nix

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

To see how a file came to be, right-click it in any list of changed files, or press **Shift+F10** on its row, and choose **Show File History**. The list follows the file through its renames. Pick a commit to see the file as that commit left it.

## Code review

Review changes with comments on diff lines, current file content, or whole files. The review pane keeps feedback and replies together, with filters for threads that need your attention.

Send feedback to a coding agent as you go or in a batch. Agents can reply and mark fixes addressed through the [`trunk review` CLI](docs/review-cli.md); you decide when a thread is done.

![Trunk's review pane with inline comments, agent replies, and thread statuses](docs/review.png)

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

Architecture notes and decision records live in [`docs/`](docs/README.md).

## License

Apache-2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
