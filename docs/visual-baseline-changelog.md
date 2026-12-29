# Visual baselines: accepted changes

Each entry records a deliberate change to the committed captures, and why it was accepted.
Written by `scripts/visual-accept.sh` and `scripts/catalog-accept.sh`; see `docs/visual-regression.md`.

## 2026-09-26

Initial baselines, graph column only, recorded by the TRUNK-100 build from main with the rails drawing. Not yet reviewed by the user.

Changed baselines:

    tests/visual/baselines/graph-lanes__01-behind-only.png
    tests/visual/baselines/graph-lanes__02-local-ahead-no-remote.png
    tests/visual/baselines/graph-lanes__03-detached-old.png
    tests/visual/baselines/graph-lanes__04-tiebreak-upstream-vs-topic.png
    tests/visual/baselines/graph-lanes__05-diverged.png
    tests/visual/baselines/graph-lanes__06-tag-only-chain.png
    tests/visual/baselines/graph-lanes__07-tag-on-unpulled.png
    tests/visual/baselines/graph-lanes__08-stash-on-tip-behind.png
    tests/visual/baselines/graph-lanes__09-branch-point-below-head.png
    tests/visual/baselines/graph-lanes__10-two-remotes.png
    tests/visual/baselines/graph-lanes__11-merge-in-head-chain.png
    tests/visual/baselines/graph-lanes__12-author-vs-committer.png
    tests/visual/baselines/graph-lanes__13-tall-linear.png
    tests/visual/baselines/graph-merges__01-octopus-merge.png
    tests/visual/baselines/graph-merges__02-criss-cross.png
    tests/visual/baselines/graph-merges__03-merge-of-merges.png
    tests/visual/baselines/graph-merges__04-three-topics.png
    tests/visual/baselines/graph-merges__05-sequential-merges.png
    tests/visual/baselines/graph-merges__06-merge-second-parent-newer.png
    tests/visual/baselines/graph-merges__07-fork-sibling-older.png
    tests/visual/baselines/graph-merges__08-fork-sibling-newer.png
    tests/visual/baselines/graph-merges__09-column-saturation.png
    tests/visual/baselines/graph-merges__09-column-saturation__graph-56px.png
    tests/visual/baselines/graph-merges__10-merge-parent-left.png
    tests/visual/baselines/graph-merges__11-fork-in-left.png
    tests/visual/baselines/graph-merges__12-pagination-boundary.png
    tests/visual/baselines/graph-merges__13-freed-column-left.png
    tests/visual/baselines/graph-merges__14-spiral-right-before-left.png

## 2026-09-26

The capture now starts below the column header, whose label GitHub's macOS runner antialiases up to 36 levels away from this Mac (CI run 36204042756). Each new baseline is the old one without its top 28 rows, pixel for pixel, so no drawing changed. Recorded by the TRUNK-100 build without an acceptance direction from the user.

