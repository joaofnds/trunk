use trunk_git::commit_id::CommitId;

use crate::reviewdb::drafts::{self, Draft};
use crate::reviewdb::ids::{ReviewId, ThreadId};
use crate::reviewdb::tests::fixtures::comments::{draft, full_file_comment, member};
use crate::reviewdb::{commits, schema};
use crate::target::Scope;
use crate::test_review::ReviewRepo;

mod from_v1 {
    use super::*;
    use crate::reviewdb::tests::fixtures::v1_store::repo_upgraded_from_v1;

    #[test]
    fn the_store_reaches_the_current_version() {
        let repo = repo_upgraded_from_v1();

        let version = repo.store.read(schema::user_version).unwrap();

        assert_eq!(version, schema::CURRENT_VERSION);
    }

    #[test]
    fn a_review_survives() {
        let repo = repo_upgraded_from_v1();

        assert_eq!(repo.only_review().id, ReviewId::from("REVIEW01"));
    }

    #[test]
    fn a_commit_survives_without_a_subject() {
        let repo = repo_upgraded_from_v1();

        let kept = repo
            .store
            .read(|conn| commits::list(conn, &ReviewId::from("REVIEW01")))
            .unwrap();

        assert_eq!(kept, [member(CommitId::repeating('d'), "")]);
    }

    #[test]
    fn a_thread_takes_replies() {
        let repo = repo_upgraded_from_v1();
        let thread = ThreadId::from("THREAD01");

        repo.reply(&thread);

        assert_eq!(repo.replies(&thread).len(), 1);
    }
}

/// An unreleased build stamped 5 on a store with a different table in it. The store skips step 5,
/// and every snapshot write fails when nothing makes up for the table it lacks.
#[test]
fn a_store_from_the_unreleased_v5_takes_a_snapshot() {
    let repo = ReviewRepo::empty().upgraded_from_rows(
        5,
        "DROP TABLE snapshot_pins;
         CREATE TABLE unanchored_pins (
             repo_path TEXT NOT NULL, oid TEXT NOT NULL, seen_at INTEGER NOT NULL,
             PRIMARY KEY (repo_path, oid));",
    );

    let minted = repo.snapshot("edited", 1_000);

    assert!(repo.is_recorded(minted));
}

#[test]
fn a_thread_from_before_content_pins_keeps_its_replies() {
    let repo = ReviewRepo::empty();
    let thread = repo.comment("root");
    let reply = repo.reply(&thread);

    let upgraded = repo.upgraded_from(7);

    assert_eq!(upgraded.replies(&thread)[0].id, reply);
}

#[test]
fn many_anchors_on_one_snapshot_survive_the_upgrade() {
    let repo = ReviewRepo::new();
    let shared = repo.snapshot("edited", 1_000);
    repo.comment_on(shared, 1_001);
    repo.comment_on(shared, 1_002);
    let on_the_snapshot = Draft {
        commit_oid: Some(shared),
        ..draft("half typed")
    };
    drafts::autosave(&repo.store, &repo.canonical, &on_the_snapshot, 1_003).unwrap();
    let elsewhere = repo.canonical.join("elsewhere");
    drafts::autosave(&repo.store, &elsewhere, &draft("on no commit"), 1_004).unwrap();
    let upgraded = repo.upgraded_from(8);
    upgraded.edit("edited again");

    let changed = upgraded.recompute_stale();

    assert_eq!(changed, 2);
}

#[test]
fn a_thread_from_before_whole_file_comments_is_about_its_lines() {
    let repo = ReviewRepo::empty();
    repo.submit(full_file_comment("a\nb\nc", 1, 3, Scope::Lines), 1_000);

    let upgraded = repo.upgraded_from(12);

    assert!(!upgraded.only_thread().target.is_whole_file());
}

#[test]
fn an_agent_reply_from_before_unread_replies_were_tracked_is_seen() {
    let repo = ReviewRepo::empty();
    let thread = repo.comment("root");
    repo.agent_reply(&thread);

    let upgraded = repo.upgraded_from(14);

    assert!(upgraded.replies(&thread)[0].seen);
}
