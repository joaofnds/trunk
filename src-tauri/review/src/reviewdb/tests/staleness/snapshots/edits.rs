use crate::reviewdb::tests::fixtures::anchored_threads::a_thread_on_a_workdir_snapshot;
use crate::test_review::ReviewRepo;

pub(super) fn edited_since_the_comment() -> ReviewRepo {
    let (repo, _) = a_thread_on_a_workdir_snapshot();
    repo.edit("edited again");

    repo
}
