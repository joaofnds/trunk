use git2::{Oid, Repository};
use serde_json::Value;
use trunk_git::test_repo::by;
use trunk_lib::repo_changed::{RepoChanged, WhatChanged};
use trunk_lib::repo_path::RepoPath;

use crate::background_fetch::fixtures::graph::revision_of;
use crate::background_fetch::fixtures::remotes::RemoteFixture;

pub(super) fn told_of(repo: RepoPath, graph: &Value) -> RepoChanged {
    RepoChanged {
        repo,
        change: WhatChanged::Refs {
            revision: revision_of(graph),
            worktree_context_changed: false,
        },
    }
}

pub(super) fn stash_a_change(clone: &RemoteFixture) -> Oid {
    std::fs::write(clone.clone.path().join("README.md"), "saved change").unwrap();
    clone
        .clone()
        .stash_save(&by("T", 1_700_100_000), "Saved change", None)
        .unwrap()
}

pub(super) fn laid_out(repo: &mut Repository) -> Value {
    let visibility = trunk_git::graph_input::RefVisibility::default();
    let snapshot = trunk_git::graph::snapshot(repo, &visibility).unwrap();
    serde_json::to_value(snapshot).unwrap()
}