Changed baselines:

    tests/visual/baselines/graph-lanes__01-behind-only.png
    tests/visual/baselines/graph-lanes__02-local-ahead-no-remote.png
    tests/visual/baselines/graph-lanes__03-detached-old.png
    tests/visual/baselines/graph-lanes__04-tiebreak-upstream-vs-topic.png
    tests/visual/baselines/graph-lanes__05-diverged.png
    tests/visual/baselines/graph-lanes__06-tag-only-chain.png
    tests/visual/baselines/graph-lanes__07-tag-on-unpulled.png
    tests/visual/baselines/graph-lanes__08-stash-on-tip-behind.png
    tests/visual/baselines/graph-lanes__09-branch-point-below-head.png
    tests/visual/baselines/graph-lanes__10-two-remotes.png
    tests/visual/baselines/graph-lanes__11-merge-in-head-chain.png
    tests/visual/baselines/graph-lanes__12-author-vs-committer.png
    tests/visual/baselines/graph-lanes__13-tall-linear.png
    tests/visual/baselines/graph-merges__01-octopus-merge.png
    tests/visual/baselines/graph-merges__02-criss-cross.png
    tests/visual/baselines/graph-merges__03-merge-of-merges.png
    tests/visual/baselines/graph-merges__04-three-topics.png
    tests/visual/baselines/graph-merges__05-sequential-merges.png
    tests/visual/baselines/graph-merges__06-merge-second-parent-newer.png
    tests/visual/baselines/graph-merges__07-fork-sibling-older.png
    tests/visual/baselines/graph-merges__08-fork-sibling-newer.png
    tests/visual/baselines/graph-merges__09-column-saturation.png
    tests/visual/baselines/graph-merges__09-column-saturation__graph-56px.png
    tests/visual/baselines/graph-merges__10-merge-parent-left.png
    tests/visual/baselines/graph-merges__11-fork-in-left.png
    tests/visual/baselines/graph-merges__12-pagination-boundary.png
    tests/visual/baselines/graph-merges__13-freed-column-left.png
    tests/visual/baselines/graph-merges__14-spiral-right-before-left.png

## 2026-09-26

Captures now span the commit rows alone, in a window 1000 px tall, so a capture's height follows its repository rather than the chrome around the list or the window. Each new capture equals its old baseline over its rows, the part cut away was background, and 13-tall-linear gains the four rows the 800 px window cut off. Accepted at João's direction on 2026-09-26 (TRUNK-100).

Changed baselines:

    tests/visual/baselines/graph-lanes__01-behind-only.png
    tests/visual/baselines/graph-lanes__02-local-ahead-no-remote.png
    tests/visual/baselines/graph-lanes__03-detached-old.png
    tests/visual/baselines/graph-lanes__04-tiebreak-upstream-vs-topic.png
    tests/visual/baselines/graph-lanes__05-diverged.png
    tests/visual/baselines/graph-lanes__06-tag-only-chain.png
    tests/visual/baselines/graph-lanes__07-tag-on-unpulled.png
    tests/visual/baselines/graph-lanes__08-stash-on-tip-behind.png
    tests/visual/baselines/graph-lanes__09-branch-point-below-head.png
    tests/visual/baselines/graph-lanes__10-two-remotes.png
    tests/visual/baselines/graph-lanes__11-merge-in-head-chain.png
    tests/visual/baselines/graph-lanes__12-author-vs-committer.png
    tests/visual/baselines/graph-lanes__13-tall-linear.png
    tests/visual/baselines/graph-merges__01-octopus-merge.png
    tests/visual/baselines/graph-merges__02-criss-cross.png
    tests/visual/baselines/graph-merges__03-merge-of-merges.png
    tests/visual/baselines/graph-merges__04-three-topics.png
    tests/visual/baselines/graph-merges__05-sequential-merges.png
    tests/visual/baselines/graph-merges__06-merge-second-parent-newer.png
    tests/visual/baselines/graph-merges__07-fork-sibling-older.png
    tests/visual/baselines/graph-merges__08-fork-sibling-newer.png
    tests/visual/baselines/graph-merges__09-column-saturation.png
    tests/visual/baselines/graph-merges__09-column-saturation__graph-56px.png
    tests/visual/baselines/graph-merges__10-merge-parent-left.png
    tests/visual/baselines/graph-merges__11-fork-in-left.png
    tests/visual/baselines/graph-merges__12-pagination-boundary.png
    tests/visual/baselines/graph-merges__13-freed-column-left.png
    tests/visual/baselines/graph-merges__14-spiral-right-before-left.png

## 2026-09-26

New captures of the 21 stash-lanes repositories, the kitchen-sink repository, and 09-column-saturation at 56 px panned 20 px, so a paint break in stash placement beside the WIP row, the WIP marker or a panned graph column fails the suite. Each image equals the candidate João looked at in the TRUNK-289 contact sheet. The 28 existing baselines are unchanged. Accepted at João's direction on 2026-09-27 (TRUNK-289).

