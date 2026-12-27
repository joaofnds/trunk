# Blame answers the line the reader is on

A diff shows no authors until the reader asks. Resting the pointer on a line of code,
or clicking it, shows who last changed it in a muted credit at the right edge of that
line. Clicking the credit adds a blame column beside the line numbers, and asking for
a line's history opens it next to the diff without leaving it. João chose this on
2026-12-18 from prototypes of several layouts, after rejecting a version that tinted
lines by age. On the same day João asked for the credit to follow the pointer without
a click.

## Reading a line

The pointer moving onto a line of code, a completed primary click on code with
nothing selected, or moving to a line with the keyboard makes it the current line.
The credit follows the pointer from line to line with no wait. Until 2026-12-22 the
pointer had to rest on a line first, for 300 ms and later 100 ms, which João found a
huge delay. Zed likewise waits 0 ms by default for the blame it shows inline.

The file open in the diff is blamed as its diff opens, both versions of it, so the
first line pointed at answers from memory too. Where the diff shows several files,
each is blamed at the first line pointed at in it. A file the reader leaves before its
blame starts is never blamed, one blame runs at a time, and the line the reader is on
goes first. The blame column and the credit share what they read.

A move with a button held changes nothing, so selecting text never starts a blame. The
code scrolling under a pointer that stays put, the context menu, the line-number grip
and a Find result do not change the current line either. The credit stays on its line
after the pointer leaves the code, and a screen reader hears the credit of a line
clicked or reached with the keys, never of one the pointer only moved onto.

The current line gets one credit, the author's name and the relative author date, in
space the line already has at the right edge. Its exact local time with offset, the
commit's SHA and subject, and the path and line the text came from show on hover and
focus. The credit never widens the scrollable area, changes a row's height or covers
the line's text. Where the line leaves no room, no credit shows, a screen reader
still hears it, and the blame column names the author. The toolbar drew it in that
case until 2026-12-22, when it was cut so a long line no longer changes the toolbar.

A setting turns the credit off, and then no blame runs at all. Blaming a file or a
selection on purpose stays available.

## Which version a line belongs to

A removed line is credited in the version before the change, at the first parent and
the old path. An added line is credited in the selected commit at the new path. An
unchanged line in the unified layout is credited after the change, and in the split
layout it follows the side the reader clicked. The blame column between the split halves
credits it once, after the change. A comparison blames its own base and
target, which need not be parent and child. A root commit's removed side and an
absent file have no earlier version, so nothing is credited there.

## Scanning and investigating

Clicking the credit adds a blame column beside the line numbers, which groups
adjacent lines changed by the same commit and repeats the credit at the top after a
scroll. It leaves the change rail, word highlights, syntax colors and comment markers
as they are, and it colors nothing by age. Closing it removes every mark. The
column is one choice for every diff, so it stays open from file to file and in the
versions a history opens until the reader closes it (João, 2026-12-22). Until then the
next file opened without it.

Each author's initials sit in a disc of their own color, and resting the pointer on one
lights every line that person wrote in the file and shows their name at once, since the
split layout has room for the disc alone. João chose this on 2026-12-22 over
tinting each author's lines and over coloring the names, because discs tell people apart
and leave the code around them quiet. The initials say who it is where the colors look
alike.

In the split layout the column is a narrow one between the halves. An unchanged line
shows one disc and its age, and a changed one the old text's author, then the new
text's. João chose it the same day over a column in each half. Until then one wide column
credited one half and jumped to the other when the reader clicked a line there, which
shifted the code under the pointer.

A line's history, and later a range's or a selected piece of text's, opens in the
right pane where commit details show. It opens below the code instead when the right
pane is too narrow or holds work in progress, such as a draft comment, staging
controls or a conflict being resolved. The reader returns to the same diff, scroll
position and selection in one action.

## Revisions the repository asks blame to skip

Blame applies the files of revisions to ignore that the user's Git configuration
names, and a `.git-blame-ignore-revs` file at the root whether or not a configuration
names it. It marks each line whose credit passed over an ignored commit, so the reader
can still see that a later commit touched the text. No menu turns the lists on or off.
Where git cannot read one, the reader can blame without them until the next launch.

An open diff credits its lines again once a list, the mailmap or the configuration that
names them changes, without the reader asking. Each write to the repository compares what
decides a blame with what it was, and only a difference reads the blame again, so a build
or an edit elsewhere leaves the names where they are. A list or a configuration outside
the repository is noticed at the next write inside it.

Git itself reads the root file only when configured to, so a plain `git blame` in the
user's terminal can name the commit that reformatted a line where Trunk names the one
before it. Until 2026-12-22 the root file was offered in the blame options and applied
only once turned on, to avoid that difference. João chose to apply it unasked and cut
the choices, since a reader who has never heard of the file would never find the menu,
and the repository's own maintainers wrote it to be applied. GitHub does the same, and
14 of 25 well-known repositories checked on 2026-12-22 keep one, Django, React, Rust,
LLVM, Chromium and VS Code among them.

## What the established clients do

Checked on 2026-12-18:

- Zed shows blame for the current line inline, with a setting to delay it or turn it
  off (https://zed.dev/docs/git). Its users report that the inline credit forms a
  solid block of text on short lines between long ones
  (https://github.com/zed-industries/zed/issues/10555), adds horizontal scrolling
  with soft wrap (https://github.com/zed-industries/zed/issues/24752), and is hidden
  past the edge on long lines
  (https://github.com/zed-industries/zed/issues/18702). Zed follows the editor's
  caret, which Trunk's read-only diff does not have, so the pointer and a click set
  the line here. Zed's inline blame waits `inline_blame.delay_ms` after the caret
  stops, 0 by default, and its hover popover waits `hover_popover_delay`, 300 by
  default (https://github.com/zed-industries/zed/blob/main/assets/settings/default.json,
  checked 2026-12-18).
- GitLens can show its current-line hover anywhere on the line rather than only over
  the annotation, through `gitlens.hovers.currentLine.over`
  (https://help.gitkraken.com/gitlens/gitlens-settings/).
- VS Code added blame as editor decorations and a status bar item that the user
  enables in settings, with commit details on hover
  (https://code.visualstudio.com/updates/v1_96). Its hover waits `editor.hover.delay`,
  300 ms by default
  (https://github.com/microsoft/vscode/blob/main/src/vs/editor/common/config/editorOptions.ts,
  checked 2026-12-18).
- JetBrains IDEs annotate with blame from the gutter's context menu, in the editor and
  in the diff viewer, close the annotations from the same menu, and offer the previous
  revision's annotation and the history of a selection or the current line
  (https://www.jetbrains.com/help/idea/investigate-changes.html).
- Tower opens blame from a file's context menu, shows the commit behind a line from
  the right column, and switches revisions from a navigation bar
  (https://www.git-tower.com/help/guides/commit-history/blame/mac).
- GitHub's web blame steps to the blame before a change and applies a root
  `.git-blame-ignore-revs` with a banner saying so
  (https://docs.github.com/en/repositories/working-with-files/using-files/viewing-and-understanding-files).
- A Sublime Merge user found a line's history only by blaming the line, then finding
  that commit in the file's history (https://forum.sublimetext.com/t/feature-request-line-history/39746),
  so a credit here leads straight to the line's history.
- Fork users reported that Fork ignored a configured `blame.ignoreRevsFile`
  (https://github.com/fork-dev/TrackerWin/issues/1104).
