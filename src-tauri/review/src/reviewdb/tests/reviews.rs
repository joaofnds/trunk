mod listings;

use crate::channel::Channel;
use crate::reviewdb::ids::ThreadId;
use crate::reviewdb::reviews;
use crate::test_review::ReviewRepo;
use crate::thread_state::ThreadState;
use listings::listed;

const NO_THREADS: [ThreadId; 0] = [];

/// The day is the same at this time in every zone from UTC-11 to UTC+12.
const DAY_ONE: i64 = 11 * 3_600;

#[test]
fn a_new_review_is_titled_with_the_day_it_was_opened() {
    let repo = ReviewRepo::empty();

    let review = repo
        .store
        .write(|transaction| reviews::create(transaction, &repo.canonical, DAY_ONE))
        .unwrap();

    assert_eq!(repo.review(&review).title, "Review 1970-01-01");
}

#[test]
fn a_renamed_review_keeps_its_title_through_a_restart() {
    let repo = ReviewRepo::empty();
    let review = repo.create_review();
    repo.rename(&review, "Auth review");

    let reopened = repo.reopened();

    assert_eq!(reopened.review(&review).title, "Auth review");
}

#[test]
fn each_review_is_listed_with_its_own_title_and_comments() {
    let repo = ReviewRepo::empty();
    let commented = repo.start_review();
    repo.rename(&commented, "First pass");
    repo.comment("in the first");
    let empty = repo.create_review();
    repo.rename(&empty, "Second pass");

    let listed: Vec<_> = repo
        .reviews()
        .into_iter()
        .map(|review| (review.id, review.title, review.thread_count))
        .collect();

    assert_eq!(
        listed,
        [
            (commented, "First pass".to_owned(), 1),
            (empty, "Second pass".to_owned(), 0)
        ]
    );
}

#[test]
fn a_review_opened_earlier_is_listed_first() {
    let repo = ReviewRepo::empty();
    let later = repo
        .store
        .write(|transaction| reviews::create(transaction, &repo.canonical, 2_000))
        .unwrap();

    let earlier = repo.create_review();

    assert_eq!(listed(&repo), [earlier, later]);
}

#[test]
fn reviews_opened_in_one_second_keep_their_order() {
    let repo = ReviewRepo::empty();

    let opened = [(); 3].map(|()| repo.create_review());

    assert_eq!(listed(&repo), opened);
}

#[test]
fn a_review_counts_its_comments_and_those_nobody_has_settled() {
    let repo = ReviewRepo::empty();
    repo.comment("open");
    repo.mark(&repo.comment("addressed"), ThreadState::Addressed, 1_001);
    repo.mark(&repo.comment("done"), ThreadState::Done, 1_001);

    let review = repo.only_review();

    assert_eq!((review.thread_count, review.unresolved_count), (3, 2));
}

#[test]
fn a_held_comment_counts_as_a_comment_and_not_as_unsettled() {
    let repo = ReviewRepo::empty();
    repo.hold("not sent yet");

    let review = repo.only_review();

    assert_eq!((review.thread_count, review.unresolved_count), (1, 0));
}

mod once_sent {
    use super::*;

    #[test]
    fn a_review_stays_the_active_one() {
        let repo = ReviewRepo::empty();
        repo.hold("x");
        let review = repo.only_review().id;

        repo.send(&review, 1_001);

        assert_eq!(repo.active_review(), Some(review));
    }

    #[test]
    fn a_review_keeps_its_snapshots() {
        let repo = ReviewRepo::new();
        let snapshot = repo.snapshot("edited", 1_000);
        repo.hold("x");

        repo.send(&repo.only_review().id, 1_001);

        assert_eq!(repo.pins(), [snapshot]);
    }
}

mod switching {
    use super::*;

    #[test]
    fn a_comment_lands_in_the_review_switched_to() {
        let repo = ReviewRepo::empty();
        let first = repo.start_review();
        let in_the_first = repo.comment("in the first");
        let second = repo.start_review();

        let in_the_second = repo.comment("in the second");

        assert_eq!(
            [&first, &second].map(|review| repo.threads_shown_to(Channel::Human, review)),
            [[in_the_first], [in_the_second]]
        );
    }

    #[test]
    fn back_shows_the_older_reviews_comments_again() {
        let repo = ReviewRepo::empty();
        let older = repo.start_review();
        let in_the_older = repo.comment("in the older");
        repo.start_review();
        repo.comment("in the newer");

        repo.switch_to(&older);

        assert_eq!(repo.only_thread().id, in_the_older);
    }

    #[test]
    fn to_an_empty_review_hides_the_other_comments() {
        let repo = ReviewRepo::empty();
        repo.comment("in the first");

        repo.start_review();

        assert!(repo.threads().is_empty());
    }

    #[test]
    fn away_leaves_a_review_readable_by_its_id() {
        let repo = ReviewRepo::empty();
        let comment = repo.comment("in the first");
        let first = repo.only_review().id;

        repo.start_review();

        assert_eq!(repo.threads_of(&first)[0].thread.id, comment);
    }
}

mod once_deleted {
    use super::*;

    #[test]
    fn a_review_is_no_longer_listed() {
        let repo = ReviewRepo::empty();
        let doomed = repo.create_review();
        let kept = repo.create_review();

        repo.delete_review(&doomed);

        assert_eq!(repo.only_review().id, kept);
    }

    #[test]
    fn a_review_takes_its_comments_with_it() {
        let repo = ReviewRepo::empty();
        repo.comment("doomed");
        let review = repo.only_review().id;

        repo.delete_review(&review);

        assert_eq!(repo.threads_shown_to(Channel::Human, &review), NO_THREADS);
    }

    #[test]
    fn a_review_is_no_longer_the_active_one() {
        let repo = ReviewRepo::empty();
        let review = repo.start_review();

        repo.delete_review(&review);

        assert_eq!(repo.active_review(), None);
    }

    #[test]
    fn a_review_leaves_the_comments_of_the_others() {
        let repo = ReviewRepo::empty();
        let survivor = repo.comment("survivor");
        let kept = repo.only_review().id;
        let doomed = repo.start_review();
        repo.comment("goes away");

        repo.delete_review(&doomed);

        assert_eq!(repo.threads_shown_to(Channel::Human, &kept), [survivor]);
    }
}
