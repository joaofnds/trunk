//! What the tests write into the repositories trunk-git's `test_repo` builds.

use git2::{Oid, Repository, Signature, Time};
use trunk_git::commit::{self, Commit};
use trunk_git::commit_id::CommitId;
use trunk_git::diff::{Hunk, Line, Origin};
use trunk_git::index_entry::index_entry;
use trunk_git::test_repo::{commit_files_as, head_commit};

pub(crate) fn signature() -> Signature<'static> {
    Signature::new(
        "Ada Lovelace",
        "ada@example.invalid",
        &Time::new(90_000, 60),
    )
    .unwrap()
}

/// Stages `contents` under `name` without writing a file, so the name can be bytes no
/// file system takes.
pub(crate) fn stage_unwritten(repo: &Repository, name: &[u8], contents: &str) {
    let blob = repo.blob(contents.as_bytes()).unwrap();
    let mut index = repo.index().unwrap();
    index.add(&index_entry(name, blob, 0o100_644)).unwrap();
    index.write().unwrap();
}

/// Commits `files` as trunk-git's `commit_files` does, by [`signature`] and saying
/// `message`, and answers the commit's id.
pub(crate) fn commit_files(
    repo: &Repository,
    files: &[(&str, Option<&str>)],
    message: &str,
) -> Oid {
    commit_files_as(repo, files, &signature(), message);

    head_commit(repo)
}

/// The record of the commit `oid`, with no message, no parents, and nobody's name on it.
pub(crate) fn blank_commit(oid: CommitId) -> Commit {
    let nobody = commit::Signature {
        name: String::new(),
        email: String::new(),
        time: 0,
        offset_minutes: 0,
    };

    Commit {
        oid,
        summary: String::new(),
        body: None,
        message: String::new(),
        author: nobody.clone(),
        committer: nobody,
        parents: Vec::new(),
    }
}

/// A line of a hunk holding `content` and its newline.
pub(crate) fn diff_line(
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
pub(crate) fn hunk(header: &str, start: u32, lines: Vec<Line>) -> Hunk {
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
