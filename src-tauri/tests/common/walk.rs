//! Walks written out by hand, for the tests whose input is the walk itself.

use std::sync::Arc;

use git2::Oid;
use trunk_git::graph_input::{CommitFacts, GraphSource, RefVisibility};
use trunk_git::placement::PlacementInput;
use trunk_git::types::{RefLabel, RefType};

/// The colour every ref carries before a layout. No lane of a walk here takes it, so a row
/// that still shows it was never recoloured.
pub const CAPTURED_COLOR: usize = 99;

/// Distinct commit ids, numbered from one.
pub fn commit_ids<const N: usize>() -> [Oid; N] {
    std::array::from_fn(|index| {
        Oid::from_str(&format!("{:040x}", index + 1)).expect("forty hex digits are an oid")
    })
}

/// Hides the refs with these full names.
pub fn hiding<const N: usize>(names: [&str; N]) -> RefVisibility {
    RefVisibility {
        hidden_refs: names.map(str::to_owned).into(),
        ..RefVisibility::default()
    }
}

/// A repository's history as the graph reads it, listed newest row first. The worktree is
/// clean and HEAD is unborn until the test says otherwise.
#[derive(Default)]
pub struct Walk(GraphSource);

impl Walk {
    pub fn row<const N: usize>(mut self, commit: Oid, parents: [Oid; N]) -> Self {
        self.0.placement.oids.push(commit);
        self.0.commits.insert(commit, Arc::new(facts(commit)));

        self.unlisted(commit, parents)
    }

    /// Rows that are each the only parent of the one before, down to a root.
    pub fn line<const N: usize>(mut self, commits: [Oid; N]) -> Self {
        for pair in commits.windows(2) {
            self = self.row(pair[0], [pair[1]]);
        }

        self.row(commits[N - 1], [])
    }

    pub fn stash<const N: usize>(mut self, commit: Oid, parents: [Oid; N]) -> Self {
        self.0.placement.stashes.insert(commit);
        self.0.stash_order.push(commit);

        self.row(commit, parents)
    }

    /// A commit whose parents the capture read although no row shows it.
    pub fn unlisted<const N: usize>(mut self, commit: Oid, parents: [Oid; N]) -> Self {
        self.0.placement.parents.insert(commit, parents.into());
        self
    }

    pub const fn head(mut self, commit: Oid) -> Self {
        self.0.placement.head_tip = Some(commit);
        self
    }

    pub const fn upstream(mut self, commit: Oid) -> Self {
        self.0.placement.tracked_upstream = Some(commit);
        self
    }

    pub const fn dirty_worktree(mut self) -> Self {
        self.0.placement.worktree_dirty = true;
        self
    }

    pub fn reading(mut self, commit: Oid, facts: CommitFacts) -> Self {
        self.0.commits.insert(commit, Arc::new(facts));
        self
    }

    /// The branch HEAD is on.
    pub fn checked_out(self, commit: Oid, branch: &str) -> Self {
        let label = RefLabel {
            is_head: true,
            ..label("refs/heads/", branch, RefType::LocalBranch)
        };

        self.head(commit).labelled(commit, label)
    }

    pub fn branch(self, commit: Oid, name: &str) -> Self {
        self.labelled(commit, label("refs/heads/", name, RefType::LocalBranch))
    }

    pub fn remote_branch(self, commit: Oid, name: &str) -> Self {
        self.labelled(commit, label("refs/remotes/", name, RefType::RemoteBranch))
    }

    pub fn tag(self, commit: Oid, name: &str) -> Self {
        self.labelled(commit, label("refs/tags/", name, RefType::Tag))
    }

    pub fn source(self) -> GraphSource {
        self.0
    }

    pub fn placement(self) -> PlacementInput {
        self.0.placement
    }

    fn labelled(mut self, commit: Oid, label: RefLabel) -> Self {
        self.0.refs.entry(commit).or_default().push(label);
        self
    }
}

/// What a commit reads when the test names nothing of its text.
pub fn facts(commit: Oid) -> CommitFacts {
    CommitFacts {
        summary: format!("commit {commit}"),
        body: None,
        author_name: "T".to_owned(),
        author_email: "t@t.com".to_owned(),
        author_timestamp: 1000,
    }
}

fn label(prefix: &str, short_name: &str, ref_type: RefType) -> RefLabel {
    RefLabel {
        name: format!("{prefix}{short_name}"),
        short_name: short_name.to_owned(),
        ref_type,
        is_head: false,
        color_index: CAPTURED_COLOR,
    }
}
