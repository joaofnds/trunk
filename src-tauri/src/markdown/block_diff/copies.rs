use super::super::blocks::Block;
use super::super::legibility::{has_word_mark, tinted};
use crate::markup::Markup;

pub(super) struct Copies {
    pub(super) before: Markup,
    pub(super) after: Markup,
    pub(super) merged: Option<Markup>,
    pub(super) hunk_merged: Option<Markup>,
    pub(super) hunk_before: Option<Markup>,
    pub(super) hunk_after: Option<Markup>,
}

impl Copies {
    pub(super) fn plain(before: &Block, after: &Block) -> Self {
        Self {
            before: before.html.clone(),
            after: after.html.clone(),
            merged: None,
            hunk_merged: None,
            hunk_before: None,
            hunk_after: None,
        }
    }

    /// Read off the copies as they ship, never off what was asked for: a mark the
    /// sanitizer stripped would have the row drop its wash and show the reader nothing.
    pub(super) fn has_tints(&self) -> bool {
        [&self.before, &self.after]
            .into_iter()
            .any(|html| tinted(html) || has_word_mark(html))
    }
}
