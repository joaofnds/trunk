# trunk-tui

Trunk's branch sidebar, commit graph, commit detail and file diffs, drawn in a terminal. It reads a repository and
changes only its index, when you stage or unstage a file or a hunk. The graph layout comes from Trunk's own `trunk-git` crate, so the
lanes, colours and rails match the desktop app's.

## Run it

```bash
mise exec -- cargo run -- /path/to/repo   # defaults to the current directory
```

The terminal needs truecolor (24-bit) support and a font with the box-drawing characters.

Enter goes from a commit to its files and from a file to its diff, and Esc backs out
the same way. The footer shows the keys for the pane you are in. On the WIP row the
files come in the sections of Trunk's staging panel: conflicted files when there are
any, then unstaged files, then staged files, with a file changed on both sides in both.
A conflicted file's diff shows it against HEAD, conflict markers and all.

| Keys | Does |
|------|------|
| `j` `k`, arrows | Move the selection, the detail pane's file cursor, or the diff's cursor, in whichever pane has focus |
| `g` `G`, Home End | Go to the first or last row |
| PgUp PgDn | Move a page |
| Ctrl-u Ctrl-d | Move half a page |
| `J` `K` | Next or previous file, in the diff or the files |
| `}` `{` | Next or previous hunk in the diff |
| `e` | Open the file in your editor, the one git would open, at the line under the diff's cursor when the diff is open. The app takes the terminal back when the editor closes |
| `s` `u` | In the files, stage the selected unstaged file or unstage the selected staged file. In the diff, stage or unstage the hunk under the cursor alone. A conflicted file is left for git to resolve |
| `h` `l`, Left Right | Focus the pane to the left or the right |
| Tab, Shift-Tab | Cycle the panes to the right or the left |
| `/` | In the graph, find a commit whose message or author holds what you type, or whose SHA starts with it, without regard to case. Enter selects the first one below the selection, wrapping round to the top, and Esc leaves the selection where it was |
| `n` `N` | In the graph, select the next commit the last search finds, below or above the selection |
| `R` | Read the repository again, for a change the app did not see. It follows changes on its own, and the footer says when it cannot |
| `[` | Hide or show the sidebar |
| `]` | Hide or show the detail pane: the selected commit's message, author, parents and changed files |
| Enter | On a commit, go to its files. On a file, open its diff in the graph's place. In the sidebar, select the ref's commit in the graph |
| Esc | Back out one level: from the diff to the files, from the files or the sidebar to the graph |
| `q` | Back out as Esc does, and quit from the graph |
| `Q`, Ctrl-c | Quit |
| `?` | List every key; any key closes the list |

To see one frame without a terminal, as text or as HTML:

```bash
mise exec -- cargo run --example frame -- /path/to/repo 132 44 text
```

## Build

`trunk-git` is a git dependency on a local clone of the trunk repository, pinned to one
commit, so this builds only on a machine with that clone at the path in `Cargo.toml`.

```bash
mise run check   # cargo fmt --check, clippy, and the tests
```

The check runs the tests without `HOME` or `XDG_CONFIG_HOME`, so your global git
configuration, an excludes file or a `core.editor`, cannot change what they see. A plain
`cargo test` reads it, and can fail for that reason alone.
