use crate::commands::markdown::DiffRow;
use crate::commands::markdown::legibility::{shows_nothing, visible};
use crate::markup::{MD_TINT_CLASSES, MD_WORD_CLASSES};

/// Whether two rendered fragments show the same visible text. Compares the
/// text with tags stripped and whitespace runs collapsed: a rewrap changes
/// where the line breaks fall inside the html, and HTML collapses those to one
/// space when it displays them, so the reader sees no difference at all.
///
/// Deliberately text-only. A markup-only edit — unbolding a phrase, changing a
/// link target — keeps the same text but renders visibly differently, and must
/// not be called identical: the reader needs its wash to find it.
/// Every changed row the reader cannot recognize as changed, as
/// `(row index, what is wrong)`. Empty means the diff is legible.
///
/// This is the rendered view's acceptance criterion, written as a check. The
/// feature is judged by what a reader sees, and a suite that asserts on fields
/// and HTML fragments can only confirm what its author already expected; it
/// cannot report a block that arrived on screen saying nothing. Every defect
/// this feature has shipped to a reader has been a violation of one of the two
/// rules below.
///
/// **Legibility.** A changed row must carry at least one of: a word mark, a
/// leaf tint, a `renders_identically` declaration, or a before/after pair
/// whose two sides visibly differ. The pair is itself a signal — the reader
/// sees two copies and compares them — which is why a code block or a dense
/// rewrite is legible with no marks at all.
///
/// **Folds keep the change.** A folded copy never empties a block that had
/// content. Hiding unchanged leaves is the point; hiding all of them means the
/// fold could not tell which leaf changed, and the reader is left with an
/// empty container.
///
/// Test-gated: this is the suite's oracle, not a runtime check. The pipeline
/// must satisfy it, never consult it.
#[expect(clippy::too_many_lines, reason = "predates the limit; split on edit")]
pub(super) fn illegible_rows(rows: &[DiffRow]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let DiffRow::Changed {
            before_html,
            after_html,
            merged_html,
            hunk_merged_html,
            has_tints,
            renders_identically,
            ..
        } = row
        else {
            continue;
        };

        // What the inline view actually puts on screen: the merged copy when
        // one exists, otherwise the before/after pair.
        let (shown, is_pair) = merged_html.as_ref().map_or_else(
            || (format!("{before_html}{after_html}"), true),
            |m| (m.to_string(), false),
        );
        // Keyed on the whole opening tag the emission writes, never on the bare
        // class name: a document may contain `md-word-delete` as prose, and an
        // author's own `<del class="md-word-delete">` is sanitized to plain text
        // (a code span escapes its brackets), so only the merge can produce this.
        let marked = MD_WORD_CLASSES
            .iter()
            .any(|c| shown.contains(&format!("class=\"{c}\">")))
            || MD_TINT_CLASSES
                .iter()
                .any(|c| shown.contains(&format!("class=\"{c}\"")));
        // A blank side is not a difference the reader can read: it is the new
        // content missing from the screen. Comparing the two texts alone called
        // that "the sides visibly differ" and passed the row.
        let pair_differs = is_pair
            && visible(before_html) != visible(after_html)
            && !shows_nothing(before_html)
            && !shows_nothing(after_html);

        // An identical-render claim only means something when there IS text
        // that reads the same on both sides. With nothing visible on either,
        // the claim is vacuous and the row shows the reader nothing — the same
        // reasoning the `pair_differs` arm above already applies to a blank
        // side (TRUNK-132).
        let identical_and_visible = *renders_identically && !shows_nothing(after_html);

        // A column with no markup at all is that side of the row missing from
        // the split view, which has nothing else to show. `shows_nothing` is
        // text-only and an image-only block legitimately shows no text, so this
        // asks whether the fragment carries anything. It is reported instead of
        // the legibility arm below, never as well: one defect, one name.
        let empty_column = before_html.trim().is_empty() || after_html.trim().is_empty();
        if empty_column {
            out.push((i, "a split column is empty".to_string()));
        }

        if !empty_column && !marked && !has_tints && !identical_and_visible && !pair_differs {
            out.push((
                i,
                "changed, but carries no mark, no tint, no identical-render \
                 declaration, and no visibly differing before/after pair"
                    .to_string(),
            ));
        }

        // What the SPLIT view puts on screen is the pair, always. It has no
        // merged copy to fall back on. A row the merged copy marks while
        // neither column does sends that reader two washed blocks to compare
        // word by word, legible as changed and unreadable as a change, which is
        // how a whole class of paragraph edits reached the screen.
        //
        // Two rows are exempt. A reflow declares that no rendered word moved, so
        // a mark would point at something the reader cannot see. And a row whose
        // two columns share no word at all was replaced whole rather than
        // edited, so there is nothing inside it to point at and the wash is the
        // right signal.
        let after_words = visible(after_html);
        let columns_share_a_word = visible(before_html).iter().any(|w| after_words.contains(w));
        if !is_pair
            && marks(&shown) > 0
            && marks(before_html) == 0
            && marks(after_html) == 0
            && !renders_identically
            && columns_share_a_word
        {
            out.push((
                i,
                "the split columns carry no mark while the merged copy does".to_string(),
            ));
        }

        if let (Some(folded), Some(full)) = (hunk_merged_html, merged_html.as_ref())
            && shows_nothing(folded)
            && !shows_nothing(full)
        {
            out.push((i, "the fold emptied a block that had content".to_string()));
        }

        // Hiding unchanged leaves is the point of the fold; hiding a leaf the
        // unfolded copy marked is dropping the one thing the reader opened the
        // row to see. Hunk mode is the default view, so a fold that loses the
        // mark shows the reader exactly the unfixed defect. Counted, because a
        // fold legitimately drops the marks of leaves it hides entirely.
        if let (Some(folded), Some(full)) = (hunk_merged_html, merged_html.as_ref())
            && marks(full) > 0
            && marks(folded) == 0
        {
            out.push((
                i,
                "the fold hid every leaf the unfolded copy marked as changed".to_string(),
            ));
        }
    }
    out
}

/// How many change marks a fragment carries: leaf tints and word marks, keyed
/// on the whole opening tag for the reason `illegible_rows` is.
pub(super) fn marks(html: &str) -> usize {
    MD_WORD_CLASSES
        .iter()
        .map(|c| html.matches(&format!("class=\"{c}\">")).count())
        .chain(
            MD_TINT_CLASSES
                .iter()
                .map(|c| html.matches(&format!("class=\"{c}\"")).count()),
        )
        .sum()
}
