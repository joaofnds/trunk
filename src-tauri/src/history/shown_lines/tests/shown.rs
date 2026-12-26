use std::ops::RangeInclusive;

use tempfile::TempDir;
use trunk_git::error::Code;
use trunk_git::line_origin::OriginOptions;
use trunk_git::object_id::ObjectId;
use trunk_git::shown_file::ShownFile;
use trunk_git::test_repo::{commit_files, fixture};

use crate::history::shown_lines::ShownLines;

pub(super) fn two_lines() -> TempDir {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a.txt", Some("one\ntwo\n"))]);

    dir
}

pub(super) fn lines(lines: RangeInclusive<u32>) -> ShownLines {
    ShownLines {
        shown: ShownFile::WorkingTree,
        path: "a.txt".into(),
        lines: lines.try_into().unwrap(),
        shown_id: None,
        origin: OriginOptions {
            ignore_whitespace: false,
        },
    }
}

pub(super) fn blob_of(content: &[u8]) -> ObjectId {
    git2::Oid::hash_object(git2::ObjectType::Blob, content)
        .unwrap()
        .into()
}

pub(super) fn refusal(shown: &ShownLines, dir: &TempDir) -> Code {
    shown.version(dir.path()).unwrap_err().code
}