Changed baselines:

    tests/visual/baselines/graph-merges__09-column-saturation__graph-56px__panned-20px.png
    tests/visual/baselines/kitchen-sink.png
    tests/visual/baselines/stash-lanes__01-clean-inline.png
    tests/visual/baselines/stash-lanes__02-dirty-tracked.png
    tests/visual/baselines/stash-lanes__03-dirty-untracked.png
    tests/visual/baselines/stash-lanes__04-dirty-staged.png
    tests/visual/baselines/stash-lanes__05-dirty-conflicted.png
    tests/visual/baselines/stash-lanes__06-ignored-stays-inline.png
    tests/visual/baselines/stash-lanes__07-multi-stash-clean.png
    tests/visual/baselines/stash-lanes__08-multi-stash-dirty.png
    tests/visual/baselines/stash-lanes__09-topic-above-parent.png
    tests/visual/baselines/stash-lanes__10-topic-below-parent.png
    tests/visual/baselines/stash-lanes__11-stash-parent-mid-chain.png
    tests/visual/baselines/stash-lanes__12-orphan-stash.png
    tests/visual/baselines/stash-lanes__13-detached-head.png
    tests/visual/baselines/stash-lanes__14-merge-tip.png
    tests/visual/baselines/stash-lanes__15-backdated-stash.png
    tests/visual/baselines/stash-lanes__16-bare-repo.git.png
    tests/visual/baselines/stash-lanes__17-no-stash-dirty.png
    tests/visual/baselines/stash-lanes__18-many-files.png
    tests/visual/baselines/stash-lanes__19-two-backdated.png
    tests/visual/baselines/stash-lanes__20-stash-on-stash.png
    tests/visual/baselines/stash-lanes__21-tagged-stash.png

## 2026-09-27

TRUNK-293: WIP ring drawn as one arc per dash

Changed baselines:

    tests/visual/baselines/kitchen-sink.png
    tests/visual/baselines/stash-lanes__02-dirty-tracked.png
    tests/visual/baselines/stash-lanes__03-dirty-untracked.png
    tests/visual/baselines/stash-lanes__04-dirty-staged.png
    tests/visual/baselines/stash-lanes__05-dirty-conflicted.png
    tests/visual/baselines/stash-lanes__08-multi-stash-dirty.png
    tests/visual/baselines/stash-lanes__17-no-stash-dirty.png
    tests/visual/baselines/stash-lanes__18-many-files.png

## 2026-09-27

TRUNK-291: every stash stops its rails at the square's edge, so a stash with a stash on top shows no rail inside it

Changed baselines:

    tests/visual/baselines/stash-lanes__20-stash-on-stash.png

## 2026-09-28

WIP ring: a whole number of equal dashes and gaps goes round the ring, so the last dash no longer runs on into the first as one double-length dash. Only the WIP marker's pixels change, in the eight captures holding a WIP row. Accepted at João's direction on 2026-09-28.

Changed baselines:

    tests/visual/baselines/kitchen-sink.png
    tests/visual/baselines/stash-lanes__02-dirty-tracked.png
    tests/visual/baselines/stash-lanes__03-dirty-untracked.png
    tests/visual/baselines/stash-lanes__04-dirty-staged.png
    tests/visual/baselines/stash-lanes__05-dirty-conflicted.png
    tests/visual/baselines/stash-lanes__08-multi-stash-dirty.png
    tests/visual/baselines/stash-lanes__17-no-stash-dirty.png
    tests/visual/baselines/stash-lanes__18-many-files.png

## 2026-10-03

first catalog baseline: the design catalog draws the tokens and the Button, LinkButton and ButtonGroup primitives, text masked

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-10-03

RowAction primitive added to the catalog: five tones at the target and compact sizes, drawn below LinkButton so nothing above moves

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-10-03

