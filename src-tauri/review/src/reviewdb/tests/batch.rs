use std::path::Path;

use trunk_git::error::Code;

use crate::channel::Channel;
use crate::contents::StoredContents;
use crate::delivery::Delivery;
use crate::reviewdb::ids::{ReplyId, ReviewId, ThreadId};
use crate::reviewdb::reviews;
use crate::test_review::{Comment, ReviewRepo};

const NO_THREADS: [ThreadId; 0] = [];
const NO_REPLIES: [ReplyId; 0] = [];

fn a_review() -> (ReviewRepo, ReviewId) {
    let repo = ReviewRepo::empty();
    let review = repo.create_review();
    repo.switch_to(&review);

    (repo, review)
}

mod of_comments {
    use super::*;

    #[test]
    fn a_sent_comment_reaches_the_agent() {
        let (repo, review) = a_review();

        let thread = repo.comment("sent");

        assert_eq!(repo.threads_shown_to(Channel::Agent, &review), [thread]);
    }

    #[test]
    fn a_held_comment_is_hidden_from_the_agent() {
        let (repo, review) = a_review();

        repo.hold("held");

        assert_eq!(repo.threads_shown_to(Channel::Agent, &review), NO_THREADS);
    }

    #[test]
    fn a_held_comment_is_shown_to_the_reviewer() {
        let (repo, review) = a_review();

        let thread = repo.hold("held");

        assert_eq!(repo.threads_shown_to(Channel::Human, &review), [thread]);
    }

    #[test]
    fn a_held_comment_is_marked_pending_for_the_reviewer() {
        let (repo, _) = a_review();

        repo.hold("held");

        assert!(repo.only_thread().pending);
    }

    #[test]
    fn a_sent_comment_joins_a_batch_the_review_already_holds() {
        let (repo, review) = a_review();
        repo.hold("held");

        repo.comment("sent");

        assert_eq!(repo.threads_shown_to(Channel::Agent, &review), NO_THREADS);
    }

    #[test]
    fn a_sent_comment_joins_a_batch_held_by_a_reply_alone() {
        let (repo, review) = a_review();
        let first = repo.comment("sent before the batch");
        repo.hold_reply(&first);

        repo.comment("sent");

        assert_eq!(repo.threads_shown_to(Channel::Agent, &review), [first]);
    }
}

mod of_replies {
    use super::*;

    #[test]
    fn a_held_reply_on_a_sent_thread_is_hidden_from_the_agent() {
        let (repo, _) = a_review();
        let thread = repo.comment("sent");

        repo.hold_reply(&thread);

        assert_eq!(repo.replies_shown_to(Channel::Agent, &thread), NO_REPLIES);
    }

    #[test]
    fn a_held_reply_on_a_sent_thread_is_shown_to_the_reviewer() {
        let (repo, _) = a_review();
        let thread = repo.comment("sent");

        let held = repo.hold_reply(&thread);

        assert_eq!(repo.replies_shown_to(Channel::Human, &thread), [held]);
    }

    #[test]
    fn a_held_reply_is_marked_pending_for_the_reviewer() {
        let (repo, _) = a_review();
        let thread = repo.comment("sent before the batch");

        repo.hold_reply(&thread);

        assert!(repo.replies(&thread)[0].pending);
    }

    #[test]
    fn a_sent_reply_joins_a_batch_the_review_already_holds() {
        let (repo, _) = a_review();
        let thread = repo.comment("sent");
        repo.hold("held");

        repo.reply(&thread);

        assert_eq!(repo.replies_shown_to(Channel::Agent, &thread), NO_REPLIES);
    }

    #[test]
    fn an_agent_reply_is_never_held() {
        let (repo, _) = a_review();
        let thread = repo.comment("sent");
        repo.hold("held");

        let agents = repo.agent_reply(&thread);

        assert_eq!(repo.replies_shown_to(Channel::Agent, &thread), [agents]);
    }
}

mod once_it_is_sent {
    use super::*;

    #[test]
    fn every_held_comment_reaches_the_agent() {
        let (repo, review) = a_review();
        let live = repo.comment("sent before the batch");
        let held = repo.hold("held");

        repo.send(&review, 2_000);

        assert_eq!(repo.threads_shown_to(Channel::Agent, &review), [live, held]);
    }

    #[test]
    fn every_held_reply_reaches_the_agent() {
        let (repo, review) = a_review();
        let thread = repo.comment("sent before the batch");
        let held = repo.hold_reply(&thread);

        repo.send(&review, 2_000);

        assert_eq!(repo.replies_shown_to(Channel::Agent, &thread), [held]);
    }

    #[test]
    fn a_comment_it_held_is_no_longer_pending() {
        let (repo, review) = a_review();
        repo.hold("held");

        repo.send(&review, 2_000);

        assert!(!repo.only_thread().pending);
    }

    #[test]
    fn a_reply_it_held_is_no_longer_pending() {
        let (repo, review) = a_review();
        let thread = repo.comment("sent before the batch");
        repo.hold_reply(&thread);

        repo.send(&review, 2_000);

        assert!(!repo.replies(&thread)[0].pending);
    }

