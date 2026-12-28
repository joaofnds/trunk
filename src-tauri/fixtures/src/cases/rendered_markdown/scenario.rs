pub(super) const SCENARIO: &str = r"# Rendered markdown diff

Fourteen defects and design cases, one commit pair each. Open a commit,
switch the centre pane to the rendered view (the toggle beside the diff), and
compare against the commit's own message: each says what the rendered view
should show and what would count as wrong.

Start with the working tree. `README.md` is edited and unstaged, which is
the path where the two sides carry different revisions — the case where an
unchanged image used to render struck through and duplicated.

| Look at | Should show | Would be wrong |
|---|---|---|
| Working tree, `README.md` | The caption's words marked; the badge rendered once, unmarked | The badge struck through and a second copy beside it |
| `docs: reword the caption beside the badge` | Same, between two commits | Same |
| `docs: unbold a phrase, formatting only` | The first item as it was above how it is now, both tinted, no del/ins marks | A plain list reading like an unchanged one |
| `docs: unbold one step of twenty` | A folded list; step 9 as it was above how it is now, both tinted | Step 9 hidden, or no mark anywhere |
| `docs: edit one item of a quoted list` | The quoted list folded, changed item marked | All twenty quoted items rendered |
| `docs: append a paragraph to a quoted list` | Both sides on screen | The after side blank |
| `docs: edit one item of a task list` | The added word marked, checkboxes on every item | No mark anywhere, or the item rendered without its checkbox |
| `docs: edit quoted prose and rewrap a paragraph` | Quoted prose word-marked; the rewrap renders as two washed copies under the note 'The source changed, but it renders the same' | A del/ins mark on a rewrapped word, or the note missing so two identical copies say nothing |
| `docs: edit prose inside a raw-HTML block` | The block's source on screen as a code block, the changed line as it was above how it is | An empty tinted block, or an empty one under the note 'The source changed, but it renders the same' |
| `docs: edit a list item far from an unrelated paragraph` | The paragraph hidden in hunk mode, same as source | The paragraph on screen in hunk mode (TRUNK-144, the row-level fix) |
| `docs: edit one item of a list far below a heading` | The heading on screen as context; every filler sentence between it and the list gone | A filler sentence surviving, or the heading itself gone |
| `docs: edit two list items far enough apart to leave a gap between them` | Three visible runs, two separate fold notes | One run, or one note covering both changes |
| `docs: edit one row of a twenty-row table` | The table folds under its header row; its note counts rows and spans both columns of its own | The note beside the row instead of spanning it, or the table unfolded |
| `docs: swap the image on the diagram page` | The image rendered on both sides, in split and in inline | `![alt](badge.png)` in a code box on either side |

The rendered view has an inline (merged) mode and a split mode, and a hunk
(folded) mode and a full-file mode. The fold rows above are about hunk mode,
which is the default; check the fold rows in full-file mode too, where every
item should be present.

## Where preview and source still disagree

Hunk mode's row and leaf folds now measure distance to the nearest changed
source line rather than to a whole changed block's span, which is what
source-mode hunks measure against too. Three disagreements survive that
change (TRUNK-144):

- **A list item longer than the context window.** Source shows a partial
  item — as many of its lines as the window reaches. Preview's smallest unit
  is a leaf, so it shows the item whole. Neither mode is wrong; a leaf cannot
  render half of itself.
- **A rewrap that moves no rendered word.** Source's changed-line set comes
  from the line diff, so a paragraph whose wrapping changed sits inside
  source's context window and source shows the lines around it. Preview
  treats a rewrap as no visible change (the 'The source changed, but it
  renders the same' case above) and shows nothing extra for it. This is by
  design: the rendered view exists to hide exactly this kind of source-only
  churn.
- **A markup-only edit, or a leaf an insertion or deletion anchors between.**
  Preview keeps these leaves even when no source line inside them is within
  the context window of a changed line, because the leaf fold widens its
  keep set for them regardless of distance (`leaves_to_keep` in
  `markdown.rs`). Source has no equivalent leaf concept, so it never widens
  to match; a leaf preview keeps this way can sit further from the change
  than anything source's window would show.

The first two are named in the TRUNK-144 design (doc-60) as the residue of
choosing leaves as preview's unit; closing them would mean rendering partial
leaves, which is a different and larger design. The third follows from the
change rule that keeps a changed leaf legible (`.claude/rules/rendered-markdown.md`
'A fold never hides every mark the unfolded copy carries'), which has no
source-mode counterpart to disagree with.
";