ListOption primitive added to the catalog: a files listbox, a stacked repository list and a pull menu, drawn below RowAction so nothing above moves

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-10-03

Chip primitive added to the catalog, drawn below ListOption; its four color tokens appear as swatches in the color grid, which grew one row and moved everything below it 32px

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-10-03

Tab and TabStrip primitives added to the catalog, drawn below Chip as the commit form's Commit, Amend and Stash strip with Amend selected; a dozen antialiased pixels on the first Chip pill's curve and two single pixels on a Button corner also move, and an empty box of the same height in place of the strip moves the same pixels, so they follow the capture height rather than the new primitive

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-10-03

ToastCard primitive added to the catalog, drawn below Tab as a neutral and a danger card in a column that shrinks to its widest card; the same antialiased pixels on the first Chip pill's curve and one pixel above it move with the capture height, as the Tab entry records

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-10-03

Button gains a 16px icon-only xs size for the tab close, drawn after the md icon in each Button row, so the disabled and pressed buttons that follow it in every row move 32px right; nothing outside the Button rows moves

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-10-05

TRUNK-307: catalog sections for Row, the framed Tab, GutterGrip, HitArea and Splitter

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-10-06

catalog: add the anchored Dialog

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-10-06

catalog shows Chip's new label variant

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-10-06

catalog shows a long and a short truncating chip in a narrow row

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-10-07

catalog shows the review UI's new primitives: xs buttons, destructive row action, entry row, lane chip, Radio, Tag and Keycap

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-10-08

the catalog shows a button group at each size, xs to lg, now that a group stands at the height of its buttons

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-10-08

review panel port: the Badge primitive for a short id or count, and the 24px base button size

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-11-10

Splitter section shows the new column-leading handle, the one over a column's leading edge

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-11-10

Column handles draw a short tick centred in the gutter, full height only under the pointer (option B, chosen by the user)

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-11-10

Every column of the commit list keeps one 8px inset in its header and rows, and ref pills start at that inset, so the lanes and pills move right to sit under their header labels (approved by the user)

