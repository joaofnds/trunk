use trunk_git::commit_id::CommitId;

use crate::anchor::{Anchor, FileLines, Side, Source};
use crate::channel::Channel;
use crate::reviewdb::tests::fixtures::sent_thread::a_sent_thread;
use crate::target::{Scope, Target};
use crate::test_review::{Comment, ReviewRepo, diff_lines, lines_of};
use crate::thread_state::ThreadState;

#[test]
fn the_first_comment_opens_a_review() {
    let repo = ReviewRepo::empty();

    repo.comment("looks wrong");

    assert_eq!(repo.only_review().thread_count, 1);
}

#[test]
fn a_second_comment_lands_in_the_same_review() {
    let repo = ReviewRepo::empty();
    repo.comment("first");

    repo.comment("second");

    assert_eq!(repo.only_review().thread_count, 2);
}

#[test]
fn a_comment_survives_a_restart() {
    let (repo, thread) = a_sent_thread(ThreadState::Open);

    let kept = repo.reopened().only_thread();

    assert_eq!((kept.id, &*kept.text), (thread, "please fix"));
}

#[test]
fn a_comment_carries_the_time_it_was_written() {
    let repo = ReviewRepo::empty();

    repo.submit(Comment::saying("when was this?"), 1_234);

    assert_eq!(repo.only_thread().created_at, 1_234);
}

mod reads_back_on {
    use super::*;

    fn stored(target: Target) -> Target {
        let repo = ReviewRepo::empty();
        repo.submit(Comment::saying("why?").on(target), 1_000);

        repo.only_thread().target
    }

    #[test]
    fn the_lines_it_was_left_on() {
        let lines = FileLines {
            source: Source::FullFile,
            side: Side::Old,
            ..lines_of("a.txt", 12..=34)
        };
        let target = diff_lines(CommitId::repeating('a'), lines);

        assert_eq!(stored(target.clone()), target);
    }

    #[test]
    fn the_whole_file_it_was_left_on() {
        let target = Target::Diff {
            anchor: Anchor {
                commit_oid: CommitId::repeating('a'),
                lines: lines_of("a.txt", 1..=3),
            },
            scope: Scope::WholeFile,
        };

        assert_eq!(stored(target.clone()), target);
    }
}

#[test]
fn a_comment_written_earlier_is_listed_first() {
    let repo = ReviewRepo::empty();
    let later = repo.submit(Comment::saying("later"), 2_000);

    let earlier = repo.submit(Comment::saying("earlier"), 1_000);

    let review = repo.only_review().id;
    assert_eq!(
        repo.threads_shown_to(Channel::Human, &review),
        [earlier, later]
    );
}

#[test]
fn comments_written_in_one_second_keep_their_order() {
    let repo = ReviewRepo::empty();

    let written = [(); 3].map(|()| repo.comment("x"));

    let review = repo.only_review().id;
    assert_eq!(repo.threads_shown_to(Channel::Human, &review), written);
}

#[test]
fn a_repository_with_no_review_has_no_comments() {
    assert!(ReviewRepo::empty().threads().is_empty());
}
