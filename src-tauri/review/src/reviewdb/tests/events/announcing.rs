use crate::reviewdb::events::{self, StoreEvent};

use crate::reviewdb::tests::fixtures::review_repo::ReviewRepo;
use crate::reviewdb::tests::fixtures::store_feed::StoreFeed;

const NOTHING: [StoreEvent; 0] = [];

#[test]
fn store_events_fire_on_a_foreign_commit() {
    let repo = ReviewRepo::new();
    let feed = StoreFeed::on(&repo);

    repo.comment("from another process");

    let revision = repo.revision();
    assert_eq!(feed.announced(), [StoreEvent::Changed { revision }]);
}

#[test]
fn store_events_ignore_a_ring_with_no_commit_behind_it() {
    let repo = ReviewRepo::new();
    let feed = StoreFeed::on(&repo);

    events::ring(repo.ctx.data_dir());

    assert_eq!(feed.announced(), NOTHING);
}

#[test]
fn store_events_stay_silent_for_a_draft_autosave() {
    let repo = ReviewRepo::new();
    let feed = StoreFeed::on(&repo);

    repo.autosave_a_draft();

    assert_eq!(feed.announced(), NOTHING);
}

/// The two rings arrive as two events or as one, by whether the second commit landed before
/// the first ring was answered. The feed ends at the same revision either way.
#[test]
fn store_events_announce_where_two_commits_left_the_store() {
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
fn store_events_survive_a_commit_racing_the_subscribe() {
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
