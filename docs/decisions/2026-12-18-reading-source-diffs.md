# Reading a source diff

## Which lines belong together?

Suppose a patch adds an assignment to `id` above edits to `name` and `email`.
Pairing by position puts the old `name` opposite the new `id`, then the old
`email` opposite the new `name`. Even a similarity check can accept both
pairs if every assignment starts with `const` and reads from `user`.

Leave space opposite the inserted line so the two edits line up with their
counterparts. Preserve source order on each side. [IntelliJ IDEA][idea]
uses blank space to align changes. [VS Code][alignment] aligns lines within
changed regions and discounts incidental word matches. A [VS Code user][offset]
described how similar lines nearby could shift a whole comparison by two rows.

Choose the strongest ordered set of pairs across the replacement. Rank
matches by shared word bytes, then by the proportion they share. A short
insertion can otherwise outrank a longer rename. Cap the score table at
64 KiB and use the linear scan for larger blocks to bound the cost.

## Which part of the line changed?

In `user.name` becoming `user.fullName`, keep the shared `user.` quiet.
On the new `id` line the line tint already says the whole assignment is new.
Reserve the stronger [word highlight](2026-12-18-syntax-on-changed-words.md)
for edits within the code, including a change as small as a single operator.
A new line stays plain even if its closing `;` was there before, since that
matches the end of any statement.

Judge whether an edit is a rewrite by the lines that have a counterpart. New
lines beside an edited one say nothing about how much of that line changed.

Keep quiet whatever a line shares with its counterpart at either end. When
`clock.advance()` becomes `app.clock.advance()`, highlight `app.` alone.

[Zed][zed] highlights words within modified lines. [VS Code][words] takes
separators into account and can extend fragmented edits to word boundaries.
[IntelliJ IDEA][idea] offers multiple levels of detail and warns that
highlighting can make a substantial rewrite harder to read.

## How much context?

Reveal unchanged lines at the gap where the reader needs them. Keep full-file
view available separately. Opening up the space between two hunks must leave
each hunk's staging and discard actions scoped to its original changes.

The arrow above a hunk shows how many lines the next click will reveal,
up to 20. Fetch the full diff on first use and check its revision, lines
and coordinates before reusing its context for other gaps in the same file.
The displayed range grows with the revealed lines. Staging keeps the
original hunk fingerprint and counts line indices from the original start.

[GitHub Desktop][desktop] offers arrows by the line numbers and a separate
whole-file action. [VS Code][alignment] reveals lines from either edge.
[Sublime Merge][sublime] supports dragging or double-clicking an edge.
[One reader][context] asked whether expansion was possible. A visible control makes that
choice easier to find. [Tower][tower] and [Fork][fork] also let readers
adjust the amount of context around changes. Increasing it everywhere
would push the next hunk farther away even when only one gap matters.

## Where am I?

Show the current position among hunks alongside previous and next controls.
Keep the `[` and `]` shortcuts. [Fork 2.33][fork-nav] and [IntelliJ IDEA][idea]
provide navigation buttons. IDEA and [Zed][zed] also provide keyboard
commands. A [VS Code user][jump] found the buttons but had trouble
finding the equivalent command.

Keep line numbers and hunk ranges legible alongside the code. A header's
text alone can be ambiguous. A [GitHub reviewer][scope] saw the same class
declaration above every edit to its methods. [Zed][zed] marks changes in
the gutter, while [GitKraken][kraken] places hunk actions beside the change
they affect. Keep those local cues distinct from navigation through the diff.

Give the line range priority over Git's enclosing function hint. Drop the
hint when expansion moves the start of the hunk. Use the existing gutter
for plus and minus signs so changes are visible without relying on color.
A review thread count takes precedence in that space.

[idea]: https://www.jetbrains.com/help/idea/differences-viewer.html
[alignment]: https://code.visualstudio.com/updates/v1_81
[offset]: https://github.com/microsoft/vscode/issues/113357
[zed]: https://zed.dev/docs/git
[words]: https://code.visualstudio.com/updates/v1_78
[desktop]: https://docs.github.com/en/desktop/making-changes-in-a-branch/committing-and-reviewing-changes-to-your-project-in-github-desktop
[sublime]: https://www.sublimemerge.com/docs/diff_context
[context]: https://forum.sublimetext.com/t/is-it-possible-to-show-more-context-or-the-full-file/40055
[tower]: https://www.git-tower.com/help/guides/working-copy/inspect-changes/windows
[fork]: https://git-fork.com/blog/posts/forkwin-1.18/
[fork-nav]: https://git-fork.com/releasenotes
[jump]: https://github.com/microsoft/vscode/issues/53062
[scope]: https://github.com/orgs/community/discussions/211570
[kraken]: https://help.gitkraken.com/gitkraken-desktop/diff/
