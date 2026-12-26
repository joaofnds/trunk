use git2::Repository;

use crate::graph::ref_map::build_ref_map;
use crate::graph_layout::RefLabel;
use crate::test_repo::head_commit;
use crate::{head, stash};

/// Writes branches whose names hold a byte that is not UTF-8 straight into
/// `packed-refs`, at HEAD's commit, since neither git2's API nor a macOS file name
/// accepts one.
pub(super) fn pack_branches_not_utf8(repo: &Repository, names: &[&[u8]]) {
    let tip = head_commit(repo);
    let mut lines = Vec::new();
    for name in names {
        lines.extend_from_slice(format!("{tip} ").as_bytes());
        lines.extend_from_slice(name);
        lines.push(b'\n');
    }
    std::fs::write(repo.path().join("packed-refs"), lines).unwrap();
}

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
