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

pub(crate) fn commit_files(
    repo: &Repository,
    files: &[(&str, Option<&str>)],
    message: &str,
) -> Oid {
    commit_files_as(repo, files, &signature(), message);

    head_commit(repo)
}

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
