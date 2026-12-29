use trunk_git::commit_id::CommitId;

use crate::reviewdb::commits;
use crate::target::Target;
use crate::test_review::{Comment, ReviewRepo, member};

#[test]
fn commits_are_listed_in_the_order_they_were_added() {
    let repo = ReviewRepo::empty();
    let added = [
        member(CommitId::repeating('b'), "subject b"),
        member(CommitId::repeating('a'), "subject a"),
    ];

    let review = repo.review_of(&added);

    assert_eq!(repo.members(&review), added);
}

#[test]
fn commits_added_later_follow_the_ones_already_there() {
    let repo = ReviewRepo::empty();
    let picked = member(CommitId::repeating('b'), "picked by hand");
    let review = repo.review_of(std::slice::from_ref(&picked));
    let range = [member(CommitId::repeating('a'), "in the range"), picked];

    repo.add_members(&review, &range);

    let [in_the_range, picked] = range;
    assert_eq!(repo.members(&review), [picked, in_the_range]);
}

#[test]
fn a_commit_added_again_keeps_the_subject_it_was_added_under() {
    let repo = ReviewRepo::empty();
    let commit = CommitId::repeating('a');
    let review = repo.review_of(&[member(commit, "first")]);

    repo.add_members(&review, &[member(commit, "second")]);

    assert_eq!(repo.members(&review), [member(commit, "first")]);
}

#[test]
fn a_removed_commit_leaves_the_others() {
    let repo = ReviewRepo::empty();
    let removed = CommitId::repeating('a');
    let kept = member(CommitId::repeating('b'), "kept");
    let review = repo.review_of(&[member(removed, "removed"), kept.clone()]);

    repo.remove_member(&review, removed);

    assert_eq!(repo.members(&review), [kept]);
}

#[test]
fn removing_a_commit_the_review_does_not_hold_changes_nothing() {
    let repo = ReviewRepo::empty();
    let kept = member(CommitId::repeating('b'), "kept");
    let review = repo.review_of(std::slice::from_ref(&kept));

    repo.remove_member(&review, CommitId::repeating('a'));

    assert_eq!(repo.members(&review), [kept]);
}

mod of_two_reviews {
    use super::*;

    #[test]
    fn each_holds_only_what_was_added_to_it() {
        let repo = ReviewRepo::empty();
        let [ours, theirs] = ['a', 'b'].map(|oid| [member(CommitId::repeating(oid), "s")]);

        let reviews = [&ours, &theirs].map(|members| repo.review_of(members));

        assert_eq!(reviews.map(|review| repo.members(&review)), [ours, theirs]);
    }

    #[test]
    fn a_commit_removed_from_one_stays_in_the_other() {
        let repo = ReviewRepo::empty();
        let shared = [member(CommitId::repeating('a'), "s")];
        let (review, other) = (repo.review_of(&shared), repo.review_of(&shared));

        repo.remove_member(&review, shared[0].oid);

        assert_eq!(repo.members(&other), shared);
    }
}

#[test]
fn commits_with_comments_are_listed_in_the_order_the_comments_arrived() {
    let repo = ReviewRepo::empty();
    let [noted, commented] = ['d', 'a'].map(CommitId::repeating);
    let note = || Comment::saying("a note about the commit").on(Target::Commit(noted));
    repo.submit(note(), 1_000);
    repo.comment_on(commented, 1_001);
    repo.submit(note(), 1_002);
    let review = repo.only_review().id;

    let listed = repo
        .store
        .read(|connection| commits::threaded(connection, &review))
        .unwrap();

    assert_eq!(listed, [noted, commented]);
}
