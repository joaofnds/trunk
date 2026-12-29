use trunk_review::reviewdb;

use crate::common::context::TestContext;
use crate::reviews::fixtures::stored::Stored;

#[test]
fn a_new_comment_is_announced() {
    let context = TestContext::new_empty();
    let review = context.review();

    review.comment();

    assert!(review.has_announced());
}

#[test]
fn a_new_reply_is_announced() {
    let context = TestContext::new_empty();
    let review = context.review();
    let thread = review.comment();
    review.forget_announcements();

    review.add_reply(&thread, "a reply").unwrap();

    assert!(review.has_announced());
}

#[test]
fn a_reply_seen_for_the_first_time_is_announced() {
    let context = TestContext::new_empty();
    let review = context.review();
    let reply = review.comment_an_agent_answers();
    review.forget_announcements();

    review.mark_replies_seen(&[reply]).unwrap();

    assert!(review.has_announced());
}

mod when_a_reply_was_already_seen {
    use super::*;

    #[test]
    fn marking_it_again_announces_nothing() {
        let context = TestContext::new_empty();
        let review = context.review();
        let replies = [review.comment_an_agent_answers()];
        review.mark_replies_seen(&replies).unwrap();
        review.forget_announcements();

        review.mark_replies_seen(&replies).unwrap();

        assert!(!review.has_announced());
    }

    #[test]
    fn marking_it_again_leaves_the_store_revision_other_windows_poll() {
        let repo = Stored::over(TestContext::new_empty());
        let review = repo.context.review();
        let replies = [review.comment_an_agent_answers()];
        review.mark_replies_seen(&replies).unwrap();
        let before = repo.store.read(reviewdb::revision).unwrap();

        review.mark_replies_seen(&replies).unwrap();

        assert_eq!(repo.store.read(reviewdb::revision).unwrap(), before);
    }
}
