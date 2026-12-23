//! What the tests write into the repositories trunk-git's `test_repo` builds, and the
//! commits a graph lists.

use git2::{Oid, Repository, Signature, Time};
use trunk_git::commit::{self, Commit};
use trunk_git::diff::{Hunk, Line, Origin};
use trunk_git::index_entry::index_entry;
use trunk_git::test_repo::{commit_files_as, head_commit};
use trunk_git::types::GraphCommit;

pub fn signature() -> Signature<'static> {
    Signature::new(
        "Ada Lovelace",
        "ada@example.invalid",
        &Time::new(90_000, 60),
    )
    .unwrap()
}

/// Stages `contents` under `name` without writing a file, so the name can be bytes no
/// file system takes.
pub fn stage_unwritten(repo: &Repository, name: &[u8], contents: &str) {
    let blob = repo.blob(contents.as_bytes()).unwrap();
    let mut index = repo.index().unwrap();
    index.add(&index_entry(name, blob, 0o100_644)).unwrap();
    index.write().unwrap();
}

/// Commits `files` as trunk-git's `commit_files` does, by [`signature`] and saying
/// `message`, and answers the commit's id.
pub fn commit_files(repo: &Repository, files: &[(&str, Option<&str>)], message: &str) -> Oid {
    commit_files_as(repo, files, &signature(), message);

    head_commit(repo)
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
        old_file: None,
        new_file: None,
        header: format!("{header}\n").into_bytes(),
        old_start: start,
        old_lines: span,
        new_start: start,
        new_lines: span,
        lines,
    }
}
