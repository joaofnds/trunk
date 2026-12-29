use git2::Repository;

use crate::file_stat::{FileStat, commit_file_stats};
use crate::test_repo::head_commit;

pub(super) fn of_head(repo: &Repository) -> Vec<FileStat> {
    commit_file_stats(repo, head_commit(repo).into()).unwrap()
}
