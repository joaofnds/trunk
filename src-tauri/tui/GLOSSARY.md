# Glossary

The words this project uses for the things a Git history holds and the ways it is drawn.
They follow Trunk's own glossary (`GLOSSARY.md` in the trunk repository), so both
frontends say the same thing in the same words. Add a term when you learn one.

## Repository

**SHA**: the hash that names a commit, written as 40 hex digits. Its first few digits
name the commit too, as long as no other commit starts with them.

**Ref**: a name pointing at a commit: a local branch, a remote-tracking branch, a tag, or
a stash entry.

**HEAD**: the commit, and usually the branch, that is checked out.

**Head chain**: the commits reachable from HEAD by first parents. The WIP row sits above
the first of them.

**Working tree** (worktree): the checked-out files a person edits. A repository can have
more than one: a **linked worktree** checks out another branch in a directory of its own,
sharing the history with the primary one.

**Git directory**: where git keeps the repository's history and bookkeeping, `.git` in
the working tree for the primary worktree. A linked worktree's is private to it, inside
the primary's, and shares that **common directory** with it.

**Index**: the next commit as staged so far, kept in the git directory. Git takes
`index.lock` while it writes the index, so a lock present means a checkout, a rebase or
a commit is halfway through.

**Staged change**: what the index holds that HEAD does not, the next commit as it
stands.

**Unstaged change**: what the working tree holds that the index does not, an untracked
file among them. A file changed again after it was staged has a staged change and an
unstaged one.

**Stage**: copy a file as the working tree holds it into the index, so its unstaged
change becomes a staged one. Staging a file the working tree no longer has stages its
deletion.

**Unstage**: put a file's index entry back as HEAD holds it, so its staged change becomes
an unstaged one again. A file HEAD does not have leaves the index and stays in the
working tree, untracked.

**Hunk**: one run of a file's changed lines, with the unchanged lines around it, as a
diff shows it. Staging or unstaging a hunk moves its lines alone and leaves the file's
other hunks where they were.

**Conflicted file**: a file a merge, rebase or cherry-pick could not combine. The index
holds its versions apart until it is resolved, and the working tree holds it with
**conflict markers** around each conflict, so it is neither staged nor unstaged.

**Ignored path**: a working-tree path a `.gitignore` rule matches and the index does not
track. Changes to it change nothing git shows.

**Stash**: a saved set of uncommitted changes, kept as a commit off to the side of the
history it was taken from.

**Merge**: a commit with more than one parent.

**Fork**: the point where two lines of history part, seen from the newer side: a commit
whose parent sits in another lane.

**WIP row**: the row drawn above the head chain when the working tree has uncommitted
changes. It stands for a commit that does not exist yet.

**Editor**: the program git opens for a person to write text in, such as a commit
message. Git takes the first one set of `GIT_EDITOR`, `core.editor`, `VISUAL` and
`EDITOR`, and `vi` when none is (git-var(1)).

## Commit graph

**Lane**: a vertical swimlane in the graph, identified by a column index (0 is leftmost).
HEAD's lane is column 0. In the terminal a lane is two cells wide.

**Rail**: the drawn line joining a commit to its parent. It runs down a lane and turns
across to another when the parent sits in a different one. Stash and WIP rails are dashed.

**Node**: the mark on a commit's row in its lane: a filled dot for a commit, a hollow dot
for a merge, a square for a stash, a dotted circle for the WIP row.

**Pill**: the label naming a commit's refs at the left of its row, coloured by the lane
of the commit it names.
