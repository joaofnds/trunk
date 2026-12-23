//! Marking the words that changed inside one block of rendered HTML.
//!
//! Every fragment here is unsanitized, and the caller sanitizes what it ships.

mod asset_rev;
mod runs;
mod units;
mod writer;

pub(super) use asset_rev::strip_asset_rev;
#[cfg(test)]
pub(super) use writer::is_balanced;

use super::tokens::{Token, tag_name, tokenize};
use runs::{Run, runs};
use units::{Unit, units};
use writer::{Mark, Writer};

/// Past either size a word diff costs more than it shows, and the open file is
/// rendered again on every save.
const MAX_BYTES: usize = 20_000;
const MAX_TOKENS: usize = 2_000;

/// The share of words past which an edit is a rewrite, and marking its words is
/// noise. A fraction, so comparing it is exact.
const MAX_CHANGED_SHARE: (usize, usize) = (1, 2);

/// Merge two versions of a block into one copy, its removed words in
/// `<del class="md-word-delete">` and its added ones in `<ins class="md-word-add">`.
///
/// `None` when a guard refuses the pair or the merge would mark nothing. A copy
/// with no mark would claim a change it does not show, where the before/after pair
/// at least gives the reader two copies to compare.
pub(super) fn html_token_merge(before: &str, after: &str) -> Option<String> {
    let merge = Merge::of(before, after)?;
    let mut writer = Writer::default();
    let mut preformatted = false;

    for run in &merge.runs {
        let (before, after) = (
            &merge.before[run.before.clone()],
            &merge.after[run.after.clone()],
        );
        if !run.rewritten {
            writer.copy(after);
            preformatted = ends_preformatted(after, preformatted);
            continue;
        }

        writer.mark(before, Mark::Deleted);
        preformatted = ends_preformatted(before, preformatted);
        // The space keeps struck text from running into the text beside it. Inside
        // `<pre>` it would show as part of the code.
        if !preformatted && !before.iter().all(Unit::is_blank) && !after.iter().all(Unit::is_blank)
        {
            writer.space();
        }
        writer.mark(after, Mark::Added);
        preformatted = ends_preformatted(after, preformatted);
    }

    writer
        .finish()
        .and_then(|(html, marked)| marked.then_some(html))
}

/// Mark two versions of a block side by side: what left on the before copy, what
/// arrived on the after one.
///
/// `None` when a guard refuses the pair, or when neither copy would be marked,
/// which would hide that anything changed.
pub(super) fn leaf_word_merge(before: &str, after: &str) -> Option<(String, String)> {
    let merge = Merge::of(before, after)?;
    let (before, before_marked) = merge.side(&merge.before, |run| &run.before, Mark::Deleted)?;
    let (after, after_marked) = merge.side(&merge.after, |run| &run.after, Mark::Added)?;

    (before_marked || after_marked).then_some((before, after))
}

struct Merge {
    before: Vec<Unit>,
    after: Vec<Unit>,
    runs: Vec<Run>,
}

impl Merge {
    fn of(before: &str, after: &str) -> Option<Self> {
        if before.len() > MAX_BYTES || after.len() > MAX_BYTES {
            return None;
        }

        let (before, after) = (tokenize(before), tokenize(after));
        if before.len() > MAX_TOKENS || after.len() > MAX_TOKENS || is_rewrite(&before, &after) {
            return None;
        }

        let (before, after) = (units(&before)?, units(&after)?);

        Some(Self {
            runs: runs(&before, &after),
            before,
            after,
        })
    }

    fn side(
        &self,
        units: &[Unit],
        range: impl Fn(&Run) -> &std::ops::Range<usize>,
        mark: Mark,
    ) -> Option<(String, bool)> {
        let mut writer = Writer::default();
        for run in &self.runs {
            let units = &units[range(run).clone()];
            if run.rewritten {
                writer.mark(units, mark);
            } else {
                writer.copy(units);
            }
        }

        writer.finish()
    }
}

/// Whether too many of the words change to mark them one by one. Only words
/// count, since the tags and spaces every block shares would dilute the share
/// until no rewrite could reach it.
fn is_rewrite(before: &[Token], after: &[Token]) -> bool {
    let words = |tokens: &[Token]| {
        tokens
            .iter()
            .filter(|token| matches!(token, Token::Word(_)))
            .count()
    };
    let changed: usize = similar::capture_diff_slices(similar::Algorithm::Myers, before, after)
        .iter()
        .filter(|op| !matches!(op, similar::DiffOp::Equal { .. }))
        .map(|op| words(&before[op.old_range()]) + words(&after[op.new_range()]))
        .sum();
    let (part, whole) = MAX_CHANGED_SHARE;

    changed * whole > (words(before) + words(after)) * part
}

/// Whether the text after `units` is inside a `<pre>`, given whether they start in
/// one.
fn ends_preformatted(units: &[Unit], starts: bool) -> bool {
    units
        .iter()
        .rfind(|unit| unit.text.starts_with('<') && tag_name(&unit.text) == "pre")
        .map_or(starts, |tag| !tag.text.starts_with("</"))
}