Changed baselines:

    tests/visual/baselines/graph-lanes__01-behind-only.png
    tests/visual/baselines/graph-lanes__02-local-ahead-no-remote.png
    tests/visual/baselines/graph-lanes__03-detached-old.png
    tests/visual/baselines/graph-lanes__04-tiebreak-upstream-vs-topic.png
    tests/visual/baselines/graph-lanes__05-diverged.png
    tests/visual/baselines/graph-lanes__06-tag-only-chain.png
    tests/visual/baselines/graph-lanes__07-tag-on-unpulled.png
    tests/visual/baselines/graph-lanes__08-stash-on-tip-behind.png
    tests/visual/baselines/graph-lanes__09-branch-point-below-head.png
    tests/visual/baselines/graph-lanes__10-two-remotes.png
    tests/visual/baselines/graph-lanes__11-merge-in-head-chain.png
    tests/visual/baselines/graph-lanes__12-author-vs-committer.png
    tests/visual/baselines/graph-lanes__13-tall-linear.png
    tests/visual/baselines/graph-merges__01-octopus-merge.png
    tests/visual/baselines/graph-merges__02-criss-cross.png
    tests/visual/baselines/graph-merges__03-merge-of-merges.png
    tests/visual/baselines/graph-merges__04-three-topics.png
    tests/visual/baselines/graph-merges__05-sequential-merges.png
    tests/visual/baselines/graph-merges__06-merge-second-parent-newer.png
    tests/visual/baselines/graph-merges__07-fork-sibling-older.png
    tests/visual/baselines/graph-merges__08-fork-sibling-newer.png
    tests/visual/baselines/graph-merges__09-column-saturation__graph-56px__panned-20px.png
    tests/visual/baselines/graph-merges__09-column-saturation__graph-56px.png
    tests/visual/baselines/graph-merges__09-column-saturation.png
    tests/visual/baselines/graph-merges__10-merge-parent-left.png
    tests/visual/baselines/graph-merges__11-fork-in-left.png
    tests/visual/baselines/graph-merges__12-pagination-boundary.png
    tests/visual/baselines/graph-merges__13-freed-column-left.png
    tests/visual/baselines/graph-merges__14-spiral-right-before-left.png
    tests/visual/baselines/kitchen-sink.png
    tests/visual/baselines/stash-lanes__01-clean-inline.png
    tests/visual/baselines/stash-lanes__02-dirty-tracked.png
    tests/visual/baselines/stash-lanes__03-dirty-untracked.png
    tests/visual/baselines/stash-lanes__04-dirty-staged.png
    tests/visual/baselines/stash-lanes__05-dirty-conflicted.png
    tests/visual/baselines/stash-lanes__06-ignored-stays-inline.png
    tests/visual/baselines/stash-lanes__07-multi-stash-clean.png
    tests/visual/baselines/stash-lanes__08-multi-stash-dirty.png
    tests/visual/baselines/stash-lanes__09-topic-above-parent.png
    tests/visual/baselines/stash-lanes__10-topic-below-parent.png
    tests/visual/baselines/stash-lanes__11-stash-parent-mid-chain.png
    tests/visual/baselines/stash-lanes__12-orphan-stash.png
    tests/visual/baselines/stash-lanes__13-detached-head.png
    tests/visual/baselines/stash-lanes__14-merge-tip.png
    tests/visual/baselines/stash-lanes__15-backdated-stash.png
    tests/visual/baselines/stash-lanes__16-bare-repo.git.png
    tests/visual/baselines/stash-lanes__17-no-stash-dirty.png
    tests/visual/baselines/stash-lanes__18-many-files.png
    tests/visual/baselines/stash-lanes__19-two-backdated.png
    tests/visual/baselines/stash-lanes__20-stash-on-stash.png
    tests/visual/baselines/stash-lanes__21-tagged-stash.png

## 2026-11-17

the uncommitted-changes row shows selected while the staging panel shows it (TRUNK-455)

Changed baselines:

    tests/visual/baselines/kitchen-sink.png
    tests/visual/baselines/stash-lanes__02-dirty-tracked.png
    tests/visual/baselines/stash-lanes__03-dirty-untracked.png
    tests/visual/baselines/stash-lanes__04-dirty-staged.png
    tests/visual/baselines/stash-lanes__05-dirty-conflicted.png
    tests/visual/baselines/stash-lanes__08-multi-stash-dirty.png
    tests/visual/baselines/stash-lanes__17-no-stash-dirty.png
    tests/visual/baselines/stash-lanes__18-many-files.png

## 2026-11-19

staging panel footers at the detail pane's 200px floor, at João's direction 2026-11-19 (TRUNK-362)

Changed baselines:

    tests/visual/baselines/staging-footer__merge__detail-200px.png
    tests/visual/baselines/staging-footer__rebase__detail-200px.png

## 2026-11-22

The approved amber Unstage action adds a warning-tone row to the component catalog.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-11-23

Show the four merge conflict line and word highlight swatches in the design catalog

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-11-25

the framed tab is compact at the user's direction (2026-11-25): less left padding and a smaller gap before the close, so the catalog's framed tab row is narrower

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-11-28

pressed toggles draw the soft accent tint instead of solid accent, at João's direction 2026-11-28 that every pressed toggle use the chosen style

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-11-28

the merge editor's incoming side takes the graph's pink lane through its own tokens, and Button gains the incoming variant for actions that take that side, at João's direction 2026-11-28

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-11-28

StatusPill joins the catalog for the merge editor's per-side conflict status, a label chip can truncate, and the color grid gains the four faint swatches for a conflict line nothing has taken yet, at João's direction 2026-11-28

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-05

