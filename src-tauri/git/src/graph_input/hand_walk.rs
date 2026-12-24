//! Walks written out by hand, for the tests whose input is the walk itself.

use std::sync::Arc;

use super::{CommitFacts, GraphSource, RefVisibility};
use crate::placement::PlacementInput;
use crate::types::{RefLabel, RefType};
use git2::Oid;

/// The colour every ref carries before a layout. No lane of a walk here takes it, so a row
/// that still shows it was never recoloured.
pub(crate) const CAPTURED_COLOR: usize = 99;

/// Distinct commit ids, numbered from one.
pub(crate) fn commit_ids<const N: usize>() -> [Oid; N] {
    std::array::from_fn(|index| {
        Oid::from_str(&format!("{:040x}", index + 1)).expect("forty hex digits are an oid")
    })
}

/// Hides the refs with these full names.
pub(crate) fn hiding<const N: usize>(names: [&str; N]) -> RefVisibility {
    RefVisibility {
        hidden_refs: names.map(str::to_owned).into(),
        ..RefVisibility::default()
    }
}

/// A repository's history as the graph reads it, listed newest row first. The worktree is
/// clean and HEAD is unborn until the test says otherwise.
#[derive(Default)]
pub(crate) struct Walk(GraphSource);

impl Walk {
    pub(crate) fn row<const N: usize>(mut self, commit: Oid, parents: [Oid; N]) -> Self {
        self.0.placement.oids.push(commit);
        self.0.commits.insert(commit, Arc::new(facts(commit)));

        self.unlisted(commit, parents)
    }

    /// Rows that are each the only parent of the one before, down to a root.
    pub(crate) fn line<const N: usize>(mut self, commits: [Oid; N]) -> Self {
        for pair in commits.windows(2) {
            self = self.row(pair[0], [pair[1]]);
        }

        self.row(commits[N - 1], [])
    }

    pub(crate) fn stash<const N: usize>(mut self, commit: Oid, parents: [Oid; N]) -> Self {
        self.0.placement.stashes.insert(commit);
        self.0.stash_order.push(commit);

        self.row(commit, parents)
    }

    /// A commit whose parents the capture read although no row shows it.
    pub(crate) fn unlisted<const N: usize>(mut self, commit: Oid, parents: [Oid; N]) -> Self {
        self.0.placement.parents.insert(commit, parents.into());
        self
    }

    pub(crate) const fn head(mut self, commit: Oid) -> Self {
        self.0.placement.head_tip = Some(commit);
        self
    }

    pub(crate) const fn upstream(mut self, commit: Oid) -> Self {
        self.0.placement.tracked_upstream = Some(commit);
        self
    }

    pub(crate) const fn dirty_worktree(mut self) -> Self {
        self.0.placement.worktree_dirty = true;
        self
    }

    pub(crate) fn reading(mut self, commit: Oid, facts: CommitFacts) -> Self {
        self.0.commits.insert(commit, Arc::new(facts));
        self
    }

    /// The branch HEAD is on.
    pub(crate) fn checked_out(self, commit: Oid, branch: &str) -> Self {
        let label = RefLabel {
            is_head: true,
            ..label(branch, RefType::LocalBranch)
        };

        self.head(commit).labelled(commit, label)
    }

    pub(crate) fn branch(self, commit: Oid, name: &str) -> Self {
        self.labelled(commit, label(name, RefType::LocalBranch))
    }

    pub(crate) fn remote_branch(self, commit: Oid, name: &str) -> Self {
        self.labelled(commit, label(name, RefType::RemoteBranch))
    }

    pub(crate) fn tag(self, commit: Oid, name: &str) -> Self {
        self.labelled(commit, label(name, RefType::Tag))
    }

    pub(crate) fn source(self) -> GraphSource {
        self.0
    }

    pub(crate) fn placement(self) -> PlacementInput {
        self.0.placement
    }

    fn labelled(mut self, commit: Oid, label: RefLabel) -> Self {
        self.0.refs.entry(commit).or_default().push(label);
        self
    }
}

/// A source exercising every field the committed form carries: two stashes whose order is
/// not the walk's, refs, a tracked upstream, a dirty worktree and a commit with a body.
pub(crate) fn source_using_every_captured_field() -> GraphSource {
    let [newer_stash, older_stash, tip, root, index] = commit_ids();
    let facts = CommitFacts {
        body: Some("why it changed".to_owned()),
        ..facts(tip)
    };

    Walk::default()
        .stash(newer_stash, [tip, index])
        .stash(older_stash, [root])
        .line([tip, root])
        .checked_out(tip, "main")
        .upstream(root)
        .dirty_worktree()
        .reading(tip, facts)
        .source()
}

/// Two rows, with `main` and `origin/main` both on the tip.
pub(crate) fn tip_with_local_and_remote_main() -> GraphSource {
    let [tip, root] = commit_ids();

    Walk::default()
        .line([tip, root])
        .branch(tip, "main")
        .remote_branch(tip, "origin/main")
        .source()
}

/// What a commit reads when the test names nothing of its text.
pub(crate) fn facts(commit: Oid) -> CommitFacts {
    CommitFacts {
        summary: format!("commit {commit}"),
        body: None,
        author_name: "T".to_owned(),
        author_email: "t@t.com".to_owned(),
        author_timestamp: 1000,
    }
}

fn label(short_name: &str, ref_type: RefType) -> RefLabel {
    let prefix = match ref_type {
        RefType::LocalBranch => "refs/heads/",
        RefType::RemoteBranch => "refs/remotes/",
        RefType::Tag => "refs/tags/",
        RefType::Stash => "",
    };

    RefLabel {
        name: format!("{prefix}{short_name}"),
        short_name: short_name.to_owned(),
        ref_type,
        is_head: false,
        color_index: CAPTURED_COLOR,
    }
}
