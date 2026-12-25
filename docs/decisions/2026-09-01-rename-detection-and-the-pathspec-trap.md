# Rename detection runs on whole diffs, and never on the unstaged workdir

Status: accepted, 2026-09-01. Closes TRUNK-82; the gap is ranked first in doc-44.

## What a rename looked like

Trunk showed a renamed file as a full delete plus a full add. Reviewing any
rename meant reading the whole file twice and pairing the halves by eye, and the
file list said two files changed where one had moved. git, delta, difftastic and
GitHub all show one renamed entry carrying only the real hunk.

libgit2 has always been able to pair the two deltas. The diff's reply had a
status for a renamed file and nothing ever produced it, because no display path called
`find_similar`.

## A pathspec silently defeats detection

Every single-file diff used to narrow itself with `DiffOptions::pathspec`. That
is filtering libgit2 applies while *building* the diff, before any find options
run. Probed against git2 0.21: with a pathspec naming the new path, the delta is
`Added` and stays `Added` no matter what `DiffFindOptions` follow, because the
delete side was excluded before there was anything to pair it with.

So a single-file request now builds the whole tree's diff, detects, and selects
the file afterwards, matching either of its paths. `diff_one_file` in
`src-tauri/src/file_diff/delta.rs` is that selection, and it reads the chosen delta with
`Patch::from_diff` rather than walking the diff: libgit2 generates every delta's
patch before it calls a `foreach` callback, so a callback that skips unwanted
files still pays for them. The numbers, and that refuted approach, are in
`docs/performance-patterns.md`. Selecting this way is faster than the pathspec
it replaced, so the pairing costs nothing here.

## An unstaged rename is not a rename yet

git does not pair an unstaged rename, and neither should Trunk. With the old
path deleted and the new one untracked, `git status` reports `D old` and `?? new`
and `git diff --stat` reports only the deletion. The pair appears only once the
change is staged, as `old => new`.

This is why `diff_unstaged_inner` keeps its pathspec and gains no detection, and
why the four workdir diffs in `commands/staging.rs` were not touched. They still
narrow with a pathspec, read delta zero, and apply the whole diff they built, all
of which stay correct precisely because that path sees no renames.

The two HEAD-to-index staging paths are a different matter, and the first version
of this change got them wrong. `diff_staged_inner` gained detection, so the
staged view began pairing a rename into one entry with a hunk per edited line,
while `unstage_hunk_inner` and `unstage_lines_inner` rebuilt the diff without it
and saw a whole-file add. Unstaging the one-line hunk the user clicked reversed
all twenty lines and emptied the index, with no error. That is exactly TRUNK-73's
failure mode, found in review.

Both now build through `staged_diff` and select their delta by path instead of
assuming index zero, and the apply is restricted to that delta — something the
pathspec used to provide for free. The partial patch names each side's own path,
since a header repeating one path is rejected outright.

The rule this leaves: a staging path and the display path it acts on must build
their diff the same way. Adding detection to one side of that pair is a change to
both.

## One definition, not one per caller

`paired_diff` in `git/src/diff/renames.rs` builds a diff and pairs it, and nothing else
calls `find_similar`, so every surface that shows, counts or lists a diff pairs
renames the same way. The staged side of the file list reads it too. It used to take
the pairs libgit2's own status makes, which stop at `diff.renameLimit` sources and
listed 3,000 staged moves as 4,999 files.

Two companions came out of the same duplication: `commit_diff` and `staged_diff`
hold the "against the first parent, or the empty tree" and "against HEAD, or the
empty tree on an unborn branch" shapes that were previously written out at six
call sites across two modules. Detection lives inside them, so a new caller gets
paired deltas by construction rather than by remembering.

## A change that moves many files is paired in parts

`find_similar` compares every deleted file with every added one, by contents, even
where a file only moved. Above 10,000 comparisons `paired_diff` splits the change as
git does: files with the same contents first, then files that alone on each side carry
a name and are at least 75% alike, then the rest, which it leaves unpaired past
`diff.renameLimit` squared. Each part is a diff of its own, narrowed to its files, and
the parts are merged into one.

Narrowing by path is safe here because the parts are chosen after the whole diff was
read, so both sides of a pair are in the same part.

Running `find_similar` twice on one diff, first for identical files and then for the
rest, looks simpler and breaks. The second run still takes a renamed file as a target,
and where a deleted file is like it, libgit2 1.9.7 fails with "unrecoverable internal
error: 'delta_is_split(tgt)'". `leaves_a_deleted_file_like_a_moved_one_deleted` holds
that case.

The merged diff is not in path order, so a caller that lists it sorts it.

Copy detection stays off, matching git's default: the fixture's copy commit reads
as a plain add in git, delta, difftastic and GitHub alike.

## What the UI shows

One row naming both paths, old path muted, an arrow, then the new path. Tree mode
shortens the old path to its basename, since it already shortens the new one.

`FileDiff.old_path` and `FileStatus.old_path` are `string | null` and required,
not optional. serde sends `None` as JSON `null`, not an absent key: an optional
field let fixtures omit it, and a row that checked only for `undefined` shipped an
arrow pointing out of nothing for every unrenamed file. Required-and-nullable is
what makes that unrepresentable.
