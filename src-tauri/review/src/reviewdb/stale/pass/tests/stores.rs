use std::path::PathBuf;

use tempfile::TempDir;
use trunk_git::commit_id::CommitId;

use crate::reviewdb::follows::{Landed, References, re_anchor};
use crate::reviewdb::ids::ThreadId;
use crate::reviewdb::statements::Statements;
use crate::reviewdb::{Store, open, reviews, threads};
use crate::test_review::Comment;

const REPO: &str = "/repo";

pub(super) fn store() -> (TempDir, Store) {
    let dir = TempDir::new().unwrap();
    let store = open(dir.path()).unwrap();

    (dir, store)
}

pub(super) fn repo_path() -> PathBuf {
    PathBuf::from(REPO)
}

pub(super) fn thread_anchored_to(store: &Store, commit: char) -> ThreadId {
    store
        .write(|transaction| {
            let review_id = reviews::ensure_active(transaction, &repo_path(), 0)?;
            threads::insert(
                transaction,
                &review_id,
                Comment::saying("comment")
                    .on_lines_in(CommitId::repeating(commit), "src/main.rs", 1..=2)
                    .quoting("fn main() {}")
                    .into(),
                0,
            )
        })
        .unwrap()
}

pub(super) fn move_threads_to(store: &Store, commit: char) {
    store
        .write(|transaction| {
            let moves: Vec<_> = References::read(transaction, &repo_path())?
                .threads
                .into_iter()
                .map(|thread| {
                    let landed = thread.lines.as_ref().map(|lines| Landed {
                        span: lines.span,
                        changed: false,
                    });
                    thread.moved_to(CommitId::repeating(commit), landed)
                })
                .collect();

            re_anchor(transaction, &moves)
        })
        .unwrap();
}

pub(super) fn staleness_of(store: &Store, id: &ThreadId) -> bool {
    store
        .read(|connection| {
            connection.one("SELECT stale FROM threads WHERE id = ?1", [id], |row| {
                row.get(0)
            })
        })
        .unwrap()
}
