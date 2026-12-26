use git2::Repository;

use crate::diff_stat::DiffStat;
use crate::test_repo::head_commit;

pub(super) fn of_head(repo: &Repository) -> DiffStat {
    DiffStat::of_commit(repo, head_commit(repo).into()).unwrap()
}