the catalog gains its TextField, TextArea and Settings sections, the color grid takes the four roles the settings restyle added (surface-group, border-control, field-border, accent-deep), the sample dialog draws no focus ring while it holds the focus itself, and three chip arrows anti-alias differently from the taller page alone (with the new sections removed the chip row matches the old baseline within tolerance), at João's direction 2026-12-05

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-06

Hover, selection and pressed draw in neutral greys with the accent kept off them; strip tabs are segmented; disabled controls grey instead of fading; busy buttons keep full color; the toast is raised; icons follow the 12/14/16 scale; no one-edge state bars. Accepted by João 2026-12-06.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-06

Read-only TextField sample joins the field samples; new Progress, folds and popovers section; the pull menu sample is drawn with the shared Popover. Accepted by João 2026-12-06.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-06

The Progress, folds and popovers section gains a sample of Popover's bar variant, the floating bar's look. Accepted by João 2026-12-06.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-07

StatusDot gains the fault tone (bg-danger) for a machine that needs a change, accepted by João 2026-12-07 (TRUNK-546.4)

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-07

the swatch and folded group chip samples added to the catalog

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-07

The catalog gains a hollow lane chip sample, the look of a closed tab group (docs/decisions/2026-12-07-a-closed-tab-group-keeps-its-place-in-the-strip.md). João accepted the new baseline.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-08

Quiet the Commit / Amend / Stash selector with a darker track and a lighter selected fill.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-10

Two selection color roles, --color-selection and --color-selection-inactive, join the swatch grid after --color-selected-lines and move every later swatch two places (docs/decisions/2026-12-10-text-selection-paint.md)

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-16

The Tag primitive is gone, since nothing outside the catalog drew it. The capture loses its section and is otherwise identical.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-16

Five syntax colors (constant, operator, tag, regex, escape) are gone, since the highlighter never emits their classes and the markdown sanitizer strips them. The swatch grid loses those five cells and is otherwise identical.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-16

Three unused color tokens are gone (the two selected diff line tints and the strong danger fill), and the deleted-word tint rises from 35% to 36% so it stands apart from a selected deleted line. The swatch grid loses three cells and one cell is a shade darker.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-18

The catalog now shows the revised diff tints, lighter syntax colors for changed words and a stronger text selection over those words. The eleven new swatches add two rows.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-18

Softer red and green backgrounds keep the edits clear while blue keywords, warm strings, green numbers and gold functions remain distinct on changed words.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-18

Restore the v0.80.1 syntax palette and raise only lightness on changed words so their hue and chroma stay consistent with surrounding code.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

The comparison now holds fills and straight lines exactly, so pictures that had drifted within 24 levels are brought to what the app already draws: a selected graph row in the accent tint, a disabled button and a field nobody can type in on the muted fill, and a filled chip one step brighter.

Changed baselines:

    tests/visual/baselines/catalog.png
    tests/visual/baselines/kitchen-sink.png
    tests/visual/baselines/staging-footer__merge__detail-200px.png
    tests/visual/baselines/staging-footer__rebase__detail-200px.png
    tests/visual/baselines/stash-lanes__02-dirty-tracked.png
    tests/visual/baselines/stash-lanes__03-dirty-untracked.png
    tests/visual/baselines/stash-lanes__04-dirty-staged.png
    tests/visual/baselines/stash-lanes__05-dirty-conflicted.png
    tests/visual/baselines/stash-lanes__08-multi-stash-dirty.png
    tests/visual/baselines/stash-lanes__17-no-stash-dirty.png
    tests/visual/baselines/stash-lanes__18-many-files.png

## 2026-12-27

An icon in a button or a row action is drawn at 14 pixels, set by the control

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

The catalog gains the "Show more" link the commit message and the comment excerpts share

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

The catalog gains the Cancel and main action pair every dialog, banner and bar shares

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

