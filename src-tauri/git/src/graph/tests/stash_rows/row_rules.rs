use crate::commit_id::CommitId;
use crate::graph::tests::rows::summaries;
use crate::graph::tests::rule_inputs;
use crate::graph_layout::GraphCommit;

pub(super) fn assert_no_stash_internals(commits: &[GraphCommit]) {
    let internals: Vec<&str> = summaries(commits)
        .into_iter()
        .filter(|summary| {
            summary.starts_with("index on ") || summary.starts_with("untracked files on ")
        })
        .collect();
    assert_eq!(internals, Vec::<&str>::new());
}

pub(super) fn assert_no_first_parent_above_its_child(shape: &str) {
    let commits = rule_inputs::commits(shape);

    let above_its_child: Vec<&str> = commits
        .iter()
        .enumerate()
        .filter(|(row, parent)| {
            commits[*row..]
                .iter()
                .any(|child| child.parent_oids.first() == Some(&parent.oid))
        })
        .map(|(_, parent)| parent.summary.as_str())
        .collect();

    assert_eq!(
        above_its_child,
        Vec::<&str>::new(),
        "{:?}",
        summaries(&commits)
    );
}

pub(super) fn assert_no_oid_twice(shape: &str) {
    let commits = rule_inputs::commits(shape);

    let distinct: std::collections::HashSet<CommitId> = commits.iter().map(|c| c.oid).collect();

    assert_eq!(distinct.len(), commits.len(), "{:?}", summaries(&commits));
}