    /// The agent read its own reply first, so the reviewer's is the newest it has seen.
    #[test]
    fn a_held_reply_comes_after_the_replies_it_was_held_behind_for_the_agent() {
        let (repo, review) = a_review();
        let thread = repo.comment("sent before the batch");
        let held = repo.reply_from(Channel::Human, Delivery::Hold, &thread, 1_500);
        let agents = repo.reply_from(Channel::Agent, Delivery::Send, &thread, 1_700);

        repo.send(&review, 2_000);

        assert_eq!(
            repo.replies_shown_to(Channel::Agent, &thread),
            [agents, held]
        );
    }

    #[test]
    fn a_held_reply_keeps_its_place_for_the_reviewer() {
        let (repo, review) = a_review();
        let thread = repo.comment("sent before the batch");
        let held = repo.reply_from(Channel::Human, Delivery::Hold, &thread, 1_500);
        let agents = repo.reply_from(Channel::Agent, Delivery::Send, &thread, 1_700);

        repo.send(&review, 2_000);

        assert_eq!(
            repo.replies_shown_to(Channel::Human, &thread),
            [held, agents]
        );
    }

    #[test]
    fn another_reviews_batch_stays_held() {
        let (repo, sent) = a_review();
        repo.hold("in the batch that goes out");
        let kept = repo.create_review();
        repo.comment_in(&kept, Comment::saying("in the batch that stays").held());

        repo.send(&sent, 2_000);

        assert_eq!(repo.threads_shown_to(Channel::Agent, &kept), NO_THREADS);
    }

    #[test]
    fn the_review_counts_nothing_held() {
        let (repo, review) = a_review();
        repo.hold("held");

        repo.send(&review, 2_000);

        assert_eq!(repo.review(&review).pending_count, 0);
    }

    #[test]
    fn the_review_holds_no_batch() {
        let (repo, review) = a_review();
        repo.hold("held");

        repo.send(&review, 2_000);

        assert!(!holds_a_batch(&repo, &review));
    }
}

#[test]
fn a_review_holding_only_held_comments_is_not_visible_to_the_agent() {
    let (repo, review) = a_review();

    repo.hold("held");

    assert!(!repo.review(&review).visible_to_agent);
}

#[test]
fn a_review_is_visible_to_the_agent_once_a_comment_is_sent() {
    let (repo, review) = a_review();

    repo.comment("sent");

    assert!(repo.review(&review).visible_to_agent);
}

#[test]
fn a_review_counts_its_held_comments_and_replies() {
    let (repo, review) = a_review();
    let thread = repo.comment("sent");

    repo.hold_reply(&thread);
    repo.hold("held");

    assert_eq!(repo.review(&review).pending_count, 2);
}

#[test]
fn sending_a_review_from_another_repo_answers_not_found_and_leaves_its_batch_held() {
    let (repo, review) = a_review();
    repo.hold("held");

    let refused = repo
        .store
        .write(|tx| reviews::send_batch(tx, Path::new("/elsewhere"), &review, 2_000))
        .unwrap_err();

    assert_eq!(refused.code, Code::NotFound);
    assert_eq!(repo.review(&review).pending_count, 1);
}

fn holds_a_batch(repo: &ReviewRepo, review: &ReviewId) -> bool {
    StoredContents::of_review(&repo.store, &repo.canonical, review.clone())
        .unwrap()
        .batch_held
}

#[test]
fn a_review_with_a_held_thread_holds_a_batch() {
    let (repo, review) = a_review();
    repo.comment("sent");

    repo.hold("held");

    assert!(holds_a_batch(&repo, &review));
}

#[test]
fn a_held_reply_alone_holds_the_batch() {
    let (repo, review) = a_review();
    let thread = repo.comment("sent");

    repo.hold_reply(&thread);

    assert!(holds_a_batch(&repo, &review));
}

/// Up to schema 11 a whole review was published or not, and a comment was never held.
mod from_a_store_that_published_whole_reviews {
    use super::*;

    fn upgraded(published: bool) -> (ReviewRepo, ReviewId) {
        let (repo, review) = a_review();
        let thread = repo.comment("a comment");
        repo.reply(&thread);

        let upgraded =
            repo.upgraded_from_rows(11, &format!("UPDATE reviews SET published = {published};"));
        (upgraded, review)
    }

    #[test]
    fn everything_in_an_unpublished_review_is_held() {
        let (repo, review) = upgraded(false);

        assert_eq!(repo.threads_shown_to(Channel::Agent, &review), NO_THREADS);
        assert_eq!(repo.review(&review).pending_count, 2);
    }

    #[test]
    fn everything_in_a_published_review_stays_sent() {
        let (repo, review) = upgraded(true);

        assert_eq!(repo.threads_shown_to(Channel::Agent, &review).len(), 1);
        assert_eq!(repo.review(&review).pending_count, 0);
    }
}
