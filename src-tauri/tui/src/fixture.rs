//! Repositories the tests build, each in a directory removed when it drops, and the
//! commits a graph lists.

use std::fs;
use std::path::Path;

use git2::build::CheckoutBuilder;
use git2::{Oid, Repository, Signature, Time};
use tempfile::TempDir;
use trunk_git::commit::{self, Commit};
use trunk_git::diff::{Hunk, Line, Origin};
use trunk_git::repository::index_entry;
use trunk_git::types::GraphCommit;

pub fn signature() -> Signature<'static> {
    Signature::new(
        "Ada Lovelace",
        "ada@example.invalid",
        &Time::new(90_000, 60),
    )
    .unwrap()
}

pub fn fixture() -> (TempDir, Repository) {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();

    (dir, repo)
}

/// Writes each `(name, contents)` and stages it, committing nothing.
pub fn stage(repo: &Repository, files: &[(&str, &str)]) {
    let workdir = repo.workdir().unwrap();
    let mut index = repo.index().unwrap();
    for &(name, contents) in files {
        fs::write(workdir.join(name), contents).unwrap();
        index.add_path(Path::new(name)).unwrap();
    }
    index.write().unwrap();
}

/// Moves the file `from` to `to` in the working tree and stages the move.
pub fn stage_move(repo: &Repository, from: &str, to: &str) {
    let workdir = repo.workdir().unwrap();
    fs::rename(workdir.join(from), workdir.join(to)).unwrap();
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new(from)).unwrap();
    index.add_path(Path::new(to)).unwrap();
    index.write().unwrap();
}

/// Stages `contents` under `name` without writing a file, so the name can be bytes no
/// file system takes.
pub fn stage_unwritten(repo: &Repository, name: &[u8], contents: &str) {
    let blob = repo.blob(contents.as_bytes()).unwrap();
    let mut index = repo.index().unwrap();
    index.add(&index_entry(name, blob, 0o100_644)).unwrap();
    index.write().unwrap();
}

/// Writes each `(name, Some(contents))`, removes each `(name, None)`, stages it all
/// and commits it on HEAD with `message`.
pub fn commit_files(repo: &Repository, files: &[(&str, Option<&str>)], message: &str) -> Oid {
    let workdir = repo.workdir().unwrap();
    let mut index = repo.index().unwrap();
    for &(name, contents) in files {
        if let Some(contents) = contents {
            fs::write(workdir.join(name), contents).unwrap();
            index.add_path(Path::new(name)).unwrap();
        } else {
            fs::remove_file(workdir.join(name)).unwrap();
            index.remove_path(Path::new(name)).unwrap();
        }
    }
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
    let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();

    repo.commit(
        Some("HEAD"),
        &signature(),
        &signature(),
        message,
        &tree,
        &parents,
    )
    .unwrap()
}

/// Commits `name` holding `base`, then `ours` on HEAD and `theirs` on a branch beside it,
/// and merges the branch into HEAD, which leaves `name` conflicted.
pub fn conflict(repo: &Repository, name: &str, [base, ours, theirs]: [&str; 3]) {
    let base = commit_files(repo, &[(name, Some(base))], "base");
    let branch = repo.head().unwrap().name().unwrap().to_owned();
    commit_files(repo, &[(name, Some(ours))], "ours");

    repo.set_head_detached(base).unwrap();
    repo.checkout_head(Some(CheckoutBuilder::new().force()))
        .unwrap();
    let theirs = commit_files(repo, &[(name, Some(theirs))], "theirs");
    repo.set_head(&branch).unwrap();
    repo.checkout_head(Some(CheckoutBuilder::new().force()))
        .unwrap();

    let theirs = repo.find_annotated_commit(theirs).unwrap();
    repo.merge(&[&theirs], None, None).unwrap();
}

pub fn oid(hex: &str) -> Oid {
    Oid::from_str(hex).unwrap()
}

/// A commit's record under the id `hex` spells, with no message, no parents, and
/// nobody's name on it.
pub fn blank_commit(hex: &str) -> Commit {
    let nobody = commit::Signature {
        name: String::new(),
        email: String::new(),
        time: 0,
        offset_minutes: 0,
    };

    Commit {
        oid: oid(hex),
        summary: String::new(),
        body: None,
        message: String::new(),
        author: nobody.clone(),
        committer: nobody,
        parents: Vec::new(),
    }
}

/// A commit as the graph lists it, on the first lane with no parents and no refs.
pub fn graph_commit(oid: &str, summary: &str) -> GraphCommit {
    GraphCommit {
        oid: oid.to_owned(),
        short_oid: oid.chars().take(7).collect(),
        summary: summary.to_owned(),
        body: None,
        author_name: "Ada Lovelace".to_owned(),
        author_email: "ada@example.invalid".to_owned(),
        author_timestamp: 0,
        parent_oids: Vec::new(),
        column: 0,
        color_index: 0,
        edges: Vec::new(),
        refs: Vec::new(),
        is_head: false,
        is_merge: false,
        is_branch_tip: false,
        is_stash: false,
        in_head_chain: false,
        lane_ref: None,
    }
}

/// A line of a hunk holding `content` and its newline.
pub fn diff_line(
    origin: Origin,
    content: &str,
    old_lineno: Option<u32>,
    new_lineno: Option<u32>,
) -> Line {
    Line {
        origin,
        content: format!("{content}\n").into_bytes(),
        old_lineno,
        new_lineno,
    }
}

/// A hunk drawn under `header`, starting on line `start` of both sides and spanning as
/// many lines on each as it holds.
pub fn hunk(header: &str, start: u32, lines: Vec<Line>) -> Hunk {
    let span = u32::try_from(lines.len()).unwrap();

    Hunk {
        header: format!("{header}\n").into_bytes(),
        old_start: start,
        old_lines: span,
        new_start: start,
        new_lines: span,
        lines,
    }
}