The catalog's sample buttons read Disabled, Pressed, Busy and All Threads, in the title case every button now takes.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

The catalog gains the banner the operation under way and a failed push share

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

The catalog gains the hunk header's color, which the terminal app now shares, and the swatches after it move along by one

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

The checked-out branch's label is drawn at weight 600, so its column is narrower where that label is the widest, and the lanes beside it start at another fraction of a pixel.

Changed baselines:

    tests/visual/baselines/graph-merges__02-criss-cross.png
    tests/visual/baselines/stash-lanes__09-topic-above-parent.png
    tests/visual/baselines/stash-lanes__10-topic-below-parent.png

## 2026-12-27

The two badge-warning colors are gone from the swatches, since the rebase conflict notice that alone read them is a Banner now. The swatches after them move up two places.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

the catalog shows an action on a divider row, padded from its end as on a band

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

PaletteField takes a control at either end, inside the rule that runs under it

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

StatusDot takes the spinner's 12px in every tone

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

each filled and tinted button gained a hover and a pressed color, so the token list has eleven more swatches and a row more

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

The row section gains an entry whose action stands on the line of its detail, as a file's history draws its rows

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

The Chip section gains the warning tone, which stands where a branch's name would be while HEAD is on no branch.

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

Banner gains a neutral tone, drawn under the info one, for what a pane leaves out because the user asked it to, such as the whitespace changes a diff hides

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-27

a two-line row sets its first line level with the button after it, so the row loses the 8px that had pushed them apart

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-28

the resize grip of a text box is drawn light on the dark page, since the page now says it is dark

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-28

The seams of joined buttons keep the group's border color whatever a button's own tone, and the catalog shows a group of toned buttons

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-28

A toast is marked by a check or an alert glyph, keeps the text color, and a failure shows the glyph that takes it down

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-28

the catalog gains the bar that heads a pane, over its words or a mark, raised, and wrapped where it has no room

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-28

Add the KeyLegend section, one list of keyboard shortcuts for every view that names its keys

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-28

a text field whose value is refused draws its frame in the danger color

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-28

a refused field shows the reason beneath it

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-28

the catalog gains the swatches of the regular expression and escape colors, plain and on a changed word

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-28

ToastCard shows a card that names what its notice comes from, so everything under it stands 57 pixels lower

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-28

A busy button keeps its width and shows the spinner in its label's place

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-28

Row shows a busy row, which keeps its action in place, so the lists under it stand 32 pixels lower

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-28

add a held button to each variant's row, drawn as it is once other work has taken half a second, in a disabled button's grey

Changed baselines:

    tests/visual/baselines/catalog.png

## 2026-12-28

The commit HEAD is on carries a HEAD label while no branch is checked out. HEAD's row gains the label's connector, or draws the branch's one thicker where HEAD shares its commit. The label also changes the ref column's width, so the graph starts at another fraction of a pixel and the edges of its rails are smoothed differently. Accepted by João on 2026-12-28 from before and after pictures.

Changed baselines:

    tests/visual/baselines/graph-lanes__03-detached-old.png
    tests/visual/baselines/graph-lanes__12-author-vs-committer.png
    tests/visual/baselines/stash-lanes__13-detached-head.png

## 2026-12-29

A name with hyphens is measured in the parts WebKit lays out, so its label asks for the width it is drawn at. That widens the ref column by a fraction of a pixel, so the graph starts at another fraction and the edges of its rails and dots are smoothed differently. Accepted by João on 2026-12-29 from before and after pictures.

Changed baselines:

    tests/visual/baselines/graph-merges__04-three-topics.png
    tests/visual/baselines/graph-merges__05-sequential-merges.png
    tests/visual/baselines/graph-merges__09-column-saturation__graph-56px__panned-20px.png
    tests/visual/baselines/graph-merges__09-column-saturation__graph-56px.png
    tests/visual/baselines/graph-merges__09-column-saturation.png
