use crate::stash::tests::fixture::stashes;
use crate::stash::{Stash, save_staged};
use crate::test_repo::histories::one_commit;
use crate::test_repo::stage;

fn saved_as(message: &str) -> String {
    let repository = one_commit();
    stage(&repository.repo(), &[("new.txt", "new")]);

    save_staged(&repository.repo(), message).unwrap();

    stashes(&repository).remove(0).message
}

#[test]
fn lists_the_stash_with_the_commit_it_was_made_on() {
    let repository = one_commit();
    stage(&repository.repo(), &[("new.txt", "new")]);

    save_staged(&repository.repo(), "my stash").unwrap();

    assert_eq!(
        stashes(&repository),
        [Stash {
            index: 0,
            message: "On main: my stash".to_owned(),
            oid: repository.id_of("refs/stash"),
            parent_oid: Some(repository.id_of("HEAD")),
        }]
    );
}

#[test]
fn a_stash_without_a_message_is_named_after_the_commit_it_was_made_on() {
    let commit = one_commit().id_of("HEAD").short();

    let named = saved_as("  ");

    assert_eq!(named, format!("WIP on main: {commit} Initial commit"));
}

#[test]
fn a_message_that_already_names_its_branch_is_kept_as_it_is() {
    assert_eq!(saved_as("On topic: parked"), "On topic: parked");
}

#[test]
fn a_message_that_already_names_its_commit_is_kept_as_it_is() {
    assert_eq!(saved_as("WIP on topic: 1a2b3c4"), "WIP on topic: 1a2b3c4");
}

#[test]
fn a_stash_made_on_no_branch_is_named_after_head() {
    let repository = one_commit();
    let head = repository.id_of("HEAD");
    repository.repo().set_head_detached(head.oid()).unwrap();
    stage(&repository.repo(), &[("new.txt", "new")]);

    save_staged(&repository.repo(), "my stash").unwrap();

    assert_eq!(stashes(&repository)[0].message, "On HEAD: my stash");
}
