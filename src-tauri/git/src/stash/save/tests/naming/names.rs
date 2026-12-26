use crate::stash::save_staged;
use crate::stash::tests::fixture::stashes;
use crate::test_repo::histories::one_commit;
use crate::test_repo::stage;

pub(super) fn saved_as(message: &str) -> String {
    let repository = one_commit();
    stage(&repository.repo(), &[("new.txt", "new")]);

    save_staged(&repository.repo(), message).unwrap();

    stashes(&repository).remove(0).message
}
