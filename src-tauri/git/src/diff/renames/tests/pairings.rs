use git2::{Delta, Repository};

use super::files::File;
use super::trees::tree_of;
use crate::diff::DiffRequestOptions;
use crate::diff::renames::{Sides, paired_diff};

pub(super) fn changes(
    repo: &Repository,
    old: &[File],
    new: &[File],
) -> Vec<(Delta, String, String)> {
    let (old, new) = (tree_of(repo, old), tree_of(repo, new));
    let sides = Sides::Trees {
        old: Some(&old),
        new: Some(&new),
    };

    listed(&paired_diff(repo, sides, &DiffRequestOptions::default()).unwrap())
}

pub(super) fn listed(diff: &git2::Diff<'_>) -> Vec<(Delta, String, String)> {
    let path = |file: git2::DiffFile<'_>| file.path().unwrap().to_str().unwrap().to_owned();
    let mut changes: Vec<_> = diff
        .deltas()
        .map(|delta| {
            (
                delta.status(),
                path(delta.old_file()),
                path(delta.new_file()),
            )
        })
        .collect();
    changes.sort_by(|a, b| a.2.cmp(&b.2));

    changes
}

pub(super) fn renamed(old: impl Into<String>, new: impl Into<String>) -> (Delta, String, String) {
    (Delta::Renamed, old.into(), new.into())
}

pub(super) fn changed(delta: Delta, path: &str) -> (Delta, String, String) {
    (delta, path.to_owned(), path.to_owned())
}

pub(super) fn all_renamed(from: &str, to: &str, count: usize) -> Vec<(Delta, String, String)> {
    (0..count)
        .map(|place| renamed(format!("{from}/f{place:03}"), format!("{to}/f{place:03}")))
        .collect()
}
