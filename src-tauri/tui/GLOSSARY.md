# Glossary

The words this project uses for the things a Git history holds and the ways it is drawn.
They follow Trunk's own glossary (`GLOSSARY.md` in the trunk repository), so both
frontends say the same thing in the same words. Add a term when you learn one.

## Repository

**Ref**: a name pointing at a commit: a local branch, a remote-tracking branch, a tag, or
a stash entry.

**HEAD**: the commit, and usually the branch, that is checked out.

**Head chain**: the commits reachable from HEAD by first parents. The WIP row sits above
the first of them.

**Stash**: a saved set of uncommitted changes, kept as a commit off to the side of the
history it was taken from.

**Merge**: a commit with more than one parent.

**Fork**: the point where two lines of history part, seen from the newer side: a commit
whose parent sits in another lane.

**WIP row**: the row drawn above the head chain when the working tree has uncommitted
changes. It stands for a commit that does not exist yet.

## Commit graph

**Lane**: a vertical swimlane in the graph, identified by a column index (0 is leftmost).
HEAD's lane is column 0. In the terminal a lane is two cells wide.

**Rail**: the drawn line joining a commit to its parent. It runs down a lane and turns
across to another when the parent sits in a different one. Stash and WIP rails are dashed.

**Node**: the mark on a commit's row in its lane: a filled dot for a commit, a hollow dot
for a merge, a square for a stash, a dotted circle for the WIP row.

**Pill**: the label naming a commit's refs at the left of its row, coloured by the lane
of the commit it names.
