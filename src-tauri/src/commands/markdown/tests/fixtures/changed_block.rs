use super::diff_rows;
use crate::commands::markdown::MarkdownRow;

/// A changed block as the window is handed it.
#[derive(Debug, Clone, Default)]
pub(crate) struct ChangedBlock {
    pub before: String,
    pub after: String,
    pub merged: Option<String>,
    pub folded: Option<String>,
    pub folded_before: Option<String>,
    pub folded_after: Option<String>,
    pub has_tints: bool,
    pub renders_identically: bool,
    pub before_lines: [u32; 2],
}

/// The one block that differs between two documents.
#[track_caller]
pub(crate) fn changed(before: &str, after: &str) -> ChangedBlock {
    ChangedBlock::only_one_in(&diff_rows(before, after))
}

impl ChangedBlock {
    #[track_caller]
    pub(crate) fn only_one_in(rows: &[MarkdownRow]) -> Self {
        let mut blocks: Vec<Self> = rows.iter().filter_map(Self::of).collect();
        assert_eq!(blocks.len(), 1, "one changed row: {rows:?}");

        blocks.remove(0)
    }

    pub(crate) fn of(row: &MarkdownRow) -> Option<Self> {
        let MarkdownRow::Changed {
            before_html,
            after_html,
            before_span,
            merged_html,
            has_tints,
            renders_identically,
            hunk_merged_html,
            hunk_before_html,
            hunk_after_html,
            ..
        } = row
        else {
            return None;
        };

        Some(Self {
            before: before_html.to_string(),
            after: after_html.to_string(),
            merged: merged_html.as_ref().map(ToString::to_string),
            folded: hunk_merged_html.as_ref().map(ToString::to_string),
            folded_before: hunk_before_html.as_ref().map(ToString::to_string),
            folded_after: hunk_after_html.as_ref().map(ToString::to_string),
            has_tints: *has_tints,
            renders_identically: *renders_identically,
            before_lines: *before_span,
        })
    }

    /// The single copy the inline view shows.
    #[track_caller]
    pub(crate) fn merged_copy(&self) -> &str {
        self.merged.as_deref().expect("one merged copy")
    }

    /// The copy hunk mode shows in the inline view, with distant leaves left out.
    #[track_caller]
    pub(crate) fn folded_copy(&self) -> &str {
        self.folded.as_deref().expect("the block folds")
    }
}
