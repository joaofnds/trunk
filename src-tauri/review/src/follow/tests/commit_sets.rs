use std::path::Path;

use crate::channel::Channel;
use crate::follow::tests::fixtures::following::member;
use crate::follow::tests::fixtures::rewriting::{
    behind_upstream, on_a_sibling_from_the_same_second,
};
use crate::reviewdb;
use crate::thread_state::ThreadState;

#[test]
fn a_member_keeps_its_position_on_the_rewritten_copy_under_its_new_subject() {
    let repo = on_a_sibling_from_the_same_second();
    let base = member(repo.ctx.id_of("HEAD~2"), "base");
    let local = member(repo.ctx.id_of("HEAD"), "local adds four");
    let review = repo.review_of(&[local, base.clone()]);
    let reworded = repo.reword_as("local writes four");

    repo.follow();

    assert_eq!(
        repo.members(&review),
        [member(reworded, "local writes four"), base]
    );
}

#[test]
fn a_member_whose_copy_is_already_a_member_leaves_the_set() {
    let repo = behind_upstream();
    let local = member(repo.ctx.id_of("HEAD"), "local adds four");
    let replayed = member(repo.pull_with_rebase(), "local adds four");
    let review = repo.review_of(&[local, replayed.clone()]);

    repo.follow();

    assert_eq!(repo.members(&review), [replayed]);
}

#[test]
fn another_clones_set_stays_as_it_was() {
    let repo = on_a_sibling_from_the_same_second();
    let local = member(repo.ctx.id_of("HEAD"), "local adds four");
    let ours = repo.review_of(std::slice::from_ref(&local));
    let theirs = repo
        .store
        .write(|tx| reviewdb::reviews::create(tx, Path::new("/another/clone"), 1_000))
        .unwrap();
    repo.add_members(&theirs, std::slice::from_ref(&local));
    let reworded = repo.reword_as("local writes four");

    repo.follow();

    assert_eq!(repo.members(&ours), [member(reworded, "local writes four")]);
    assert_eq!(repo.members(&theirs), [local]);
}

#[test]
fn a_fix_claim_names_the_rewritten_copy_of_the_commit_it_named() {
    let repo = behind_upstream();
    let fix = repo.ctx.id_of("HEAD");
    let id = repo.comment_on_line(repo.ctx.id_of("HEAD~1"), 1);
    repo.store
        .write(|tx| {
            reviewdb::threads::set_state_at_commit(
                tx,
                &repo.canonical,
                &id,
                ThreadState::Addressed,
                Channel::Agent,
                Some(fix),
                1_500,
            )
        })
        .unwrap();
    let replayed = repo.pull_with_rebase();

    repo.follow();

    let claimed = repo.thread(&id).history.pop().unwrap();
    assert_eq!(claimed.commit, Some(replayed));
}
