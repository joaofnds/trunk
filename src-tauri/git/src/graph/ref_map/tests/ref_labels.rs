use git2::Repository;

use crate::graph::ref_map::build_ref_map;
use crate::graph_layout::RefLabel;
use crate::{head, stash};

pub(super) fn labels(repo: &mut Repository) -> Vec<RefLabel> {
    let stashes = stash::list(repo).unwrap();
    let head = head::reference(repo).unwrap();

    build_ref_map(repo, head.as_ref(), &stashes)
        .unwrap()
        .into_values()
        .flatten()
        .collect()
}

pub(super) fn heads(labels: &[RefLabel]) -> Vec<&str> {
    labels
        .iter()
        .filter(|label| label.is_head)
        .map(|label| label.name.as_str())
        .collect()
}
