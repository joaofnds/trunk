use trunk_git::error::Code;
use trunk_review::reviewdb::drafts;
use trunk_review::snapshot::SnapshotKind;
use trunk_review::submission::submit;
use trunk_review::{reviewdb, snapshot_pins};

use crate::common::context::TestContext;
use crate::reviewdb::fixtures::comments::{draft, submission};

/// A check made only at open would let a running older app keep reading a store
/// that a newer command-line tool has just migrated.
#[test]
fn a_newer_store_refuses_open_write_and_poll() {
    let ctx = TestContext::new_empty();
    let held = reviewdb::open(ctx.data_dir()).unwrap();
    rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE))
        .unwrap()
        .pragma_update(None, "user_version", 99)
        .unwrap();

    let reopen = reviewdb::open(ctx.data_dir());
    assert_eq!(reopen.unwrap_err().code, Code::StoreNewer);

    let read = held.read(reviewdb::revision);
    assert_eq!(read.unwrap_err().code, Code::StoreNewer);

    let canonical = ctx.repo_path().canonicalize().unwrap();
    let write = submit(&held, &canonical, submission("refused"), 1_000);
    let err = write.unwrap_err();
    assert_eq!(err.code, Code::StoreNewer);
    assert!(
        err.message.contains("estart"),
        "the refusal must tell the user the way out is restarting, got {:?}",
        err.message,
    );

    let (ticker, driver) = reviewdb::poll::ManualTicker::new();
    let poll = reviewdb::poll::spawn_ticked(ctx.data_dir(), ticker, || {});
    assert!(
        !driver.run_cycle(),
        "the poll must stop on a refused store, not loop on the refusal",
    );
    // `run_cycle` alone is false for any missing loop, including one that never
    // spawned. Only a thread that started and then exited pins the refusal.
    assert!(
        poll.ran_and_stopped(),
        "the loop must have run and exited, not failed to start",
    );
}

#[test]
fn a_v2_session_file_is_left_byte_identical_and_ignored() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "one")
        .with_commit("c1")
        .build();
    std::fs::write(ctx.repo_path().join("a.txt"), "edited").unwrap();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let sessions = ctx.data_dir().join("sessions");
    std::fs::create_dir_all(&sessions).unwrap();
    let seeded = sessions.join("deadbeefdeadbeef.json");
    let body = br#"{"schema_version":2,"commits":[],"comments":[{"id":"old","text":"from v2","anchor":null,"cached_excerpt":null,"commit_oid":null}],"draft_comment":null}"#;
    std::fs::write(&seeded, body).unwrap();

    let store = reviewdb::open(ctx.data_dir()).unwrap();
    assert_eq!(
        store
            .read(|c| reviewdb::reviews::list(c, &canonical))
            .unwrap()
            .len(),
        0,
        "the new store starts empty on a data dir holding a populated session file",
    );

    submit(&store, &canonical, submission("new world"), 1_000).unwrap();
    drafts::autosave(&store, &canonical, &draft("d", None), 1_000).unwrap();
    snapshot_pins::ensure(&store, &canonical, SnapshotKind::Workdir, 1_000).unwrap();

    assert_eq!(
        std::fs::read(&seeded).unwrap(),
        body.to_vec(),
        "a full store round trip must neither import nor delete the v2 file",
    );
}

#[test]
fn a_store_migrated_underneath_a_running_process_refuses_reads_and_writes() {
    let ctx = TestContext::new_empty();
    let canonical = ctx.repo_path().canonicalize().unwrap();
    let store = reviewdb::open(ctx.data_dir()).unwrap();

    // A newer build migrates the store while this process holds it open.
    {
        let conn = rusqlite::Connection::open(ctx.data_dir().join(reviewdb::DB_FILE)).unwrap();
        conn.pragma_update(None, "user_version", reviewdb::schema::CURRENT_VERSION + 1)
            .unwrap();
    }

    let read = store
        .read(|c| reviewdb::reviews::list(c, &canonical))
        .unwrap_err();
    let write = store
        .write(|tx| reviewdb::reviews::create(tx, &canonical, None, 1_000))
        .unwrap_err();

    assert_eq!(read.code, Code::StoreNewer);
    assert_eq!(write.code, Code::StoreNewer);
}

#[test]
fn a_store_that_cannot_be_opened_reports_the_failure_instead_of_quarantining() {
    let dir = tempfile::tempdir().unwrap();
    // A directory where the database file belongs: SQLite cannot open it, but
    // nothing about it is corruption, so the store must not be renamed aside.
    std::fs::create_dir(dir.path().join(reviewdb::DB_FILE)).unwrap();

    let err = reviewdb::open(dir.path()).expect_err("opening a directory must fail");

    assert_ne!(
        err.code,
        Code::StoreCorrupt,
        "a non-corruption failure must not be classified as corruption",
    );
    assert!(
        !dir.path().join("reviews.db.corrupt").exists(),
        "a transient failure must never quarantine the user's review history",
    );
}
