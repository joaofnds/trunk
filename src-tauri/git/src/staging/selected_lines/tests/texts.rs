use git2::{DiffOptions, Patch};

use super::super::SelectedLines;
use crate::diff::{Hunk, Origin, hunks_of};
use crate::staging::LineSelection;

pub(super) fn hunks_between(old: &[u8], new: &[u8], context: u32) -> Vec<Hunk> {
    let mut options = DiffOptions::new();
    options.context_lines(context);
    let patch = Patch::from_buffers(old, None, new, None, Some(&mut options)).unwrap();

    hunks_of(&patch).unwrap()
}

/// The last hunk goes first, so that none moves the lines another one names.
pub(super) fn every_hunk_applied(old: &[u8], hunks: Vec<Hunk>) -> Vec<u8> {
    hunks
        .into_iter()
        .rev()
        .fold(old.to_vec(), |text, hunk| whole(hunk).applied_to(&text))
}

/// The last hunk goes first, so that none moves the lines another one names.
pub(super) fn every_hunk_reverted(new: &[u8], hunks: Vec<Hunk>) -> Vec<u8> {
    hunks
        .into_iter()
        .rev()
        .fold(new.to_vec(), |text, hunk| whole(hunk).reverted_in(&text))
}

/// A change of one text to another, with the lines chosen from it.
pub(super) struct Choice<'a> {
    pub(super) old: &'a str,
    pub(super) new: &'a str,
    pub(super) chosen: &'a [(Origin, &'a str)],
}

impl Choice<'_> {
    pub(super) fn applied(&self) -> String {
        String::from_utf8(self.selected().applied_to(self.old.as_bytes())).unwrap()
    }

    pub(super) fn reverted(&self) -> String {
        String::from_utf8(self.selected().reverted_in(self.new.as_bytes())).unwrap()
    }

    fn selected(&self) -> SelectedLines {
        let hunk = hunks_between(self.old.as_bytes(), self.new.as_bytes(), 3).swap_remove(0);
        let lines: Vec<_> = (0..)
            .zip(&hunk.lines)
            .filter(|(_, line)| {
                self.chosen
                    .iter()
                    .any(|(origin, text)| line.origin == *origin && line.content == text.as_bytes())
            })
            .map(|(at, _)| at)
            .collect();
        assert_eq!(lines.len(), self.chosen.len(), "a chosen line is not shown");

        SelectedLines::of(hunk, LineSelection::Lines(&lines)).unwrap()
    }
}

fn whole(hunk: Hunk) -> SelectedLines {
    SelectedLines::of(hunk, LineSelection::WholeHunk).unwrap()
}
