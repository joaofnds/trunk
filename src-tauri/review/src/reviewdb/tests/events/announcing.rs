use crate::reviewdb::events::{self, StoreEvent};

use crate::reviewdb::tests::fixtures::store_feed::StoreFeed;
use crate::test_review::ReviewRepo;

const NOTHING: [StoreEvent; 0] = [];

#[test]
fn a_commit_through_another_connection_is_announced() {
    let repo = ReviewRepo::new();
    let feed = StoreFeed::on(&repo);

    repo.comment("from another process");

    let revision = repo.revision();
    assert_eq!(feed.announced(), [StoreEvent::Changed { revision }]);
}

#[test]
fn a_doorbell_with_no_commit_behind_it_announces_nothing() {
    let repo = ReviewRepo::new();
    let feed = StoreFeed::on(&repo);

    events::ring(repo.context.data_dir());

    assert_eq!(feed.announced(), NOTHING);
}

#[test]
fn a_draft_autosave_announces_nothing() {
    let repo = ReviewRepo::new();
    let feed = StoreFeed::on(&repo);

    repo.autosave_a_draft();

    assert_eq!(feed.announced(), NOTHING);
}

/// The two rings arrive as two events or as one, by whether the second commit landed before
/// the first ring was answered. The feed ends at the same revision either way.
#[test]
fn two_commits_are_announced_up_to_where_the_second_left_the_store() {
    let repo = ReviewRepo::new();
    let feed = StoreFeed::on(&repo);

    repo.comment("first");
    repo.comment("second");

    let revision = repo.revision();
    assert_eq!(
        feed.announced().last(),
        Some(&StoreEvent::Changed { revision })
    );
    assert_eq!(feed.accounted_for(), revision);
}

/// Whichever of the two came first, the commit is in what the subscriber read as it started
/// or in what it announced since, and no event alone could tell a lost commit from the
/// first case.
#[test]
fn a_commit_racing_the_subscribe_is_accounted_for() {
    let repo = ReviewRepo::new();
    let before = repo.revision();

    let feed = std::thread::scope(|threads| {
        let subscribing = threads.spawn(|| StoreFeed::on(&repo));
        repo.comment("racing");

        subscribing.join().unwrap()
    });

    assert!(feed.is_live());
    assert_ne!(repo.revision(), before);
    assert_eq!(feed.accounted_for(), repo.revision());
}
