# Syntax on changed words

In a change like `const author`, the keyword, space and variable are three
syntax spans. Rounding each span cuts two notches into what the reader sees
as one edit. Painting them all white hides the distinction between the keyword
and the variable.

## Decision

Inline, split and full-file diffs use a quiet red or green line tint and a
stronger fill for the exact changed range. Each span paints straight to both
edges. Adjacent spans meet even at a space or a dot, and an unchanged character
between two edits keeps its line tint. This needs no extra boxes, padding or
second pass over the text. The merge editor keeps its blue and pink sides and
uses the same syntax treatment on both.

Code uses the v0.80.1 syntax palette. Variables, properties and attributes
share the same cyan, so both names in `dto.author` read as they do outside
the diff. On a changed word, only OKLCH lightness increases. Each role
keeps its hue and chroma. The lightness needed for contrast varies by
role, from 0.94 for comments to 0.99 for strings.

Plain code and visible whitespace on the stronger fill use the
primary diff color. A trailing space takes only one background, so the warning
tint cannot stack on the word. [Rendered Markdown marks](2026-09-05-text-on-a-word-patch-is-the-primary-color.md)
retain their underline or strike and primary text.

An ordinary keyword on an added word has 4.02:1 contrast. Raising its
lightness from 0.742 to 0.96 brings that to 7.83:1.
Weakening the fill until every color passed would bring back
the [missed rename](2026-09-05-text-on-a-word-patch-is-the-primary-color.md).
The trade-off is that colors on changed words are paler than elsewhere.

`mise exec -- just contrast` reads the word colors from the stylesheet. It
requires 7:1 for code on a changed word, 4.5:1 under an active or inactive text
selection and 2:1 between the word and its line. It checks ordinary and selected
diff lines and both taken and untaken merge lines. The 2:1 step is Trunk's
target for finding an edit.

The row's own selection fill lies under the word's, which hides most of it: on a
deleted word in a selected row it leaves 1.21:1 against the word. The word adds
the lighter blue of `--color-selection-word` at 40% on top, in both states of the
window. Both meet the [selection targets](2026-12-10-text-selection-paint.md)
of 1.4:1 active and 1.25:1 inactive on every word background.

## Other clients

- [GitHub Primer](https://primer.style/product/getting-started/react/theme-reference/)
  defines separate syntax, line and word colors. Its dark theme uses stronger
  backgrounds for words than for lines.
- [VS Code](https://code.visualstudio.com/api/references/theme-color#diff-editor-colors)
  separates inserted and removed text backgrounds from line backgrounds and
  keeps them translucent so other decorations remain visible.
- [GitKraken](https://help.gitkraken.com/gitkraken-desktop/diff/) pairs red and
  green lines with word diffing and syntax highlighting across its diff views.
  [Tower](https://www.git-tower.com/release-notes?os=windows&version=15) also
  highlights edits within a line and offers language-specific syntax colors.
- [GitHub Desktop](https://github.com/desktop/desktop/blob/development/app/styles/ui/_diff.scss#L733-L741)
  overrides syntax colors inside changed words. That loses the very information
  we want to keep when reading a replacement.
- [Sublime Merge users](https://forum.sublimetext.com/t/the-color-contrast-in-the-diff-is-too-low-dark-theme/45114)
  reported overlooking short changes such as `64` in the dark theme. This is
  why the word needs to stand apart even when only a number changes.
