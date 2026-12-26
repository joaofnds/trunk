use std::fs;

use trunk_git::error::Code;

use crate::reviewdb;
use crate::test_review::ReviewRepo;

/// `opening/tests.rs` covers opening one.
mod when_a_newer_trunk_upgraded_an_open_store {
    use super::*;
    use crate::reviewdb::poll::{ManualTicker, spawn_ticked};
    use crate::reviewdb::reviews;
    use crate::reviewdb::tests::fixtures::newer_store::upgrade_past_this_release;

    fn upgraded_elsewhere() -> ReviewRepo {
        let repo = ReviewRepo::empty();
        upgrade_past_this_release(&repo.ctx);

        repo
    }

    #[test]
    fn it_refuses_a_read() {
        let repo = upgraded_elsewhere();

        let refused = repo.store.read(reviewdb::revision).unwrap_err();

        assert_eq!(refused.code, Code::StoreNewer);
    }

    #[test]
    fn it_refuses_a_write_and_says_to_restart() {
        let repo = upgraded_elsewhere();

        let refused = repo
            .store
            .write(|tx| reviews::create(tx, &repo.canonical, 1_000))
            .unwrap_err();

        assert_eq!(refused.code, Code::StoreNewer);
        assert!(refused.message.contains("Restart Trunk"));
    }

    /// `run_cycle` alone is false for a loop that never started too, so the poll has to have run.
    #[test]
    fn the_poll_ends() {
        let repo = upgraded_elsewhere();
        let (ticker, driver) = ManualTicker::new();
        let poll = spawn_ticked(repo.ctx.data_dir(), ticker, || {});

        let still_running = driver.run_cycle();

        assert!(!still_running);
        assert!(poll.ran_and_stopped());
    }
}

/// Before the store there was a JSON file for each repository, which nothing imports.
mod beside_a_session_file_from_before_the_store {
    use super::*;

    const SESSION: &str = r#"{"schema_version":2,"commits":[],"comments":[{"id":"old","text":"from v2","anchor":null,"cached_excerpt":null,"commit_oid":null}],"draft_comment":null}"#;
    const FILE: &str = "sessions/deadbeefdeadbeef.json";

    fn repo_with_a_session() -> ReviewRepo {
        let repo = ReviewRepo::new();
        let file = repo.ctx.data_dir().join(FILE);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, SESSION).unwrap();

        repo.reopened()
    }

    #[test]
    fn the_store_starts_empty() {
        let repo = repo_with_a_session();

        assert!(repo.reviews().is_empty());
    }

    #[test]
    fn a_comment_a_draft_and_a_snapshot_leave_the_file_as_it_was() {
        let repo = repo_with_a_session();

        repo.comment("new world");
        repo.autosave_a_draft();
        repo.snapshot("edited", 1_000);

        let left = fs::read_to_string(repo.ctx.data_dir().join(FILE)).unwrap();
        assert_eq!(left, SESSION);
    }
}

/// `SQLite` cannot open a directory, and nothing about that is corruption, so the store must
/// not be renamed aside.
#[test]
fn a_store_that_cannot_be_opened_is_not_taken_for_a_corrupt_one() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join(reviewdb::DB_FILE)).unwrap();

    let refused = reviewdb::open(dir.path()).unwrap_err();

    assert_ne!(refused.code, Code::StoreCorrupt);
    assert!(!dir.path().join("reviews.db.corrupt").exists());
}
