//! The repositories the harness asks for.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Deserialize;

use trunk_git::test_repo::{RemoteCommit, RepositoryBuilder};

use crate::common::context::TestContext;

#[derive(Deserialize)]
pub(crate) struct RepoSpec {
    steps: Vec<SpecStep>,
}

/// The builder vocabulary the protocol exposes, one variant per
/// `RepositoryBuilder` verb the suite needs.
#[derive(Deserialize)]
#[serde(tag = "step", rename_all = "camelCase")]
pub(crate) enum SpecStep {
    File {
        path: String,
        content: String,
    },
    /// A file whose bytes are no text, such as a picture.
    BinaryFile {
        path: String,
        bytes: Vec<u8>,
    },
    /// Delete a tracked file. Paired with a `File` step under a new name, this
    /// is how a spec states a rename for git to detect by content similarity.
    RemoveFile {
        path: String,
    },
    /// `at` pins the commit's timestamp; without it the builder's own day
    /// spacing applies, which is what keeps the graph's `TOPOLOGICAL | TIME`
    /// sort from resolving by tie-break.
    Commit {
        message: String,
        at: Option<i64>,
    },
    Branch {
        name: String,
    },
    Tag {
        name: String,
    },
    Checkout {
        name: String,
    },
    /// Merge a branch into HEAD with a merge commit, even when it could fast-forward.
    Merge {
        branch: String,
    },
    Remote {
        name: String,
    },
    TrackUpstream {
        remote: String,
        branch: String,
    },
    Push {
        remote: String,
        branch: String,
    },
    RemoteCommit {
        remote: String,
        branch: String,
        path: String,
        content: String,
        message: String,
    },
    /// A linked worktree checked out on an existing branch, added once the repository
    /// is built.
    Worktree {
        name: String,
        branch: String,
    },
    /// Write a file into a linked worktree an earlier step added, leaving it uncommitted.
    WorktreeFile {
        worktree: String,
        path: String,
        content: String,
    },
}

/// Linked worktrees need the finished repository, so theirs are the last steps taken,
/// each one's files after every worktree is there.
pub(crate) fn seed(spec: RepoSpec) -> TestContext {
    let mut builder = TestContext::builder();
    builder.packed();
    let mut worktrees = Vec::new();
    let mut worktree_files = Vec::new();
    for step in spec.steps {
        match step {
            SpecStep::Worktree { name, branch } => worktrees.push((name, branch)),
            SpecStep::WorktreeFile {
                worktree,
                path,
                content,
            } => worktree_files.push((worktree, path, content)),
            step => take(step, &mut builder),
        }
    }

    let ctx = builder.build();
    let directories: HashMap<String, PathBuf> = worktrees
        .into_iter()
        .map(|(name, branch)| {
            let directory = ctx.add_linked_worktree(&name, &branch);
            (name, directory)
        })
        .collect();
    for (worktree, path, content) in worktree_files {
        std::fs::write(directories[&worktree].join(path), content)
            .expect("failed to write into the worktree");
    }

    ctx
}

fn take(step: SpecStep, builder: &mut RepositoryBuilder<TestContext>) {
    match step {
        SpecStep::File { path, content } => builder.with_file(&path, &content),
        SpecStep::BinaryFile { path, bytes } => builder.with_binary_file(&path, &bytes),
        SpecStep::RemoveFile { path } => builder.with_removed_file(&path),
        SpecStep::Commit {
            message,
            at: Some(secs),
        } => builder.with_commit_at(&message, secs),
        SpecStep::Commit { message, at: None } => builder.with_commit(&message),
        SpecStep::Branch { name } => builder.with_branch(&name),
        SpecStep::Tag { name } => builder.with_tag(&name),
        SpecStep::Checkout { name } => builder.checkout(&name),
        SpecStep::Merge { branch } => builder.merge(&branch),
        SpecStep::Remote { name } => builder.with_remote(&name),
        SpecStep::TrackUpstream { remote, branch } => builder.with_tracking(&remote, &branch),
        SpecStep::Push { remote, branch } => builder.with_pushed(&remote, &branch),
        SpecStep::RemoteCommit {
            remote,
            branch,
            path,
            content,
            message,
        } => builder.with_remote_commit(RemoteCommit {
            remote,
            branch,
            path,
            content,
            message,
        }),
        SpecStep::Worktree { .. } | SpecStep::WorktreeFile { .. } => {
            unreachable!("the finished repository takes a worktree's steps")
        }
    };
}
